//! Closed positions among the calls to action (issue #193): one quiet line, however many
//! are closed. Tested on the snapshot the issue describes, stored by the deployed worker
//! on 2026-12-06 (`testdata/events/live_2026-12-06.json`, the whole data block).
use super::*;
use chrono::Utc;
use serde_json::{json, Value};

fn live_data() -> SnapshotData {
    let doc: Value = serde_json::from_str(include_str!("../testdata/events/live_2026-12-06.json")).unwrap();
    serde_json::from_value(doc["data"].clone()).expect("the stored snapshot reads as SnapshotData")
}

fn closed_events(data: &SnapshotData) -> Vec<Value> {
    crate::events::events_block(data, None, false, Utc::now())
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == json!("closed_position"))
        .cloned()
        .collect()
}

#[test]
fn test_seven_closed_positions_are_one_quiet_event() {
    let data = live_data();
    assert_eq!(data.closed_positions.len(), 7);
    // What the worker stored that day: seven separate lines.
    let stored: Value = serde_json::from_str(include_str!("../testdata/events/live_2026-12-06.json")).unwrap();
    let stored_events = stored["data"]["derived_metrics"]["events"].as_array().unwrap();
    assert_eq!(stored_events.iter().filter(|e| e["kind"] == json!("closed_position")).count(), 7);
    assert_eq!(stored_events.iter().filter(|e| e["tier"] == json!("quiet")).count(), 15);

    let events = closed_events(&data);
    assert_eq!(events.len(), 1, "one line for the closed positions, not one each");
    let e = &events[0];
    assert_eq!(e["id"], json!("closed_positions"));
    assert_eq!(e["tier"], json!("quiet"));
    assert_eq!(e["title"], json!("POSITIONS CLOSED"));
    assert_eq!(e["card"], json!("closed_positions"));
    assert_eq!(e["deep_link"], json!("#event-closed-positions"));
    assert_eq!(e["numbers"]["count"], json!("7"));
    assert_eq!(e["what_changed"], json!("7 positions no longer exist on-chain."));
    assert_eq!(e["would_sign"], Value::Null);
    let text = e["text"].as_str().unwrap();
    assert_eq!(
        text,
        "7 closed positions, not counted in any total: Aero CL #3449558 (aero-cl-weth-usdc); Aero CL #5070258 (tracked-bet-5070258); Aero CL #5477100 (tracked-bet-5477100); Aero CL #5560041 (tracked-bet-5560041); Aero CL #5584842 (tracked-bet-5584842); Aero CL #6306299 (tracked-bet-6306299); Aero CL #6509593 (tracked-bet-6509593). Each one's NFT no longer exists: withdrawn and burned, or a mistyped nft_id."
    );
    // Every closed position is still named, and nothing else about the page moved.
    for c in &data.closed_positions {
        assert!(text.contains(&c.label), "{} is not named", c.label);
    }
    let all = crate::events::events_block(&data, None, false, Utc::now());
    let all = all.as_array().unwrap();
    assert_eq!(all.iter().filter(|e| e["tier"] == json!("top")).count(), 0);
    assert_eq!(all.iter().filter(|e| e["tier"] == json!("quiet")).count(), 15 - 7 + 1);
}

#[test]
fn test_one_closed_position_keeps_its_own_reason() {
    let mut data = live_data();
    data.closed_positions.truncate(1);
    let events = closed_events(&data);
    assert_eq!(events.len(), 1);
    let e = &events[0];
    assert_eq!(e["id"], json!("closed_positions"));
    assert_eq!(e["title"], json!("POSITION CLOSED"));
    assert_eq!(e["numbers"]["count"], json!("1"));
    assert_eq!(e["what_changed"], json!("Aero CL #3449558 (aero-cl-weth-usdc) no longer exists on-chain."));
    assert_eq!(
        e["text"],
        json!("Aero CL #3449558 (aero-cl-weth-usdc): NFT #3449558 does not exist on position manager 0x4857db576ee0e45f10525ec59527bfd10beec60b: withdrawn and burned, or a mistyped nft_id")
    );
}

#[test]
fn test_no_closed_position_is_no_event() {
    let mut data = live_data();
    data.closed_positions.clear();
    assert!(closed_events(&data).is_empty());
}

#[test]
fn test_the_one_line_keeps_its_since_while_the_list_grows() {
    let mut data = live_data();
    data.closed_positions.truncate(6);
    let first = crate::events::events_block(&data, None, false, "2026-12-05T00:00:00Z".parse().unwrap());
    let data = live_data();
    let next = crate::events::events_block(&data, Some(&first), true, "2026-12-06T00:00:00Z".parse().unwrap());
    let e = next.as_array().unwrap().iter().find(|e| e["kind"] == json!("closed_position")).unwrap();
    assert_eq!(e["since"], json!("2026-12-05T00:00:00+00:00"));
    assert_eq!(e["numbers"]["count"], json!("7"));
}

#[test]
fn test_the_mcp_quiet_lines_carry_one_closed_line() {
    let data = live_data();
    let mut v = serde_json::to_value(&data).unwrap();
    v["derived_metrics"]["events"] = crate::events::events_block(&data, None, false, Utc::now());
    let text = crate::events_text::events_lines(&v, Some("ok"));
    assert!(text.contains("• Quiet (8): optional"), "{text}");
    assert_eq!(text.matches("POSITIONS CLOSED: ").count(), 1, "{text}");
    assert_eq!(text.matches("POSITION CLOSED: ").count(), 0, "{text}");
}
