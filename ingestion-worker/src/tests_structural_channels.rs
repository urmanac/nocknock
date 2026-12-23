//! The structural channel publishes no breakout (#200). `compute_structural_channels_sync`
//! builds one channel, a 20-row moving average with 1 sigma and 2 sigma bands, and compares
//! no value with a band. Its `is_active`, `end_time` and `break_point` are constants:
//! true, null and null. Before #200 `break_point` was the time of the last centre-line
//! point, every cycle, and the spec called that the time the price broke out.
use super::*;
use crate::advice::{CHANNEL_BREAK_POINT, CHANNEL_END_TIME, CHANNEL_IS_ACTIVE};
use serde_json::Value;

/// `values` as stored rows five minutes apart, oldest first.
fn rows(values: &[f64]) -> Vec<(DateTime<Utc>, f64)> {
    let start = Utc.timestamp_opt(1_765_000_000, 0).unwrap();
    values.iter().enumerate().map(|(i, v)| (start + chrono::Duration::minutes(5 * i as i64), *v)).collect()
}

/// `n` rows that move a little, so the bands have a width.
fn steady(n: usize) -> Vec<(DateTime<Utc>, f64)> {
    rows(&(0..n).map(|i| 2400.0 + (i % 7) as f64).collect::<Vec<_>>())
}

#[test]
fn test_the_constants_are_true_null_and_null() {
    assert!(CHANNEL_IS_ACTIVE);
    assert_eq!(CHANNEL_END_TIME, None);
    assert_eq!(CHANNEL_BREAK_POINT, None);
}

#[test]
fn test_fewer_than_twenty_rows_publish_no_channel_and_so_no_break_point() {
    for n in [0usize, 1, 2, 19] {
        let out = compute_structural_channels_sync(&steady(n));
        assert!(out.channels.is_empty(), "{n} rows published a channel");
    }
}

#[test]
fn test_twenty_rows_publish_one_channel_of_one_point_with_no_break_point() {
    let out = compute_structural_channels_sync(&steady(20));
    assert_eq!(out.channels.len(), 1);
    let ch = &out.channels[0];
    assert_eq!(ch.center_line.len(), 1);
    assert_eq!(ch.break_point, None);
    assert!(ch.is_active);
    assert_eq!(ch.end_time, None);
}

#[test]
fn test_more_rows_publish_one_channel_and_still_no_break_point() {
    // 21 rows is the first case with two centre-line points: before #200 the break point
    // became the time of the last one here and stayed so at every length above.
    for n in [21usize, 22, 39, 40, 50, 288] {
        let history = steady(n);
        let out = compute_structural_channels_sync(&history);
        assert_eq!(out.channels.len(), 1, "{n} rows");
        let ch = &out.channels[0];
        assert_eq!(ch.center_line.len(), n - 19, "{n} rows");
        assert_eq!(ch.break_point, None, "{n} rows");
        assert!(ch.is_active, "{n} rows");
        assert_eq!(ch.end_time, None, "{n} rows");
        // The lines are untouched by #200: the last point is still the newest row's.
        assert_eq!(ch.center_line.last().unwrap().time, history[n - 1].0.to_rfc3339());
        assert_eq!(ch.start_time, history[19].0.to_rfc3339());
    }
}

#[test]
fn test_a_value_far_outside_the_two_sigma_band_ends_nothing() {
    // Thirty flat rows and then five far above and five far below any band drawn before
    // them. No value is compared with a band, so there is still one channel, live, with no
    // end and no break point.
    let mut values = vec![2400.0; 30];
    values.extend([4800.0; 5]);
    values.extend([600.0; 5]);
    let history = rows(&values);
    let out = compute_structural_channels_sync(&history);
    assert_eq!(out.channels.len(), 1);
    let ch = &out.channels[0];
    let at = |line: &Vec<LinePoint>, i: usize| line[i].value.parse::<f64>().unwrap();
    // Row 30 (4800) against the band of the 20 rows before it (flat at 2400): outside.
    let before = 30 - 20; // the centre-line point whose window ends at row 29
    assert_eq!(at(&ch.upper_2sd, before), 2400.0);
    assert!(history[30].1 > at(&ch.upper_2sd, before));
    assert!(history[35].1 < at(&ch.lower_2sd, 34 - 19));
    assert_eq!(ch.break_point, None);
    assert!(ch.is_active);
    assert_eq!(ch.end_time, None);
}

#[test]
fn test_the_published_json_keeps_the_three_fields() {
    // Non-breaking: the keys stay, for the consumers and generated types that name them.
    let out = compute_structural_channels_sync(&steady(25));
    let json = serde_json::to_value(&out).unwrap();
    let ch = &json["channels"][0];
    let map = ch.as_object().unwrap();
    for key in ["start_time", "end_time", "center_line", "upper_1sd", "lower_1sd", "upper_2sd", "lower_2sd", "is_active", "break_point"] {
        assert!(map.contains_key(key), "{key} is gone");
    }
    assert_eq!(map.len(), 9);
    assert_eq!(ch["break_point"], Value::Null);
    assert_eq!(ch["end_time"], Value::Null);
    assert_eq!(ch["is_active"], Value::Bool(true));
    assert_eq!(json["channels"].as_array().unwrap().len(), 1);
}

#[test]
fn test_a_snapshot_stored_before_200_still_reads() {
    // A stored row keeps what was published then: a time in break_point. It still parses.
    let old = r#"{"channels":[{"start_time":"2026-12-06T11:00:00+00:00","end_time":null,
        "center_line":[{"time":"2026-12-06T11:00:00+00:00","value":"2411.88"},{"time":"2026-12-06T11:50:00+00:00","value":"2413.12"}],
        "upper_1sd":[],"lower_1sd":[],"upper_2sd":[],"lower_2sd":[],
        "is_active":true,"break_point":"2026-12-06T11:50:00+00:00"}]}"#;
    let parsed: StructuralChannels = serde_json::from_str(old).unwrap();
    assert_eq!(parsed.channels[0].break_point.as_deref(), Some("2026-12-06T11:50:00+00:00"));
}

#[test]
fn test_the_state_hash_does_not_read_the_break_point() {
    // break_point, start_time, end_time and each point's time are left out of the state
    // hash (`ingest::strip_volatile_time_fields`), so the same state hashes alike with the
    // time published before #200 and with the null published since.
    let history = steady(25);
    let hashed = |channels: &StructuralChannels| {
        let mut value = serde_json::to_value(channels).unwrap();
        crate::ingest::strip_volatile_time_fields(&mut value);
        value
    };
    let now = compute_structural_channels_sync(&history);
    let mut before = now.clone();
    before.channels[0].break_point = Some(history[24].0.to_rfc3339());
    assert_eq!(hashed(&now), hashed(&before));
    assert!(hashed(&now)["channels"][0].get("break_point").is_none());
    assert_eq!(hashed(&now)["channels"][0]["is_active"], Value::Bool(true));
}

#[test]
fn test_the_spec_states_constants_and_no_breakout() {
    let text = include_str!("../../specs/core/snapshot.yaml");
    let spec: serde_yaml::Value = serde_yaml::from_str(text).unwrap();
    let schemas = &spec["components"]["schemas"];
    let channel = &schemas["RegressionChannel"];
    let describe = |v: &serde_yaml::Value| v["description"].as_str().unwrap_or_default().to_string();

    let whole = describe(channel);
    assert!(whole.contains("20-row moving average"), "{whole}");
    assert!(whole.contains("No regression is fitted"), "{whole}");
    assert!(whole.contains("constants"), "{whole}");

    let props = &channel["properties"];
    assert!(describe(&props["break_point"]).starts_with("Always null"), "{}", describe(&props["break_point"]));
    // Builds of main published 2.17.0 with the old time before this change, so the spec
    // must not date the null by the version.
    assert!(!describe(&props["break_point"]).contains("since 2.17.0"), "{}", describe(&props["break_point"]));
    assert!(describe(&props["break_point"]).contains("2.17.0 snapshots"), "{}", describe(&props["break_point"]));
    assert!(describe(&props["is_active"]).starts_with("Always true"), "{}", describe(&props["is_active"]));
    assert!(describe(&props["end_time"]).starts_with("Always null"), "{}", describe(&props["end_time"]));
    assert!(describe(&schemas["StructuralChannels"]["properties"]["channels"]).contains("no breakout is detected"));

    // The fields and the schema's name are kept.
    let required: Vec<&str> = channel["required"].as_sequence().unwrap().iter().filter_map(|v| v.as_str()).collect();
    for key in ["is_active", "break_point", "end_time"] {
        assert!(required.contains(&key), "{key} left the required list");
        assert!(props[key].is_mapping(), "{key} left the schema");
    }
    assert_eq!(props["break_point"]["nullable"].as_bool(), Some(true));
    assert_eq!(props["is_active"]["type"].as_str(), Some("boolean"));

    // The old claims are gone from the whole file.
    for gone in ["broke out", "ghosted", "freezing this channel", "Null if channel is still active"] {
        assert!(!text.contains(gone), "snapshot.yaml still says \"{gone}\"");
    }
    assert!(text.contains("Also in 2.17.0 (issue #200)"));
}
