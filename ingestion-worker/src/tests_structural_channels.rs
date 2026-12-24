//! The structural channels and their break rule (#200, operator decision 2026-12-15).
//!
//! Every price here is a stored one: `testdata/structural_channels/price_rows_2026-12-02_2026-12-23.json`
//! holds every snapshot chudmax stored from 2026-12-02T00:00Z to 2026-12-23T23:38Z (1973
//! rows, 510 hourly closes; no row from 2026-12-10T19Z to 2026-12-11T13Z), read through
//! GET /v1/snapshot/historical. Its first 1050 rows are `testdata/below_bottom/price_rows.json`.
//! Where a case takes rows away (an hour with no stored reading) or uses a setting other
//! than the operator's 2 and 2, the test says so. Nothing here touches the network or needs
//! a database or a config.yaml.
//!
//! The golden block is rewritten with `NOCKNOCK_BLESS_CHANNELS=1 cargo test tests_structural_channels`.
use super::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn at(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

fn price_rows() -> Vec<PriceRow> {
    let doc: Value = serde_json::from_str(include_str!("../testdata/structural_channels/price_rows_2026-12-02_2026-12-23.json")).unwrap();
    assert_eq!(doc["row_count"], doc["rows"].as_array().unwrap().len());
    doc["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| PriceRow {
            at: at(r["at"].as_str().unwrap()),
            nock: r["nock"].as_str().and_then(|v| v.parse().ok()),
            eth: r["eth"].as_str().and_then(|v| v.parse().ok()),
        })
        .collect()
}

/// The end of the recording: the start of the hour after its last stored row.
const END: &str = "2026-12-24T00:00:00Z";
/// When the recording was read from chudmax.
const READ_AT: &str = "2026-12-24T00:02:47Z";

fn rule(band_sigma: f64, closes_outside: i64) -> StructuralChannelsConfig {
    StructuralChannelsConfig { band_sigma: Some(band_sigma), closes_outside: Some(closes_outside) }
}

/// The operator's settings of 2026-12-15: 2 sigma, 2 closes. Not a default.
fn operator_rule() -> StructuralChannelsConfig {
    rule(2.0, 2)
}

fn production() -> ChannelWindows {
    ChannelWindows::production()
}

/// The block a cycle in the hour starting at `through` publishes from `rows`.
fn block_at(rows: &[PriceRow], through: &str, cfg: Option<&StructuralChannelsConfig>) -> StructuralChannels {
    block_with(rows, at(through), cfg, production())
}

/// As a cycle's read gives it: the closes, and whether any row of the recording was stored
/// before the loaded window.
fn block_with(rows: &[PriceRow], through: DateTime<Utc>, cfg: Option<&StructuralChannelsConfig>, w: ChannelWindows) -> StructuralChannels {
    let loaded_from = through - chrono::Duration::hours(w.loaded_hours);
    let stored_before = rows.iter().any(|r| r.at < loaded_from);
    channels_from_closes(&hourly_closes(rows, through), cfg, through, w, Some(stored_before))
}

/// Every hourly close of the recording, as the channels read them.
fn all_closes(rows: &[PriceRow]) -> Vec<ChannelClose> {
    hourly_closes(rows, at(END))
        .iter()
        .filter_map(|c| c.nock.map(|v| ChannelClose { at: c.hour + chrono::Duration::hours(1), usd: v }))
        .collect()
}

fn index_at(closes: &[ChannelClose], t: &str) -> usize {
    closes.iter().position(|c| c.at == at(t)).unwrap_or_else(|| panic!("no close at {t}"))
}

fn window(b: &StructuralChannels) -> &ChannelWindow {
    b.window.as_ref().expect("the block states its window")
}

fn break_rule(b: &StructuralChannels) -> &ChannelBreakRule {
    b.break_rule.as_ref().expect("the block states its rule")
}

fn breaks(b: &StructuralChannels) -> Vec<(String, String)> {
    b.channels.iter().filter_map(|c| Some((c.break_point.clone()?, c.break_side.clone()?))).collect()
}

fn value_at(line: &[LinePoint], t: &str) -> f64 {
    let t = at(t).to_rfc3339();
    line.iter().find(|p| p.time == t).unwrap_or_else(|| panic!("no point at {t}")).value.parse().unwrap()
}

fn rfc(t: &str) -> String {
    at(t).to_rfc3339()
}

fn below(t: &str) -> (String, String) {
    (rfc(t), "below".to_string())
}

fn above(t: &str) -> (String, String) {
    (rfc(t), "above".to_string())
}

// ============================================================
// The series
// ============================================================

#[test]
fn test_the_recording_is_what_the_route_served() {
    let rows = price_rows();
    assert_eq!(rows.len(), 1973);
    assert_eq!(rows[0].at, at("2026-12-02T00:01:21.723770Z"));
    assert_eq!(rows[1972].at, at("2026-12-23T23:38:16.428504Z"));
    assert!(rows.iter().all(|r| r.nock.is_some() && r.eth.is_some()));
    // Its first 1050 rows are the below-bottom recording, row for row.
    let older: Value = serde_json::from_str(include_str!("../testdata/below_bottom/price_rows.json")).unwrap();
    let newer: Value = serde_json::from_str(include_str!("../testdata/structural_channels/price_rows_2026-12-02_2026-12-23.json")).unwrap();
    assert_eq!(older["rows"].as_array().unwrap()[..], newer["rows"].as_array().unwrap()[..1050]);
    // 510 hourly closes in 528 hours: the 18 hours from 12-10T19Z to 12-11T13Z stored nothing.
    let closes = all_closes(&rows);
    assert_eq!(closes.len(), 510);
    let gaps: Vec<(DateTime<Utc>, DateTime<Utc>)> =
        closes.windows(2).filter(|w| (w[1].at - w[0].at).num_hours() != 1).map(|w| (w[0].at, w[1].at)).collect();
    assert_eq!(gaps, vec![(at("2026-12-10T19:00:00Z"), at("2026-12-11T14:00:00Z"))]);
    // NOCK closed under $0.01 on 2026-12-16.
    let low = closes.iter().filter(|c| c.at > at("2026-12-16T00:00:00Z") && c.at <= at("2026-12-17T00:00:00Z")).map(|c| c.usd).fold(f64::INFINITY, f64::min);
    assert_eq!(low, 0.00983);
}

#[test]
fn test_a_close_is_the_last_stored_reading_of_its_hour_stamped_with_the_hours_end() {
    let rows = price_rows();
    let b = block_at(&rows, END, None);
    // The last row of 12-23 23:00-24:00 was stored at 23:38:16Z with NOCK at $0.010042.
    let last = b.closes.last().unwrap();
    assert_eq!((last.time.as_str(), last.value.as_str()), (rfc("2026-12-24T00:00:00Z").as_str(), "0.01004200"));
    assert_eq!(b.series, "nock_usd_hourly_close");
    // The hour in progress is not a close: a cycle at 23:40Z ends at the 23:00Z close.
    let mid = block_at(&rows, "2026-12-23T23:00:00Z", None);
    assert_eq!(mid.closes.last().unwrap().time, rfc("2026-12-23T23:00:00Z"));
    // One point per close on every line, at the close's own time.
    for ch in &b.channels {
        for line in [&ch.upper_1sd, &ch.lower_1sd, &ch.upper_2sd, &ch.lower_2sd] {
            assert_eq!(line.iter().map(|p| &p.time).collect::<Vec<_>>(), ch.center_line.iter().map(|p| &p.time).collect::<Vec<_>>());
        }
    }
}

#[test]
fn test_a_line_point_is_the_mean_and_deviation_of_the_twenty_closes_ending_at_it() {
    let rows = price_rows();
    let closes = all_closes(&rows);
    let b = block_at(&rows, END, None);
    let ch = &b.channels[0];
    for t in ["2026-12-17T01:00:00Z", "2026-12-20T12:00:00Z", "2026-12-24T00:00:00Z"] {
        let i = index_at(&closes, t);
        let w: Vec<f64> = closes[i - 19..=i].iter().map(|c| c.usd).collect();
        let mean = w.iter().sum::<f64>() / 20.0;
        let sd = (w.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 20.0).sqrt();
        assert!((value_at(&ch.center_line, t) - mean).abs() < 1e-8, "{t}");
        assert!((value_at(&ch.upper_1sd, t) - (mean + sd)).abs() < 1e-8, "{t}");
        assert!((value_at(&ch.lower_1sd, t) - (mean - sd)).abs() < 1e-8, "{t}");
        assert!((value_at(&ch.upper_2sd, t) - (mean + 2.0 * sd)).abs() < 1e-8, "{t}");
        assert!((value_at(&ch.lower_2sd, t) - (mean - 2.0 * sd)).abs() < 1e-8, "{t}");
    }
}

#[test]
fn test_twenty_equal_closes_have_a_band_of_no_width_and_are_inside_it() {
    // The recording never holds one price for 20 closes (its longest run is its first 17,
    // at $0.014176), so this one series is made up and says so: the recording's closes,
    // then its last price, $0.010042, held for 20 more hours. A window is measured from
    // its first close, so a flat window's mean is the close itself and its deviation is
    // exactly 0: rounding in the arithmetic never puts a flat close outside its band,
    // however narrow the band is set.
    let rows = price_rows();
    let mut closes: Vec<ChannelClose> = all_closes(&rows);
    let last = *closes.last().unwrap();
    assert_eq!(last.usd, 0.010042);
    for h in 1..=20 {
        closes.push(ChannelClose { at: last.at + chrono::Duration::hours(h), usd: last.usd });
    }
    let i = closes.len() - 1;
    for sigma in [2.0, 0.5, 0.000001] {
        assert_eq!(band_sides(&closes, sigma)[i], 0, "sigma {sigma}");
    }
    let hourly: Vec<HourClose> = closes.iter().map(|c| HourClose { hour: c.at - chrono::Duration::hours(1), nock: Some(c.usd), eth: None }).collect();
    let tight = rule(0.000001, 1);
    let b = channels_from_closes(&hourly, Some(&tight), closes[i].at, production(), Some(true));
    let ch = b.channels.last().unwrap();
    assert!(ch.is_active);
    for line in [&ch.center_line, &ch.upper_1sd, &ch.lower_1sd, &ch.upper_2sd, &ch.lower_2sd] {
        assert_eq!(line.last().unwrap().value, "0.01004200");
    }
    // The longest run of one price in the recording itself.
    let real = all_closes(&rows);
    let longest = real.iter().enumerate().map(|(k, c)| real[..=k].iter().rev().take_while(|x| x.usd == c.usd).count()).max().unwrap();
    assert_eq!(longest, 17);
}

/// The comparison `band_sides` made before it counted in whole numbers: floats.
fn float_side(w: &[ChannelClose], band_sigma: f64) -> i8 {
    let base = w[0].usd;
    let n = w.len() as f64;
    let mean = w.iter().map(|c| c.usd - base).sum::<f64>() / n;
    let sd = (w.iter().map(|c| (c.usd - base - mean).powi(2)).sum::<f64>() / n).sqrt();
    let dev = w[w.len() - 1].usd - base - mean;
    if dev > band_sigma * sd {
        1
    } else if dev < -(band_sigma * sd) {
        -1
    } else {
        0
    }
}

/// `first` held for `k` hourly closes, then `then` for the rest of 20.
fn step(first: f64, then: f64, k: usize) -> Vec<ChannelClose> {
    (0..20).map(|i| ChannelClose { at: at("2026-12-02T01:00:00Z") + chrono::Duration::hours(i as i64), usd: if i < k { first } else { then } }).collect()
}

#[test]
fn test_a_close_exactly_on_the_band_line_is_inside() {
    // No 20-close window of the recording ends exactly on a band line, so these windows
    // are made up and say so: each pair of neighbouring, different closes of the recording
    // (211 pairs), the first held and then the second. 16 closes at one price then 4 at
    // another put the last one exactly 2 sigma from the mean; 18 then 2, exactly 3; 10
    // then 10, exactly 1. On the line is inside. One close fewer at the new price is
    // outside, on the side the price moved to.
    let rows = price_rows();
    let closes = all_closes(&rows);
    let pairs: Vec<(f64, f64)> = closes.windows(2).filter(|w| w[0].usd != w[1].usd).map(|w| (w[0].usd, w[1].usd)).collect();
    assert_eq!(pairs.len(), 211);
    let mut float_calls_it_outside = BTreeMap::new();
    for (a, b) in &pairs {
        let moved: i8 = if b > a { 1 } else { -1 };
        for (name, sigma, on_the_line, outside) in [("2", 2.0, 16, 17), ("3", 3.0, 18, 19), ("1", 1.0, 10, 11)] {
            let w = step(*a, *b, on_the_line);
            assert_eq!(band_sides(&w, sigma)[19], 0, "{a} x {on_the_line} then {b} at {sigma} sigma");
            if float_side(&w, sigma) != 0 {
                *float_calls_it_outside.entry(name).or_insert(0) += 1;
            }
            assert_eq!(band_sides(&step(*a, *b, outside), sigma)[19], moved, "{a} x {outside} then {b} at {sigma} sigma");
        }
        // Well inside: half and half is 1 sigma, inside a 2 sigma band.
        assert_eq!(band_sides(&step(*a, *b, 10), 2.0)[19], 0);
    }
    // Why it is not a float comparison: rounding puts these on-the-line closes outside.
    assert_eq!(float_calls_it_outside, BTreeMap::from([("1", 54), ("2", 4), ("3", 32)]));

    // The break that made: the low of 2026-12-16, $0.00983, held for 20 closes, then the
    // close after it in the recording, $0.009856, twice, at band_sigma 3 and closes_outside 2
    // (not the operator's settings). The first is outside (19 then 1 is 4.36 sigma), the
    // second is on the line (18 then 2). One close outside is not two: no break.
    assert!(pairs.contains(&(0.00983, 0.009856)));
    let mut held: Vec<ChannelClose> = step(0.00983, 0.00983, 20);
    for h in [20, 21] {
        held.push(ChannelClose { at: held[0].at + chrono::Duration::hours(h), usd: 0.009856 });
    }
    assert_eq!(band_sides(&held, 3.0)[19..], [0, 1, 0]);
    assert_eq!((float_side(&held[1..21], 3.0), float_side(&held[2..22], 3.0)), (1, 1), "the float comparison called both outside");
    let three = BreakSettings { band_sigma: 3.0, closes_outside: 2 };
    assert_eq!(channel_spans(&held, Some(&three)), [ChannelSpan { start: 0, end: None, side: 0, from_break: false }]);
}

#[test]
fn test_the_side_is_counted_in_whole_numbers_and_agrees_with_the_floats_on_the_recording() {
    let rows = price_rows();
    let closes = all_closes(&rows);
    // A close in units of 0.00000001 USD is the close as published, digit for digit.
    for c in &closes {
        assert_eq!(format!("{:.8}", c.usd).replace('.', "").trim_start_matches('0'), close_units(c.usd).to_string());
    }
    assert_eq!(close_units(0.010715), 1_071_500);
    // band_sigma is read as the decimal it is written as.
    let ratio = |s: f64| {
        let (num, den) = sigma_ratio(s);
        (num.to_dec(), den.to_dec())
    };
    for (s, num, den) in [(2.0, "2", "1"), (1.5, "15", "10"), (2.1, "21", "10"), (0.05, "5", "100"), (0.000001, "1", "1000000"), (25.0, "25", "1")] {
        assert_eq!(ratio(s), (num.to_string(), den.to_string()), "{s}");
    }
    // On the 491 real 20-close windows no close is on a line, and the whole numbers say
    // what the floats said at every band tried: nothing published moved with this.
    let units: Vec<u128> = closes.iter().map(|c| close_units(c.usd)).collect();
    let mut windows = 0;
    for sigma in [1.0, 1.5, 2.0, 2.5, 3.0] {
        let sides = band_sides(&closes, sigma);
        assert_eq!(sides[..19], [0; 19]);
        for i in 19..closes.len() {
            assert_eq!(sides[i], float_side(&closes[i - 19..=i], sigma), "{} at {sigma} sigma", closes[i].at);
            // The same window with every close 2^70 times as large is summed beyond 128
            // bits, in the big integers: the same side, because the side has no scale.
            let huge: Vec<u128> = units[i - 19..=i].iter().map(|u| u << 70).collect();
            assert_eq!(band_side(&huge, &sigma_ratio(sigma)), sides[i]);
            windows += 1;
        }
    }
    assert_eq!(windows, 5 * 491);
    // And a window on the line stays on it at that size.
    let on_the_line: Vec<u128> = step(0.010715, 0.011012, 16).iter().map(|c| close_units(c.usd) << 70).collect();
    assert_eq!(band_side(&on_the_line, &sigma_ratio(2.0)), 0);
    let one_more: Vec<u128> = step(0.010715, 0.011012, 17).iter().map(|c| close_units(c.usd) << 70).collect();
    assert_eq!(band_side(&one_more, &sigma_ratio(2.0)), 1);
}

// ============================================================
// The rule off
// ============================================================

#[test]
fn test_with_the_rule_off_there_is_one_live_channel_and_no_break_is_measured() {
    let rows = price_rows();
    let both_unset = StructuralChannelsConfig::default();
    for cfg in [None, Some(&both_unset)] {
        let b = block_at(&rows, END, cfg);
        assert_eq!(b.status.as_deref(), Some("measured"));
        assert_eq!(b.channels.len(), 1);
        let ch = &b.channels[0];
        assert!(ch.is_active);
        assert_eq!(ch.break_point, None);
        assert_eq!(ch.end_time, None);
        assert_eq!(ch.break_side, None);
        assert_eq!(ch.started_by.as_deref(), Some("window"));
        // The 168 published closes, each with 20 closes ending at it.
        assert_eq!(ch.center_line.len(), 168);
        assert_eq!(ch.start_time, rfc("2026-12-17T01:00:00Z"));
        assert_eq!(ch.tested_from.as_deref(), Some(rfc("2026-12-17T01:00:00Z").as_str()));
        let r = break_rule(&b);
        assert_eq!(r.state, "off");
        assert_eq!((r.band_sigma, r.closes_outside), (None, None));
        assert_eq!(
            r.reason,
            "The break rule is off until set: operator_profile.structural_channels.band_sigma, operator_profile.structural_channels.closes_outside. There is no default. No close is compared with a band, so no break is measured."
        );
        // Nothing can move with no break: the window says nothing about settling.
        assert_eq!(window(&b).settled, None);
    }
}

#[test]
fn test_one_setting_alone_leaves_the_rule_off_and_names_the_other() {
    let rows = price_rows();
    let only_sigma = StructuralChannelsConfig { band_sigma: Some(2.0), closes_outside: None };
    let only_closes = StructuralChannelsConfig { band_sigma: None, closes_outside: Some(2) };
    for (cfg, missing, echoed) in [(&only_sigma, "closes_outside", (Some(2.0), None)), (&only_closes, "band_sigma", (None, Some(2)))] {
        let b = block_at(&rows, END, Some(cfg));
        let r = break_rule(&b);
        assert_eq!(r.state, "off");
        assert_eq!((r.band_sigma, r.closes_outside), echoed);
        assert!(r.reason.starts_with(&format!("The break rule is off until set: operator_profile.structural_channels.{missing}. There is no default.")), "{}", r.reason);
        assert_eq!(b.channels.len(), 1);
        assert_eq!(b.channels[0].break_point, None);
    }
}

#[test]
fn test_off_and_none_found_read_differently() {
    // The 24 closes ending 2026-12-03T00:00Z with the rule on at 6 sigma (not the
    // operator's setting): measured, and no close is outside a band that wide. The same
    // closes with the rule off: not measured. The channels are the same; the rule's state
    // tells them apart.
    let rows = price_rows();
    let wide = rule(6.0, 2);
    let on = block_at(&rows, "2026-12-03T00:00:00Z", Some(&wide));
    let off = block_at(&rows, "2026-12-03T00:00:00Z", None);
    for b in [&on, &off] {
        assert_eq!(b.channels.len(), 1);
        assert_eq!(b.channels[0].break_point, None);
        assert!(b.channels[0].is_active);
    }
    assert_eq!(on.channels, off.channels);
    assert_eq!(break_rule(&on).state, "on");
    assert_eq!((break_rule(&on).band_sigma, break_rule(&on).closes_outside), (Some(6.0), Some(2)));
    assert_eq!(break_rule(&off).state, "off");
    assert_eq!(window(&on).settled, Some(true));
    assert_eq!(window(&off).settled, None);
}

// ============================================================
// The rule on at the operator's 2 and 2
// ============================================================

#[test]
fn test_the_rule_on_at_two_sigma_and_two_closes_is_the_golden_block() {
    let rows = price_rows();
    let through = at(END);
    let history = PriceHistory {
        hour: through,
        window_hours: CHANNEL_LOADED_HOURS as f64,
        computed_at: at(READ_AT),
        rows: rows.iter().filter(|r| r.at >= through - chrono::Duration::hours(CHANNEL_LOADED_HOURS)).cloned().collect(),
        carried: false,
        // The recording starts on 2026-12-02, before the 336 hours read.
        stored_before: Some(true),
    };
    let on = OperatorProfile { structural_channels: Some(operator_rule()), ..OperatorProfile::default() };
    let block = channels_for_cycle(Some(&history), &on);
    let off = channels_for_cycle(Some(&history), &OperatorProfile::default());

    // What the cycle's bounded read gives is what every stored row gives.
    assert_eq!(StructuralChannels { computed_at: None, ..block.clone() }, block_at(&rows, END, Some(&operator_rule())));
    assert_eq!(block.computed_at.as_deref(), Some(rfc(READ_AT).as_str()));

    let w = window(&block);
    assert_eq!((w.loaded_hours, w.published_hours), (336, 168));
    assert_eq!((w.from.as_deref(), w.through.as_deref()), (Some(rfc("2026-12-17T01:00:00Z").as_str()), Some(rfc(END).as_str())));
    assert_eq!((w.closes_loaded, w.closes_published, w.settled), (318, 168, Some(true)));
    let r = break_rule(&block);
    assert_eq!((r.state.as_str(), r.band_sigma, r.closes_outside), ("on", Some(2.0), Some(2)));
    assert_eq!(
        r.reason,
        "The break rule is on: a channel ends when 2 hourly closes in a row, each one hour after the one before, are outside the 2 sigma band of the 20 closes ending at that close, on the same side. It ends at the first of them and a new channel starts there. A channel is not tested until it holds 20 closes."
    );

    // Five breaks in the seven days published, and the live channel after them.
    assert_eq!(
        breaks(&block),
        [above("2026-12-17T20:00:00Z"), above("2026-12-19T16:00:00Z"), above("2026-12-20T22:00:00Z"), above("2026-12-22T22:00:00Z"), below("2026-12-23T17:00:00Z")]
    );
    assert_eq!(block.channels.len(), 6);
    for (i, ch) in block.channels.iter().enumerate() {
        let live = i == 5;
        assert_eq!(ch.is_active, live);
        assert_eq!(ch.end_time, ch.break_point);
        assert_eq!(ch.break_point.is_none(), live);
        // The lines stop at the break, and the next channel starts at that same close.
        if let Some(bp) = &ch.break_point {
            assert_eq!(&ch.center_line.last().unwrap().time, bp);
            assert_eq!(&block.channels[i + 1].start_time, bp);
            assert_eq!(block.channels[i + 1].started_by.as_deref(), Some("break"));
        }
        assert_eq!(ch.start_time, ch.center_line[0].time);
    }
    // The first one started before the published window.
    assert_eq!(block.channels[0].started_by.as_deref(), Some("window"));
    assert_eq!(block.channels.iter().map(|c| c.center_line.len()).collect::<Vec<_>>(), [20, 45, 31, 49, 20, 8]);
    // The live channel holds 8 closes: it is not tested yet.
    assert_eq!(block.channels[5].tested_from, None);
    assert_eq!(block.channels[1].tested_from.as_deref(), Some(rfc("2026-12-18T15:00:00Z").as_str()));
    // A new channel starts from its own closes: one close, no width.
    let second = &block.channels[1];
    assert_eq!(second.center_line[0].value, block.closes.iter().find(|c| c.time == second.start_time).unwrap().value);
    assert_eq!(second.upper_2sd[0].value, second.lower_2sd[0].value);
    // The same closes either way.
    assert_eq!(block.closes, off.closes);
    assert_eq!(block.closes.len(), 168);
    assert_eq!(off.channels.len(), 1);

    // The other states the dashboard draws, from the same recording and the same code.
    // What a stored row keeps of the block with the rule on (ingest::slim_stored_data).
    let mut stored = serde_json::json!({ "derived_metrics": { "structural_channels": block } });
    slim_stored_channels(&mut stored);
    let stored = stored["derived_metrics"]["structural_channels"].clone();
    assert_eq!(stored["channels"].as_array().unwrap().len(), 6);
    assert!(stored["closes"].as_array().unwrap().is_empty());
    // 19 closes at 2026-12-02T19:00Z: no channel yet.
    let few = block_at(&rows, "2026-12-02T19:00:00Z", Some(&operator_rule()));
    assert_eq!((few.status.as_deref(), few.channels.len(), few.closes.len()), (Some("insufficient"), 0, 19));
    // Nothing read and nothing to carry forward.
    let unread = channels_for_cycle(None, &on);
    assert_eq!(unread.status.as_deref(), Some("unavailable"));
    // A week that holds the recording's one gap: no stored reading from 2026-12-10T19:00Z
    // to 12-11T13:00Z, so 18 hours have no close and no line point. The closes either
    // side are stamped 19:00Z and 14:00Z, the ends of their hours.
    let gap = block_at(&rows, "2026-12-14T00:00:00Z", Some(&operator_rule()));
    assert_eq!((gap.status.as_deref(), gap.closes.len()), (Some("measured"), 150));
    let gap_times: Vec<&str> = gap.closes.iter().map(|c| c.time.as_str()).collect();
    let before = gap_times.iter().position(|t| *t == rfc("2026-12-10T19:00:00Z")).expect("the last close before the gap");
    assert_eq!(gap_times[before + 1], rfc("2026-12-11T14:00:00Z"));

    let doc = serde_json::json!({
        "source": "testdata/structural_channels/price_rows_2026-12-02_2026-12-23.json: derived_metrics.structural_channels as a cycle at 2026-12-24T00:02:47Z publishes it from those stored rows (structural_channels::channels_for_cycle), with operator_profile.structural_channels {band_sigma: 2, closes_outside: 2} (rule_on_2_2) and with that block not set (rule_off); what a stored row keeps of rule_on_2_2 (stored_row_rule_on_2_2, structural_channels::slim_stored_channels); the block of the hour starting 2026-12-02T19:00Z, when the recording holds 19 closes, with the rule at 2 and 2 (insufficient_19_closes); the block of a cycle whose history could not be read with nothing carried forward, with the rule at 2 and 2 (unavailable); and the block of the hour starting 2026-12-14T00:00Z with the rule at 2 and 2, whose week holds the 18 hours with no stored reading from 2026-12-10T19:00Z to 2026-12-11T13:00Z (with_gap_through_2026_12_14)",
        "rule_on_2_2": block,
        "rule_off": off,
        "stored_row_rule_on_2_2": stored,
        "insufficient_19_closes": few,
        "unavailable": unread,
        "with_gap_through_2026_12_14": gap,
    });
    let actual = format!("{}\n", serde_json::to_string_pretty(&doc).unwrap());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/structural_channels/golden_channels.json");
    if std::env::var("NOCKNOCK_BLESS_CHANNELS").is_ok() {
        std::fs::write(path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(path).expect("testdata/structural_channels/golden_channels.json is checked in");
    assert!(actual == expected, "the channels changed; compare {path} with a fresh NOCKNOCK_BLESS_CHANNELS=1 run and `git diff` it");
}

#[test]
fn test_a_break_is_two_closes_outside_the_band_drawn_at_those_closes() {
    // 2026-12-05: NOCK closed at 19:00Z and at 20:00Z below the 2 sigma band of the 20
    // closes ending at each. The channel ends at 19:00Z.
    let rows = price_rows();
    let closes = all_closes(&rows);
    let b = block_at(&rows, "2026-12-05T20:00:00Z", Some(&operator_rule()));
    assert_eq!(breaks(&b), [below("2026-12-02T20:00:00Z"), below("2026-12-05T19:00:00Z")]);
    let ghost = &b.channels[1];
    for t in ["2026-12-05T19:00:00Z", "2026-12-05T20:00:00Z"] {
        let i = index_at(&closes, t);
        let w: Vec<f64> = closes[i - 19..=i].iter().map(|c| c.usd).collect();
        let mean = w.iter().sum::<f64>() / 20.0;
        let sd = (w.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 20.0).sqrt();
        assert!(closes[i].usd < mean - 2.0 * sd, "{t}");
    }
    // The ghost's last point is the band the first close fell out of.
    assert_eq!(closes[index_at(&closes, "2026-12-05T19:00:00Z")].usd, 0.008962);
    assert!(0.008962 < value_at(&ghost.lower_2sd, "2026-12-05T19:00:00Z"));
    assert_eq!(ghost.center_line.last().unwrap().time, rfc("2026-12-05T19:00:00Z"));
    assert_eq!((ghost.is_active, ghost.end_time.as_deref()), (false, Some(rfc("2026-12-05T19:00:00Z").as_str())));
    // An hour earlier the second close is not in: the first one alone ends nothing.
    let before = block_at(&rows, "2026-12-05T19:00:00Z", Some(&operator_rule()));
    assert_eq!(breaks(&before), [below("2026-12-02T20:00:00Z")]);
    assert!(before.channels.last().unwrap().is_active);
    assert_eq!(before.channels.last().unwrap().center_line.last().unwrap().time, rfc("2026-12-05T19:00:00Z"));
}

#[test]
fn test_one_close_outside_does_not_break() {
    // 2026-12-04T09:00Z closed below its band; 08:00Z and 10:00Z were inside theirs. The
    // channel that started 2026-12-02T20:00Z was tested by then and runs on.
    let rows = price_rows();
    let closes = all_closes(&rows);
    let sides = band_sides(&closes, 2.0);
    let i = index_at(&closes, "2026-12-04T09:00:00Z");
    assert_eq!((sides[i - 1], sides[i], sides[i + 1]), (0, -1, 0));
    assert!(!candidate(&closes, &sides, i, 2));
    let b = block_at(&rows, "2026-12-05T00:00:00Z", Some(&operator_rule()));
    assert_eq!(breaks(&b), [below("2026-12-02T20:00:00Z")]);
    let live = b.channels.last().unwrap();
    assert!(live.is_active);
    assert!(at(live.tested_from.as_deref().unwrap()) <= at("2026-12-04T09:00:00Z"));
    // With closes_outside 1 (not the operator's setting) that close alone ends it.
    let one = rule(2.0, 1);
    let b1 = block_at(&rows, "2026-12-05T00:00:00Z", Some(&one));
    assert!(breaks(&b1).contains(&below("2026-12-04T09:00:00Z")), "{:?}", breaks(&b1));
    assert!(break_rule(&b1).reason.starts_with("The break rule is on: a channel ends when 1 hourly close is outside the 2 sigma band"), "{}", break_rule(&b1).reason);
}

#[test]
fn test_two_closes_outside_on_opposite_sides_do_not_break() {
    // No two neighbouring closes of the recording are outside the 2 sigma band on opposite
    // sides, nor at 1.5 or 1 sigma. At band_sigma 0.05 (not the operator's setting) there
    // is one such pair in a tested channel: 2026-12-22T15:00Z closed below its band and
    // 16:00Z above. They are not a run. 16:00Z and 17:00Z, both above, are.
    let rows = price_rows();
    let closes = all_closes(&rows);
    for sigma in [2.0, 1.5, 1.0] {
        let s = band_sides(&closes, sigma);
        assert!(!(1..closes.len()).any(|i| s[i] != 0 && s[i - 1] == -s[i]), "sigma {sigma}");
    }
    let sides = band_sides(&closes, 0.05);
    let i = index_at(&closes, "2026-12-22T15:00:00Z");
    assert_eq!((sides[i], sides[i + 1], sides[i + 2]), (-1, 1, 1));
    assert!(!candidate(&closes, &sides, i, 2));
    assert!(candidate(&closes, &sides, i + 1, 2));
    let narrow = BreakSettings { band_sigma: 0.05, closes_outside: 2 };
    let spans = channel_spans(&closes, Some(&narrow));
    let span = spans.iter().find(|s| s.end == Some(i + 1)).expect("the channel ends at 16:00Z");
    // That channel was tested at 15:00Z: it held 20 closes by then.
    assert_eq!(span.start + CHANNEL_CLOSES - 1, i);
    assert_eq!(span.side, 1);
    assert!(!spans.iter().any(|s| s.end == Some(i)));
}

#[test]
fn test_an_hour_with_no_stored_reading_breaks_a_run() {
    let rows = price_rows();
    let closes = all_closes(&rows);
    // The recording's own gap, at band_sigma 1 (not the operator's setting): the closes of
    // 2026-12-10T19:00Z and 2026-12-11T14:00Z are neighbours, both below their bands, and 19
    // hours apart. No run starts at the first.
    let sides = band_sides(&closes, 1.0);
    let i = index_at(&closes, "2026-12-10T19:00:00Z");
    assert_eq!(closes[i + 1].at, at("2026-12-11T14:00:00Z"));
    assert_eq!((sides[i], sides[i + 1]), (-1, -1));
    assert!(!candidate(&closes, &sides, i, 2));
    assert!(candidate(&closes, &sides, i - 1, 2), "18:00Z and 19:00Z are an hour apart");

    // At the operator's 2 and 2: 2026-12-06 closed above its band at 16:00Z, 17:00Z, 18:00Z
    // and 19:00Z, and the channel ends at 16:00Z. Had the worker stored nothing between
    // 16:00Z and 17:00Z (those rows are taken out here, nothing is added), 16:00Z and
    // 18:00Z are both still above their bands but two hours apart: the channel ends at
    // 18:00Z, where 18:00Z and 19:00Z are an hour apart.
    let whole = block_at(&rows, "2026-12-07T00:00:00Z", Some(&operator_rule()));
    assert!(breaks(&whole).contains(&above("2026-12-06T16:00:00Z")));
    let without: Vec<PriceRow> = rows.iter().filter(|r| !(r.at >= at("2026-12-06T16:00:00Z") && r.at < at("2026-12-06T17:00:00Z"))).cloned().collect();
    assert!(without.len() < rows.len());
    let gapped = all_closes(&without);
    let s = band_sides(&gapped, 2.0);
    let j = index_at(&gapped, "2026-12-06T16:00:00Z");
    assert_eq!(gapped[j + 1].at, at("2026-12-06T18:00:00Z"));
    assert_eq!((s[j], s[j + 1], s[j + 2]), (1, 1, 1));
    let b = block_at(&without, "2026-12-07T00:00:00Z", Some(&operator_rule()));
    assert!(!breaks(&b).contains(&above("2026-12-06T16:00:00Z")), "{:?}", breaks(&b));
    assert!(breaks(&b).contains(&above("2026-12-06T18:00:00Z")), "{:?}", breaks(&b));
    assert!(!b.closes.iter().any(|c| c.time == rfc("2026-12-06T17:00:00Z")), "no close is made up for the empty hour");
}

#[test]
fn test_a_new_channel_is_not_tested_before_it_holds_twenty_closes() {
    // The channel that started at the break of 2026-12-02T20:00Z: 2026-12-03T01:00Z and
    // 02:00Z both closed below the band of the 20 closes ending at them, an hour apart.
    // It held 6 and 7 closes then, so it was not tested and did not end. Its first tested
    // close is its 20th, 2026-12-03T15:00Z.
    let rows = price_rows();
    let closes = all_closes(&rows);
    let sides = band_sides(&closes, 2.0);
    let i = index_at(&closes, "2026-12-03T01:00:00Z");
    assert!(candidate(&closes, &sides, i, 2));
    let b = block_at(&rows, "2026-12-05T00:00:00Z", Some(&operator_rule()));
    assert_eq!(breaks(&b), [below("2026-12-02T20:00:00Z")]);
    let live = b.channels.last().unwrap();
    assert_eq!(live.start_time, rfc("2026-12-02T20:00:00Z"));
    assert_eq!(live.started_by.as_deref(), Some("break"));
    assert_eq!(live.tested_from.as_deref(), Some(rfc("2026-12-03T15:00:00Z").as_str()));
    // Its points before that use its own closes only: at 01:00Z, the 6 from 20:00Z on.
    let own: Vec<f64> = closes[index_at(&closes, "2026-12-02T20:00:00Z")..=i].iter().map(|c| c.usd).collect();
    assert_eq!(own.len(), 6);
    assert!((value_at(&live.center_line, "2026-12-03T01:00:00Z") - own.iter().sum::<f64>() / 6.0).abs() < 1e-8);
    // The spans say the same: every break is at least 19 closes after the one before.
    let spans = channel_spans(&closes, Some(&BreakSettings { band_sigma: 2.0, closes_outside: 2 }));
    assert_eq!(spans.len(), 15);
    for s in &spans {
        if let Some(e) = s.end {
            assert!(e >= s.start + CHANNEL_CLOSES - 1, "{s:?}");
        }
    }
}

// ============================================================
// Fewer than 20 closes, and a history that could not be read
// ============================================================

#[test]
fn test_fewer_than_twenty_closes_publish_no_channel() {
    let rows = price_rows();
    for cfg in [None, Some(operator_rule())] {
        // 19 closes at 2026-12-02T19:00Z.
        let b = block_at(&rows, "2026-12-02T19:00:00Z", cfg.as_ref());
        assert!(b.channels.is_empty());
        assert_eq!(b.status.as_deref(), Some("insufficient"));
        assert_eq!(b.reason.as_deref(), Some("19 hourly closes in the 336 hours loaded; 20 are needed"));
        assert_eq!(b.closes.len(), 19, "the closes read are still published");
        assert_eq!(window(&b).closes_loaded, 19);
        // The 20th close makes one channel of one point.
        let b = block_at(&rows, "2026-12-02T20:00:00Z", cfg.as_ref());
        assert_eq!(b.status.as_deref(), Some("measured"));
        assert_eq!(b.reason, None);
        assert_eq!(b.channels.len(), 1);
        assert_eq!(b.channels[0].center_line.len(), 1);
        assert_eq!(b.channels[0].start_time, rfc("2026-12-02T20:00:00Z"));
        assert_eq!(b.channels[0].break_point, None, "a run's second close is not in yet");
    }
    // No stored row at all.
    let empty = channels_from_closes(&[], Some(&operator_rule()), at(END), production(), Some(false));
    assert_eq!(window(&empty).settled, Some(true), "nothing was ever stored: a young history");
    assert!(empty.channels.is_empty() && empty.closes.is_empty());
    assert_eq!(empty.reason.as_deref(), Some("0 hourly closes in the 336 hours loaded; 20 are needed"));
    // Closes loaded, none in the hours published: nothing stored for the last 8 days.
    let late = block_at(&rows, "2027-01-01T00:00:00Z", None);
    assert!(late.channels.is_empty() && late.closes.is_empty());
    assert_eq!(late.reason.as_deref(), Some("no hourly close in the 168 hours published"));
    assert_eq!(window(&late).closes_loaded, 144);
}

#[test]
fn test_the_default_block_is_the_block_of_no_closes() {
    let d = StructuralChannels::default();
    assert!(d.channels.is_empty() && d.closes.is_empty());
    assert_eq!(d.series, "nock_usd_hourly_close");
    assert_eq!(d.status.as_deref(), Some("insufficient"));
    assert_eq!(break_rule(&d).state, "off");
    assert_eq!((window(&d).from.as_deref(), window(&d).through.as_deref()), (None, None));
}

#[test]
fn test_an_unreadable_history_is_stated_and_nothing_is_invented() {
    let rows = price_rows();
    let on = OperatorProfile { structural_channels: Some(operator_rule()), ..OperatorProfile::default() };
    // Nothing read and nothing to carry forward.
    let b = channels_for_cycle(None, &on);
    assert!(b.channels.is_empty() && b.closes.is_empty());
    assert_eq!(b.status.as_deref(), Some("unavailable"));
    assert_eq!(b.reason.as_deref(), Some("the stored history could not be read this cycle"));
    assert_eq!(b.computed_at, None);
    assert_eq!(break_rule(&b).state, "on", "the settings are still stated");
    let w = window(&b);
    assert_eq!((w.from.as_deref(), w.through.as_deref(), w.closes_loaded, w.closes_published, w.settled), (None, None, 0, 0, None));

    // The read of 12-23 22:10Z carried into the next hour: measured as of the hour it was
    // read for, and it says so.
    let hour = at("2026-12-23T22:00:00Z");
    let carried = PriceHistory {
        hour,
        window_hours: 336.0,
        computed_at: at("2026-12-23T22:10:00Z"),
        rows: rows.iter().filter(|r| r.at < hour).cloned().collect(),
        carried: true,
        stored_before: None,
    };
    let c = channels_for_cycle(Some(&carried), &on);
    assert_eq!(c.status.as_deref(), Some("measured"));
    assert_eq!(c.reason.as_deref(), Some("the stored history could not be read this cycle; the last hourly closes read are used"));
    assert_eq!(c.computed_at.as_deref(), Some(rfc("2026-12-23T22:10:00Z").as_str()));
    assert_eq!(window(&c).through.as_deref(), Some(rfc("2026-12-23T22:00:00Z").as_str()));
    assert_eq!(c.closes.last().unwrap().time, rfc("2026-12-23T22:00:00Z"));
    let fresh = PriceHistory { carried: false, ..carried.clone() };
    assert_eq!(StructuralChannels { reason: None, ..c }, channels_for_cycle(Some(&fresh), &on));
}

/// A pool whose every query fails: nothing listens on port 1.
fn dead_db() -> PgPool {
    sqlx::postgres::PgPoolOptions::new().acquire_timeout(std::time::Duration::from_millis(200)).connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap()
}

#[tokio::test]
async fn test_the_hourly_read_is_one_query_an_hour_carried_forward_when_it_fails() {
    let rows = price_rows();
    let db = dead_db();
    let hours = price_history_hours(&OperatorProfile::default());
    assert_eq!(hours, 336.0, "the loaded window");
    // Nothing cached and the query fails: no history, and the block says so.
    let slot = std::sync::Mutex::new(None);
    assert_eq!(price_history_with(&slot, &db, at("2026-12-23T23:10:00Z"), hours).await, None);
    assert!(slot.lock().unwrap().is_none());

    // A read of this hour is served again without a query (this pool cannot answer one).
    let read = PriceHistory { hour: at("2026-12-23T23:00:00Z"), window_hours: hours, computed_at: at("2026-12-23T23:00:20Z"), rows: rows.clone(), carried: false, stored_before: Some(false) };
    *slot.lock().unwrap() = Some(read.clone());
    assert_eq!(price_history_with(&slot, &db, at("2026-12-23T23:59:59Z"), hours).await, Some(read.clone()));
    // In the next hour it is read again; that fails here, so the last read is carried.
    let next = price_history_with(&slot, &db, at("2026-12-24T00:00:05Z"), hours).await.expect("carried forward");
    assert!(next.carried);
    assert_eq!((next.hour, next.computed_at, next.rows.len(), next.stored_before), (read.hour, read.computed_at, rows.len(), Some(false)));
    // A read of another window is not carried into this one.
    assert_eq!(price_history_with(&slot, &db, at("2026-12-24T00:00:05Z"), hours + 24.0).await, None);
}

#[test]
fn test_one_read_serves_the_channels_and_the_signals() {
    // The signals' window (72 h + 12 h at the operator's settings) is inside the channels'
    // 336 h, so the cycle reads 336 h once. A signals window longer than that is read instead.
    let signals = BelowBottomConfig {
        lookback_hours: Some(72.0),
        knife_new_low_hours: Some(12.0),
        bottom_no_new_low_hours: Some(6.0),
        bottom_market_min_rebound_pct: Some(5.0),
        bottom_market_max_fade_pct: Some(3.0),
        bottom_nock_max_above_low_pct: Some(10.0),
        ..BelowBottomConfig::default()
    };
    let p = OperatorProfile { below_bottom: Some(signals.clone()), ..OperatorProfile::default() };
    assert_eq!(signals_window_hours(&p), Some(84.0));
    assert_eq!(price_history_hours(&p), 336.0);
    let long = OperatorProfile { below_bottom: Some(BelowBottomConfig { lookback_hours: Some(480.0), ..signals }), ..OperatorProfile::default() };
    assert_eq!(price_history_hours(&long), 492.0);
    assert_eq!(signals_window_hours(&OperatorProfile::default()), None);

    // The signals from the shared read are the signals from their own window's rows, at
    // every hour of 2026-12-16 (the day NOCK closed under $0.01 again).
    let rows = price_rows();
    let s = SignalSettings::from_config(p.below_bottom.as_ref().unwrap()).unwrap();
    for h in 0..24 {
        let hour = at("2026-12-16T00:00:00Z") + chrono::Duration::hours(h);
        let shared = PriceHistory {
            hour,
            window_hours: 336.0,
            computed_at: hour,
            rows: rows.iter().filter(|r| r.at >= hour - chrono::Duration::hours(336) && r.at < hour).cloned().collect(),
            carried: false,
            stored_before: None,
        };
        let own: Vec<PriceRow> = rows.iter().filter(|r| r.at >= hour - chrono::Duration::hours(84) && r.at < hour).cloned().collect();
        assert!(own.len() < shared.rows.len());
        let mut expected = signals_from_closes(&hourly_closes(&own, hour), &s);
        expected.computed_at = Some(hour.to_rfc3339());
        let got = signals_from_history(&p, Some(&shared)).expect("the signals are on");
        assert_eq!(serde_json::to_value(&got).unwrap(), serde_json::to_value(&expected).unwrap(), "{hour}");
        assert_eq!(got.status, "measured");
        // A carried read says so and is otherwise the same.
        let carried = signals_from_history(&p, Some(&PriceHistory { carried: true, ..shared })).unwrap();
        assert_eq!(carried.reason.as_deref(), Some("the stored history could not be read this cycle; the last hourly closes read are used"));
        assert_eq!(carried.line, got.line);
    }
    // No history: the signals say so, as before. No settings: no signals.
    let none = signals_from_history(&p, None).unwrap();
    assert_eq!(none.status, "unavailable");
    assert_eq!(none.line, "Signals: not measured (the stored history could not be read this cycle).");
    assert!(signals_from_history(&OperatorProfile::default(), None).is_none());
}

// ============================================================
// Stable while the window slides
// ============================================================

/// Per close time, the five line values of every channel with a point there.
fn points(b: &StructuralChannels) -> BTreeMap<String, BTreeSet<[String; 5]>> {
    let mut out: BTreeMap<String, BTreeSet<[String; 5]>> = BTreeMap::new();
    for ch in &b.channels {
        for (i, p) in ch.center_line.iter().enumerate() {
            out.entry(p.time.clone()).or_default().insert([
                p.value.clone(),
                ch.upper_1sd[i].value.clone(),
                ch.lower_1sd[i].value.clone(),
                ch.upper_2sd[i].value.clone(),
                ch.lower_2sd[i].value.clone(),
            ]);
        }
    }
    out
}

/// What `earlier` published at or after the first close `later` publishes, that `later`
/// does not publish the same: breaks, line points and closes.
fn lost(earlier: &StructuralChannels, later: &StructuralChannels) -> Vec<String> {
    let from = at(window(later).from.as_deref().unwrap());
    let inside = |t: &str| at(t) >= from;
    let mut out = Vec::new();
    let later_breaks = breaks(later);
    for b in breaks(earlier).into_iter().filter(|b| inside(&b.0)) {
        if !later_breaks.contains(&b) {
            out.push(format!("break {b:?}"));
        }
    }
    let later_points = points(later);
    for (t, set) in points(earlier).into_iter().filter(|(t, _)| inside(t)) {
        for p in set {
            if !later_points.get(&t).is_some_and(|s| s.contains(&p)) {
                out.push(format!("point {t} {p:?}"));
            }
        }
    }
    for c in earlier.closes.iter().filter(|c| inside(&c.time)) {
        if !later.closes.contains(c) {
            out.push(format!("close {c:?}"));
        }
    }
    out
}

/// Every hour of the recording in turn, as a cycle in that hour sees it: (hour, block).
fn slide(rows: &[PriceRow], cfg: &StructuralChannelsConfig, w: ChannelWindows) -> Vec<(DateTime<Utc>, StructuralChannels)> {
    let mut out = Vec::new();
    let mut t = at("2026-12-02T01:00:00Z");
    while t <= at(END) {
        out.push((t, block_with(rows, t, Some(cfg), w)));
        t += chrono::Duration::hours(1);
    }
    out
}

#[test]
fn test_a_published_break_never_moves_or_vanishes_while_the_window_slides() {
    // The 528 hours of the recording, one cycle an hour, with the worker's windows (336 h
    // loaded, 168 h published): from 2026-12-16 on, a close leaves the loaded window nearly
    // every hour. Everything a cycle published that is still inside the next cycle's
    // published window is published again unchanged: each break, each line point, each
    // close. And every one of those blocks is settled.
    let rows = price_rows();
    let blocks = slide(&rows, &operator_rule(), production());
    assert_eq!(blocks.len(), 528);
    let mut left_the_window = 0;
    let mut all_breaks = BTreeSet::new();
    for pair in blocks.windows(2) {
        let ((_, a), (t, b)) = (&pair[0], &pair[1]);
        assert_eq!(window(b).settled, Some(true), "{t}");
        assert_eq!(lost(a, b), Vec::<String>::new(), "{t}");
        if *t > at("2026-12-16T01:00:00Z") && window(b).closes_loaded <= window(a).closes_loaded {
            left_the_window += 1;
        }
        all_breaks.extend(breaks(b).into_iter().map(|x| x.0));
    }
    assert!(left_the_window > 150, "{left_the_window} slides dropped a close");
    // The same 14 breaks whichever hour they are read in, and they are the breaks counted
    // from the recording's first close.
    let closes = all_closes(&rows);
    let spans = channel_spans(&closes, Some(&BreakSettings { band_sigma: 2.0, closes_outside: 2 }));
    let from_the_start: BTreeSet<String> = spans.iter().filter_map(|s| s.end).map(|e| closes[e].at.to_rfc3339()).collect();
    assert_eq!(all_breaks, from_the_start);
    assert_eq!(all_breaks.len(), 14);
}

#[test]
fn test_settled_is_what_makes_it_so_on_shorter_windows() {
    // Shorter windows than the worker's, to slide past many more starts. Whenever the
    // later block is settled, nothing the earlier one published inside its window is lost.
    // With 40 hours loaded and 12 published, the closes before the first published one are
    // often too few: those blocks say `settled: false`, and in six of them a break
    // published the hour before is gone. Never in a settled one.
    let rows = price_rows();
    let mut lost_unsettled = BTreeMap::new();
    let mut settled_blocks = BTreeMap::new();
    for (loaded, published) in [(96, 48), (72, 24), (60, 12), (40, 12), (30, 8)] {
        let w = ChannelWindows { loaded_hours: loaded, published_hours: published };
        let blocks = slide(&rows, &operator_rule(), w);
        let mut settled = 0;
        for pair in blocks.windows(2) {
            let ((_, a), (t, b)) = (&pair[0], &pair[1]);
            let gone = lost(a, b);
            if window(b).settled == Some(true) {
                settled += 1;
                assert_eq!(gone, Vec::<String>::new(), "{loaded}/{published} at {t}");
            } else if gone.iter().any(|g| g.starts_with("break")) {
                *lost_unsettled.entry((loaded, published)).or_insert(0) += 1;
            }
        }
        settled_blocks.insert((loaded, published), settled);
    }
    assert_eq!(settled_blocks, BTreeMap::from([((96, 48), 340), ((72, 24), 331), ((60, 12), 324), ((40, 12), 39), ((30, 8), 29)]));
    assert_eq!(lost_unsettled, BTreeMap::from([((40, 12), 6)]));
}

#[test]
fn test_a_young_history_is_settled_because_nothing_was_stored_before_the_window() {
    // 2026-12-03T12:00Z: 36 closes, the rule on, and no 19 quiet closes in a row yet.
    // Nothing was stored before the first of them: the count starts at the first close
    // there is.
    let rows = price_rows();
    let two = BreakSettings { band_sigma: 2.0, closes_outside: 2 };
    let b = block_at(&rows, "2026-12-03T12:00:00Z", Some(&operator_rule()));
    let closes: Vec<ChannelClose> = all_closes(&rows).into_iter().filter(|c| c.at <= at("2026-12-03T12:00:00Z")).collect();
    assert_eq!(closes.len(), 36);
    assert_eq!(settle_index(&closes, &two), None);
    assert_eq!(window(&b).settled, Some(true));
    // The same hour with 35 hours loaded: the close of 01:00Z the day before is stored
    // before the window, and no quiet stretch says the count does not depend on it.
    let w = ChannelWindows { loaded_hours: 35, published_hours: 35 };
    let b = block_with(&rows, at("2026-12-03T12:00:00Z"), Some(&operator_rule()), w);
    assert_eq!(window(&b).closes_loaded, 35);
    assert_eq!(window(&b).settled, Some(false));
    // A read that could not say whether earlier rows are stored is not a young history.
    let closes_36 = hourly_closes(&rows, at("2026-12-03T12:00:00Z"));
    let settled_with = |stored_before| window(&channels_from_closes(&closes_36, Some(&operator_rule()), at("2026-12-03T12:00:00Z"), production(), stored_before)).settled;
    assert_eq!((settled_with(Some(false)), settled_with(None), settled_with(Some(true))), (Some(true), Some(false), Some(false)));
    // The cycle takes the answer from the hourly read, and a row of that read from before
    // the loaded window is an answer too (the signals' window can reach further back).
    let on = OperatorProfile { structural_channels: Some(operator_rule()), ..OperatorProfile::default() };
    let read = |hour: &str, stored_before| PriceHistory {
        hour: at(hour),
        window_hours: CHANNEL_LOADED_HOURS as f64,
        computed_at: at(hour),
        rows: rows.iter().filter(|r| r.at < at(hour)).cloned().collect(),
        carried: false,
        stored_before,
    };
    let young = |h: &PriceHistory| window(&channels_for_cycle(Some(h), &on)).settled;
    assert_eq!(young(&read("2026-12-03T12:00:00Z", Some(false))), Some(true));
    assert_eq!(young(&read("2026-12-03T12:00:00Z", Some(true))), Some(false));
    assert_eq!(young(&read("2026-12-03T12:00:00Z", None)), Some(false));
    // A read that reached further back than the 336 hours (the signals' window can) holds
    // rows from before the loaded window: those are the answer, whatever the read says of
    // the rows before itself. At band_sigma 1 (not the operator's setting) the block of
    // 2026-12-16T01:00Z, the first hour with a row older than its 336 hours, has no quiet
    // stretch before its first published close, so only the young-history answer could
    // settle it, and it must not. An hour earlier nothing is older, and it is young.
    let one = OperatorProfile { structural_channels: Some(rule(1.0, 2)), ..OperatorProfile::default() };
    let first_unsettled = slide(&rows, &rule(1.0, 2), production()).into_iter().find(|(_, b)| window(b).settled == Some(false)).map(|(t, _)| t);
    assert_eq!(first_unsettled, Some(at("2026-12-16T01:00:00Z")));
    let h = read("2026-12-16T01:00:00Z", Some(false));
    assert!(h.rows.iter().any(|r| r.at < h.hour - chrono::Duration::hours(CHANNEL_LOADED_HOURS)));
    assert_eq!(window(&channels_for_cycle(Some(&h), &one)).settled, Some(false));
    let before = read("2026-12-16T00:00:00Z", Some(false));
    assert!(!before.rows.iter().any(|r| r.at < before.hour - chrono::Duration::hours(CHANNEL_LOADED_HOURS)));
    assert_eq!(window(&channels_for_cycle(Some(&before), &one)).settled, Some(true));
    // The first 19 closes in a row that start no run end at 2026-12-04T08:00Z. A published
    // window that starts there or later is settled wherever its loaded window starts.
    let all = all_closes(&rows);
    let p = settle_index(&all, &two).unwrap();
    assert_eq!(all[p].at, at("2026-12-04T08:00:00Z"));
    let sides = band_sides(&all, 2.0);
    assert!((p - 18..=p).all(|i| !candidate(&all, &sides, i, 2)));
    assert!(candidate(&all, &sides, p - 19, 2));
}

/// The block counted from the recording's first close: the whole recording loaded.
fn from_the_first_close(rows: &[PriceRow], through: DateTime<Utc>, cfg: &StructuralChannelsConfig, published_hours: i64) -> StructuralChannels {
    block_with(rows, through, Some(cfg), ChannelWindows { loaded_hours: 24 * 365, published_hours })
}

#[test]
fn test_a_settled_block_is_the_block_counted_from_the_first_stored_close() {
    // What "settled" promises, checked against the one count that does not depend on any
    // window: the channels counted from the recording's first close. Every hour of the
    // recording, the worker's windows and five shorter ones, at the operator's 2 sigma
    // and at 1.5 and 1 (not the operator's settings; they start more runs). A settled
    // block's channels are that count's channels over the same published hours: every
    // break, every line point, every start. The recording's 18 hours with no stored
    // reading (2026-12-10T19Z to 12-11T12Z) pass the edge of each loaded window in turn:
    // an hour with no reading there does not make a history young.
    let rows = price_rows();
    // One thread per band: 3 x 6 x 528 blocks, each against its own whole count.
    let per_sigma = |name: &'static str, sigma: f64| {
        let cfg = rule(sigma, 2);
        let mut settled = BTreeMap::new();
        let mut unsettled_and_different = 0;
        for (loaded, published) in [(336, 168), (168, 84), (96, 48), (60, 24), (40, 12), (30, 8)] {
            let w = ChannelWindows { loaded_hours: loaded, published_hours: published };
            for (t, b) in slide(&rows, &cfg, w) {
                let whole = from_the_first_close(&rows, t, &cfg, published);
                assert_eq!(b.closes, whole.closes, "{loaded}/{published} sigma {sigma} at {t}");
                if window(&b).settled == Some(true) {
                    *settled.entry((name, loaded)).or_insert(0usize) += 1;
                    assert_eq!(breaks(&b), breaks(&whole), "{loaded}/{published} sigma {sigma} at {t}");
                    assert!(b.channels == whole.channels, "{loaded}/{published} sigma {sigma} at {t}: a line point, a start or a tested_from differs");
                } else if breaks(&b) != breaks(&whole) {
                    unsettled_and_different += 1;
                }
            }
        }
        (settled, unsettled_and_different)
    };
    let (mut settled, mut unsettled_and_different) = (BTreeMap::new(), 0);
    std::thread::scope(|scope| {
        let bands = [("2", 2.0), ("1.5", 1.5), ("1", 1.0)].map(|(name, sigma)| scope.spawn(move || per_sigma(name, sigma)));
        for band in bands {
            let (s, u) = band.join().expect("a band's blocks are the whole count's");
            settled.extend(s);
            unsettled_and_different += u;
        }
    });
    // 3,770 of the 9,504 blocks are settled. With the worker's windows every block is at 2
    // and at 1.5 sigma; at 1 sigma 59 are not, and say so.
    assert_eq!(settled.values().sum::<usize>(), 3770);
    assert_eq!((settled[&("2", 336)], settled[&("1.5", 336)], settled[&("1", 336)]), (528, 528, 469));
    // The flag is not idle: 875 blocks that say they are not settled publish other
    // breaks than that count.
    assert_eq!(unsettled_and_different, 875);
}

#[test]
fn test_a_gap_at_the_edge_of_the_loaded_window_is_not_a_young_history() {
    // 168 hours loaded and 84 published, band_sigma 1 (not the operator's setting). Through
    // 2026-12-17T20:00Z the hour just before the loaded window is 2026-12-10T19:00Z, the
    // first of the recording's 18 hours with no stored reading. Readings were stored
    // before it, so the history is not young, and no 19 closes in a row that start no run
    // lie before the first published close: the block is not settled. It publishes a
    // break at 2026-12-14T23:00Z; the count from the recording's first close has
    // 2026-12-14T18:00Z instead, inside the same published window.
    let rows = price_rows();
    let cfg = rule(1.0, 2);
    let w = ChannelWindows { loaded_hours: 168, published_hours: 84 };
    let through = at("2026-12-17T20:00:00Z");
    assert!(!rows.iter().any(|r| r.at >= at("2026-12-10T19:00:00Z") && r.at < at("2026-12-10T20:00:00Z")), "no reading in the hour before the loaded window");
    let b = block_with(&rows, through, Some(&cfg), w);
    let whole = from_the_first_close(&rows, through, &cfg, 84);
    assert_eq!(window(&b).from.as_deref(), Some(rfc("2026-12-14T09:00:00Z").as_str()));
    assert!(breaks(&b).contains(&below("2026-12-14T23:00:00Z")) && !breaks(&b).contains(&below("2026-12-14T18:00:00Z")), "{:?}", breaks(&b));
    assert!(breaks(&whole).contains(&below("2026-12-14T18:00:00Z")) && !breaks(&whole).contains(&below("2026-12-14T23:00:00Z")), "{:?}", breaks(&whole));
    assert_eq!(window(&b).settled, Some(false));
    assert_eq!(window(&whole).settled, Some(true));
}

// ============================================================
// The settings
// ============================================================

#[test]
fn test_the_settings_are_validated_and_have_no_default() {
    let state = |band_sigma: Option<f64>, closes_outside: Option<i64>| {
        let cfg = StructuralChannelsConfig { band_sigma, closes_outside };
        let (r, s) = break_rule_state(Some(&cfg));
        (r.state.clone(), r.reason.clone(), s)
    };
    // On: both set and valid. A fraction of a sigma is valid; so is one close.
    assert_eq!(state(Some(2.0), Some(2)).2, Some(BreakSettings { band_sigma: 2.0, closes_outside: 2 }));
    assert_eq!(state(Some(0.5), Some(1)).2, Some(BreakSettings { band_sigma: 0.5, closes_outside: 1 }));
    assert!(state(Some(2.5), Some(3)).1.contains("3 hourly closes in a row, each one hour after the one before, are outside the 2.5 sigma band"));
    // Invalid: named, and the rule is off.
    for (sigma, closes, named) in [
        (Some(0.0), Some(2), "operator_profile.structural_channels.band_sigma must be a number above 0"),
        (Some(-2.0), Some(2), "operator_profile.structural_channels.band_sigma must be a number above 0"),
        (Some(f64::NAN), Some(2), "operator_profile.structural_channels.band_sigma must be a number above 0"),
        (Some(f64::INFINITY), Some(2), "operator_profile.structural_channels.band_sigma must be a number above 0"),
        (Some(2.0), Some(0), "operator_profile.structural_channels.closes_outside must be a whole number of 1 or more"),
        (Some(2.0), Some(-1), "operator_profile.structural_channels.closes_outside must be a whole number of 1 or more"),
    ] {
        let (st, reason, settings) = state(sigma, closes);
        assert_eq!(st, "invalid", "{sigma:?} {closes:?}");
        assert!(reason.starts_with("The break rule is off: ") && reason.contains(named), "{reason}");
        assert!(reason.ends_with("No close is compared with a band, so no break is measured."), "{reason}");
        assert_eq!(settings, None);
    }
    // Both invalid: both named. One invalid and one missing: the invalid one is named.
    let (_, reason, _) = state(Some(0.0), Some(0));
    assert!(reason.contains("band_sigma must be") && reason.contains("closes_outside must be"), "{reason}");
    assert_eq!(state(Some(-1.0), None).0, "invalid");
    // An invalid value measures nothing: one live channel, as with the rule off.
    let rows = price_rows();
    let bad = rule(2.0, 0);
    let b = block_at(&rows, END, Some(&bad));
    assert_eq!(break_rule(&b).state, "invalid");
    assert_eq!((break_rule(&b).band_sigma, break_rule(&b).closes_outside), (Some(2.0), Some(0)), "echoed as written");
    assert_eq!(b.channels, block_at(&rows, END, None).channels);
    assert_eq!(window(&b).settled, None);
    // A value with no JSON form is not echoed.
    assert_eq!(break_rule_state(Some(&rule(f64::NAN, 2))).0.band_sigma, None);
    // No block at all.
    assert_eq!(break_rule_state(None).0.state, "off");
}

#[test]
fn test_the_settings_parse_and_the_example_config_fills_none_in() {
    let p: OperatorProfile = serde_yaml::from_str("treasury_floor_nock: 100000\nstructural_channels:\n  band_sigma: 2\n  closes_outside: 2\n").unwrap();
    assert_eq!(p.structural_channels, Some(operator_rule()));
    let half: OperatorProfile = serde_yaml::from_str("structural_channels:\n  band_sigma: 2.5\n").unwrap();
    assert_eq!(half.structural_channels, Some(StructuralChannelsConfig { band_sigma: Some(2.5), closes_outside: None }));
    let empty: OperatorProfile = serde_yaml::from_str("structural_channels: {}\n").unwrap();
    assert_eq!(empty.structural_channels, Some(StructuralChannelsConfig::default()));
    assert_eq!(OperatorProfile::default().structural_channels, None);
    let unset: OperatorProfile = serde_yaml::from_str("treasury_floor_nock: 100000\n").unwrap();
    assert_eq!(unset.structural_channels, None);
    // A count that is not a whole number does not load, like any mistyped setting.
    assert!(serde_yaml::from_str::<OperatorProfile>("structural_channels:\n  closes_outside: 2.5\n").is_err());
    assert!(serde_yaml::from_str::<OperatorProfile>("structural_channels:\n  band_sigma: wide\n").is_err());
    // The example config documents both keys, commented out.
    let example = include_str!("../config.yaml.example");
    for k in ["structural_channels:", "band_sigma:", "closes_outside:"] {
        let line = example.lines().find(|l| l.trim_start().trim_start_matches('#').trim_start().starts_with(k)).unwrap_or_else(|| panic!("config.yaml.example documents {k}"));
        assert!(line.trim_start().starts_with('#'), "commented out, never a default: {line}");
    }
    // And the example as shipped leaves the rule off.
    let shipped = load_app_config(concat!(env!("CARGO_MANIFEST_DIR"), "/config.yaml.example"), Some("/nonexistent/config.yaml"), false).unwrap();
    assert_eq!(shipped.profile().structural_channels, None);
}

// ============================================================
// Out of the state hash; no event, no push, never the directive
// ============================================================

fn live_2026_12_15() -> SnapshotEnvelope {
    serde_json::from_str(include_str!("../testdata/reserve_path/live_2026-12-15.json")).expect("the live snapshot parses")
}

#[test]
fn test_the_block_is_left_out_of_the_state_hash() {
    // The stored snapshot of 2026-12-15T04:09Z with four different blocks: the one it was
    // stored with, the rule off, the rule on with five breaks, and the hour before. One
    // hash, so the block never stores a row by itself (`store_snapshot` skips an unchanged
    // hash) and never changes the ETag of GET /v1/snapshot/latest.
    let rows = price_rows();
    let stored = live_2026_12_15().data;
    let mut off = stored.clone();
    off.derived_metrics.structural_channels = block_at(&rows, END, None);
    let mut on = stored.clone();
    on.derived_metrics.structural_channels = block_at(&rows, END, Some(&operator_rule()));
    let mut hour_before = stored.clone();
    hour_before.derived_metrics.structural_channels = block_at(&rows, "2026-12-23T23:00:00Z", Some(&operator_rule()));
    assert_ne!(on.derived_metrics.structural_channels, off.derived_metrics.structural_channels);
    assert_ne!(on.derived_metrics.structural_channels, hour_before.derived_metrics.structural_channels);
    assert_ne!(on.derived_metrics.structural_channels, stored.derived_metrics.structural_channels);
    let hash = compute_state_hash(&stored);
    for d in [&off, &on, &hour_before] {
        assert_eq!(compute_state_hash(d), hash);
        assert!(canonical_state_json(d)["derived_metrics"].get("structural_channels").is_none());
    }
    // The hash still moves with the wallet.
    let mut moved = on.clone();
    moved.wallet_balances[0].amount = "1".to_string();
    assert_ne!(compute_state_hash(&moved), hash);
}

#[test]
fn test_the_block_changes_no_directive_event_or_push() {
    // The wallet of 2026-12-15T04:09Z through the pure path of a cycle, four times: no rule
    // and no channels; the rule set with no channels; the rule set with the six channels of
    // 2026-12-24; those channels with no rule set. Everything but the block itself is the
    // same each time.
    let rows = price_rows();
    let prev = live_2026_12_15();
    let raw = ladder::stored_book(&prev.data).raw;
    let base = OperatorProfile {
        treasury_floor_nock: 100_000.0,
        lp_floor_tolerance_bps: 1000,
        tax_reserve_ratio: 0.40,
        target_weights_bps: TargetWeightsBps { treasury: 7500, uniswap_lp: 2000, cash: 500 },
        cash_reserve_usdc: Some(950.0),
        ladder_bottom_usd: Some(0.01),
        ..OperatorProfile::default()
    };
    let with_rule = OperatorProfile { structural_channels: Some(operator_rule()), ..base.clone() };
    let now = at("2026-12-15T04:14:00Z");
    let cycle = |profile: &OperatorProfile, block: StructuralChannels| {
        let dm = compute_derived_metrics_with_fills(
            &raw, 0.0, profile, block, &[], &LedgerAggregate::default(), &MarketRegime::default(), &PlanContext::none(), None,
        );
        let action = dm.global_status.shot_advice_action.clone();
        let details = dm.global_status.shot_advice_details.clone();
        let (mut data, mut notes) = cycle_snapshot_data(raw.clone(), dm, Some(&prev.data), &now.to_rfc3339());
        attach_ladder_suggestion(&mut data, profile, now);
        attach_exit_preview(&mut data);
        attach_maintenance_and_events(&mut data, profile, Some(&prev), 3600, now);
        notes.extend(below_bottom_push(prev.data.derived_metrics.below_bottom.as_ref(), data.derived_metrics.below_bottom.as_ref()));
        notes.extend(bet_field_push(&data));
        let push = cycle_notification_with_closed(
            Some("SOMETHING ELSE"), &action, &details, None, None, None, &notes, None,
        );
        (data, action, details, notes, push)
    };
    let (plain, action, details, notes, push) = cycle(&base, StructuralChannels::default());
    assert!(push.is_some(), "a directive change is pushed, so the comparison below compares a real push");
    let with_breaks = block_at(&rows, END, Some(&operator_rule()));
    assert_eq!(with_breaks.channels.len(), 6);
    for (profile, block) in [(&with_rule, StructuralChannels::default()), (&with_rule, with_breaks.clone()), (&base, with_breaks.clone())] {
        let (data, a, d, n, p) = cycle(profile, block.clone());
        assert_eq!((&a, &d), (&action, &details), "the directive");
        assert_eq!(n, notes, "the pushed notes");
        assert_eq!(p, push, "the push");
        assert_eq!(data.derived_metrics.events, plain.derived_metrics.events, "the events");
        assert_eq!(data.derived_metrics.structural_channels, block, "the block is published as given");
        // Everything but the block and the three clocks the pure path stamps with the
        // time it runs (the chart series' time points and the high-water mark's date).
        let without = |d: &SnapshotData| {
            let mut v = serde_json::to_value(d).unwrap();
            let dm = v["derived_metrics"].as_object_mut().unwrap();
            dm.remove("structural_channels");
            for series in ["asset_aggregation_series", "strategy_counterfactual", "total_value_vs_baseline"] {
                assert!(dm[series].as_object_mut().unwrap().remove("time_points").is_some());
            }
            assert!(dm["global_status"].as_object_mut().unwrap().remove("high_water_mark_date").is_some());
            v
        };
        assert_eq!(without(&data), without(&plain), "nothing else in the snapshot");
        assert_eq!(compute_state_hash(&data), compute_state_hash(&plain));
    }
    assert!(plain.derived_metrics.events.as_ref().and_then(|e| e.as_array()).is_some_and(|e| !e.is_empty()), "the events were built");
    // The modules that decide a push, an event and their text never name the block.
    for (name, source) in [
        ("notify.rs", include_str!("notify.rs")),
        ("events.rs", include_str!("events.rs")),
        ("events_text.rs", include_str!("events_text.rs")),
        ("mcp_text.rs", include_str!("mcp_text.rs")),
    ] {
        for word in ["structural_channels", "StructuralChannels", "RegressionChannel", "break_point", "break_rule"] {
            assert!(!source.contains(word), "{name} names {word}");
        }
    }
}

// ============================================================
// What a stored row and the history route carry
// ============================================================

#[test]
fn test_a_stored_row_keeps_the_rule_and_the_times_without_the_points() {
    let rows = price_rows();
    let mut data = live_2026_12_15().data;
    data.derived_metrics.structural_channels = block_at(&rows, END, Some(&operator_rule()));
    let full = serde_json::to_value(&data).unwrap();
    let mut stored = full.clone();
    slim_stored_data(&mut stored);
    let (f, s) = (&full["derived_metrics"]["structural_channels"], &stored["derived_metrics"]["structural_channels"]);
    assert!(f.get("detail_note").is_none());
    assert_eq!(s["detail_note"], format!("the line points and the closes are {STORED_DETAIL_NOTE}"));
    assert_eq!(s["closes"], serde_json::json!([]));
    for k in ["series", "status", "reason", "break_rule", "window", "computed_at", "note"] {
        assert_eq!(s[k], f[k], "{k}");
    }
    assert_eq!(s["channels"].as_array().unwrap().len(), 6);
    for (a, b) in f["channels"].as_array().unwrap().iter().zip(s["channels"].as_array().unwrap()) {
        for k in ["start_time", "end_time", "is_active", "break_point", "started_by", "tested_from", "break_side"] {
            assert_eq!(a[k], b[k], "{k}");
        }
        for k in ["center_line", "upper_1sd", "lower_1sd", "upper_2sd", "lower_2sd"] {
            assert_eq!(b[k], serde_json::json!([]), "{k}");
        }
    }
    // A few KB in the row instead of the whole block, and it reads back (the latest stored
    // row is served after a restart until the first cycle).
    let (slim, whole) = (serde_json::to_string(s).unwrap().len(), serde_json::to_string(f).unwrap().len());
    assert!(slim < 4000 && whole > 60_000, "{slim} {whole}");
    let back: SnapshotData = serde_json::from_value(stored).expect("the stored row parses");
    assert_eq!(back.derived_metrics.structural_channels.channels.len(), 6);
    assert_eq!(breaks(&back.derived_metrics.structural_channels), breaks(&data.derived_metrics.structural_channels));
}

#[test]
fn test_the_history_route_carries_neither_the_channels_nor_the_closes() {
    let rows = price_rows();
    let mut data = live_2026_12_15().data;
    data.derived_metrics.structural_channels = block_at(&rows, END, Some(&operator_rule()));
    slim_historical_payload(&mut data);
    let b = &data.derived_metrics.structural_channels;
    assert!(b.channels.is_empty() && b.closes.is_empty());
    assert_eq!(break_rule(b).state, "on");
}

#[test]
fn test_a_snapshot_stored_before_200_still_reads_and_says_what_it_was_drawn_on() {
    // The live snapshot of 2026-12-15 was stored by a build that drew the channel on the
    // stored total portfolio value and put the last point's time in break_point.
    let old = live_2026_12_15().data.derived_metrics.structural_channels;
    assert_eq!(old.series, "total_portfolio_usd_stored_rows");
    assert_eq!((old.status, old.break_rule, old.window, old.computed_at), (None, None, None, None));
    assert!(old.closes.is_empty());
    let ch = &old.channels[0];
    assert_eq!(ch.break_point.as_deref(), Some(ch.center_line.last().unwrap().time.as_str()));
    assert_eq!((ch.started_by.as_deref(), ch.tested_from.as_deref(), ch.break_side.as_deref()), (None, None, None));
    // Storing it again leaves it as it was: it has no window to slim.
    let mut v = serde_json::to_value(live_2026_12_15().data).unwrap();
    let before = v["derived_metrics"]["structural_channels"].clone();
    slim_stored_channels(&mut v);
    assert_eq!(v["derived_metrics"]["structural_channels"], before);
}

// ============================================================
// The spec
// ============================================================

#[test]
fn test_the_spec_names_every_field_the_block_publishes() {
    let text = include_str!("../../specs/core/snapshot.yaml");
    let spec: serde_yaml::Value = serde_yaml::from_str(text).unwrap();
    let schemas = &spec["components"]["schemas"];
    let describe = |v: &serde_yaml::Value| v["description"].as_str().unwrap_or_default().to_string();
    let rows = price_rows();
    let block = serde_json::to_value(block_at(&rows, END, Some(&operator_rule()))).unwrap();

    let named = |schema: &serde_yaml::Value, value: &Value, what: &str| {
        for key in value.as_object().unwrap().keys() {
            assert!(schema["properties"][key.as_str()].is_mapping(), "snapshot.yaml {what} does not name `{key}`");
        }
    };
    let top = &schemas["StructuralChannels"];
    named(top, &block, "StructuralChannels");
    assert!(top["properties"]["detail_note"].is_mapping(), "the stored row's note");
    named(&top["properties"]["break_rule"], &block["break_rule"], "StructuralChannels.break_rule");
    named(&top["properties"]["window"], &block["window"], "StructuralChannels.window");
    named(&top["properties"]["closes"]["items"], &block["closes"][0], "StructuralChannels.closes[]");
    let channel = &schemas["RegressionChannel"];
    assert_eq!(top["properties"]["channels"]["items"]["$ref"].as_str(), Some("#/components/schemas/RegressionChannel"));
    named(channel, &block["channels"][0], "RegressionChannel");
    named(&channel["properties"]["center_line"]["items"], &block["channels"][0]["center_line"][0], "RegressionChannel.center_line[]");

    // What it is, in words.
    let whole = describe(channel);
    assert!(whole.contains("No regression is fitted"), "{whole}");
    assert!(whole.contains("20 closes"), "{whole}");
    let props = &channel["properties"];
    assert!(describe(&props["break_point"]).contains("first close of the run"), "{}", describe(&props["break_point"]));
    assert!(describe(&props["break_point"]).contains("says nothing was measured"), "{}", describe(&props["break_point"]));
    assert!(describe(&props["is_active"]).starts_with("True for the last channel"), "{}", describe(&props["is_active"]));
    assert_eq!(props["break_point"]["nullable"].as_bool(), Some(true));
    assert_eq!(props["end_time"]["nullable"].as_bool(), Some(true));
    assert_eq!(props["is_active"]["type"].as_str(), Some("boolean"));
    // The fields a consumer keyed on before are still required; the new ones are not, so
    // a snapshot stored before v0.12.0 is still valid.
    let required: Vec<&str> = channel["required"].as_sequence().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert_eq!(required, ["start_time", "end_time", "center_line", "upper_1sd", "lower_1sd", "upper_2sd", "lower_2sd", "is_active", "break_point"]);
    assert_eq!(top["required"].as_sequence().unwrap().iter().filter_map(|v| v.as_str()).collect::<Vec<_>>(), ["channels"]);
    let states: Vec<&str> = top["properties"]["break_rule"]["properties"]["state"]["enum"].as_sequence().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert_eq!(states, ["on", "off", "invalid"]);
    let statuses: Vec<&str> = top["properties"]["status"]["enum"].as_sequence().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert_eq!(statuses, ["measured", "insufficient", "unavailable"]);
    // The published values are what the spec lists.
    assert!(states.contains(&block["break_rule"]["state"].as_str().unwrap()));
    assert!(statuses.contains(&block["status"].as_str().unwrap()));
    assert_eq!(block["series"], "nock_usd_hourly_close");
    assert!(describe(&top["properties"]["series"]).contains("nock_usd_hourly_close"));
    assert!(describe(&top["properties"]["series"]).contains("total_portfolio_usd_stored_rows"));

    // The interim wording (always null, constants) and the old claims are gone.
    for gone in ["broke out", "ghosted on break", "freezing this channel", "Null if channel is still active", "Always null", "Always true", "no breakout is detected"] {
        assert!(!text.contains(gone), "snapshot.yaml still says \"{gone}\"");
    }
    assert!(text.contains("Also in 2.17.0 (issue #200;"));
    assert!(text.contains("operator_profile.structural_channels"));
    assert_eq!(SNAPSHOT_SPEC_VERSION, "2.17.0");
}

// ============================================================
// The hourly read, run for real against a scratch PostgreSQL
// ============================================================
//   NOCKNOCK_SCRATCH_DATABASE_URL=postgres://…/nocknock_scratch cargo test scratch_database -- --ignored --test-threads=1

#[tokio::test]
#[ignore = "needs NOCKNOCK_SCRATCH_DATABASE_URL (a migrated scratch PostgreSQL)"]
async fn test_structural_channel_history_read_against_a_scratch_database() {
    let url = std::env::var("NOCKNOCK_SCRATCH_DATABASE_URL").expect("NOCKNOCK_SCRATCH_DATABASE_URL is set");
    let db = PgPool::connect(&url).await.expect("scratch database reachable");
    let name: String = sqlx::query("SELECT current_database() AS n").fetch_one(&db).await.unwrap().get("n");
    assert!(name.ends_with("_scratch"), "refusing to run against database {name:?}: its name must end in _scratch");
    sqlx::migrate!("./migrations").run(&db).await.expect("every migration applies");
    // This test's own rows, in 2098, where no real snapshot is and no other test writes:
    // the recording's first 30 hours, moved there row for row.
    let shift = at("2098-03-01T00:00:00Z") - at("2026-12-02T00:00:00Z");
    let (since, until) = (at("2098-02-01T00:00:00Z"), at("2098-04-01T00:00:00Z"));
    let cleanup = |db: PgPool| async move {
        sqlx::query("DELETE FROM snapshots WHERE generated_at >= $1 AND generated_at < $2").bind(since).bind(until).execute(&db).await.unwrap();
    };
    cleanup(db.clone()).await;
    let rows: Vec<PriceRow> = price_rows().into_iter().filter(|r| r.at < at("2026-12-03T06:00:00Z")).collect();
    for (i, r) in rows.iter().enumerate() {
        let data = serde_json::json!({ "derived_metrics": {
            "floor_breach": { "spot_price_usd": format!("{:.6}", r.nock.unwrap()) },
            "global_status": { "eth_price_usd": format!("{:.2}", r.eth.unwrap()) },
        } });
        sqlx::query("INSERT INTO snapshots (snapshot_id, generated_at, state_hash, version, data) VALUES ($1, $2, $3, $4, $5)")
            .bind(Uuid::new_v4())
            .bind(r.at + shift)
            .bind(format!("{:064}", i))
            .bind(SNAPSHOT_SPEC_VERSION)
            .bind(data)
            .execute(&db)
            .await
            .unwrap();
    }
    // A cycle at 06:10 of the second day reads the 336 hours before 06:00 once.
    let slot = std::sync::Mutex::new(None);
    let now = at("2098-03-02T06:10:00Z");
    let hours = price_history_hours(&OperatorProfile::default());
    let first = price_history_with(&slot, &db, now, hours).await.expect("the history is read");
    assert_eq!((first.hour, first.computed_at, first.carried), (at("2098-03-02T06:00:00Z"), now, false));
    assert_eq!(first.rows.len(), rows.len());
    assert_eq!(first.rows[0], PriceRow { at: rows[0].at + shift, nock: rows[0].nock, eth: rows[0].eth });
    // The read also says whether any row was stored before its window. Other tests may
    // have left rows in this database, so the answer is compared with a plain probe.
    let any_before = |db: PgPool, t: DateTime<Utc>| async move {
        let found: bool = sqlx::query("SELECT EXISTS (SELECT 1 FROM snapshots WHERE generated_at < $1) AS e").bind(t).fetch_one(&db).await.unwrap().get("e");
        found
    };
    let loaded = chrono::Duration::hours(CHANNEL_LOADED_HOURS);
    assert_eq!(first.stored_before, Some(any_before(db.clone(), first.hour - loaded).await));
    // A read that starts after this test's first row has that row before it.
    let (later, stored_before_later) = fetch_price_rows(&db, rows[0].at + shift + chrono::Duration::hours(1), first.hour).await.unwrap();
    assert!(later.len() < rows.len());
    assert_eq!(stored_before_later, Some(true));
    // The block from the database's rows is the block from the recording's, close for close.
    let on = OperatorProfile { structural_channels: Some(operator_rule()), ..OperatorProfile::default() };
    let from_db = channels_for_cycle(Some(&first), &on);
    let from_file = block_at(&rows, "2026-12-03T06:00:00Z", Some(&operator_rule()));
    assert_eq!(from_db.channels.len(), 2);
    assert_eq!(breaks(&from_db), [below("2098-03-01T20:00:00Z")]);
    assert_eq!(breaks(&from_file), [below("2026-12-02T20:00:00Z")]);
    assert_eq!(from_db.closes.iter().map(|c| &c.value).collect::<Vec<_>>(), from_file.closes.iter().map(|c| &c.value).collect::<Vec<_>>());
    assert_eq!(points(&from_db).into_values().collect::<Vec<_>>(), points(&from_file).into_values().collect::<Vec<_>>());
    assert_eq!(window(&from_db).closes_loaded, 30);

    // Later in the same hour the rows are gone from the table: no second query, the same rows.
    cleanup(db.clone()).await;
    let again = price_history_with(&slot, &db, at("2098-03-02T06:55:00Z"), hours).await.unwrap();
    assert_eq!(again, first);
    // The next hour is read again, and finds the table as it is now.
    let next = price_history_with(&slot, &db, at("2098-03-02T07:00:01Z"), hours).await.unwrap();
    assert_eq!((next.hour, next.rows.len(), next.carried), (at("2098-03-02T07:00:00Z"), 0, false));
    // A window that holds no row still answers.
    assert_eq!(next.stored_before, Some(any_before(db.clone(), next.hour - loaded).await));
    let empty = channels_for_cycle(Some(&next), &on);
    assert_eq!(empty.status.as_deref(), Some("insufficient"));
    assert!(empty.channels.is_empty());
}
