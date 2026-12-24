//! A bet emptied without burning its NFT (#216), on the deployed worker's own snapshot:
//! `testdata/bets/live_empty_v3_bet_2026-12-23.json` is GET /v1/snapshot/latest of
//! 2026-12-24 00:38 UTC (the evening of 2026-12-23 where the operator is), whole. The v3 bet
//! #6991992 was withdrawn in block 74387117 and its NFT not burned: liquidity 0, both
//! amounts 0, and `in_range` still true, because the price is between its ticks.
//!
//! The recording was made by the worker before the fix, so its card holds the untrue text
//! these tests replace. The data is never altered, except where a test needs a liquidity
//! that was not read, fees left in the NFT or a bet taken out of the gauge, which no recorded
//! snapshot holds.
use super::*;
use crate::tests_bets::{card, live_bets_pool, live_data, operator_bets, profile_with};
use serde_json::{json, Value};

const LIVE_EMPTY: &str = include_str!("../testdata/bets/live_empty_v3_bet_2026-12-23.json");
const LIVE_HELD: &str = include_str!("../testdata/bets/live_v3_bet_2026-12-19.json");
const V3_BET: &str = "uniswap-v3:base:6991992";
const EMPTY_LINE: &str = "Bet $0.009172–$0.01341 per NOCK on Uniswap v3 1.00%: empty: its liquidity was withdrawn and its NFT still exists; $0.00 now; $0.000000 uncollected in its NFT (WETH and NOCK, not AERO).";

fn rec() -> Value {
    serde_json::from_str(LIVE_EMPTY).expect("testdata/bets/live_empty_v3_bet_2026-12-23.json parses")
}

/// The recorded snapshot's data, and its cycle's bet detection: the gauge read, nothing staked.
fn live() -> (SnapshotData, BetDetection) {
    let env: SnapshotEnvelope = serde_json::from_str(LIVE_EMPTY).expect("the recording is a snapshot");
    let pool = live_bets_pool(&rec()["data"]["derived_metrics"]);
    let det = BetDetection { status: "ok".to_string(), block: Some(pool.block), pool: Some(pool), staked: Some(vec![]), ..Default::default() };
    (env.data, det)
}

fn build(data: &SnapshotData, det: &BetDetection) -> Value {
    card(data, &profile_with(Some(operator_bets())), det)
}

fn gate(c: &Value) -> &Value {
    c["gates"].as_array().unwrap().iter().find(|g| g["gate"] == json!("no_bet_in_range")).expect("the gate is stated")
}

fn bet_mut(data: &mut SnapshotData) -> &mut Position {
    data.positions.iter_mut().find(|p| p.position_id == V3_BET).unwrap()
}

/// The three bets of the 2026-12-19 recording, on the empty bet's snapshot.
fn held_positions() -> Vec<Position> {
    let held: Value = serde_json::from_str(LIVE_HELD).unwrap();
    serde_json::from_value(held["positions"].clone()).unwrap()
}

/// The recording rebuilt as a cycle builds it: the card, its field, then the events.
fn cycle() -> SnapshotData {
    let (mut data, det) = live();
    let prev = data.clone();
    let profile = profile_with(Some(operator_bets()));
    attach_bet_suggestion(&mut data, &profile, &det);
    attach_bet_field(&mut data, &profile, Some(&prev));
    data
}

fn events(data: &SnapshotData) -> Vec<Value> {
    let now = DateTime::parse_from_rfc3339("2026-12-24T00:38:17Z").unwrap().with_timezone(&Utc);
    events_block(data, None, false, now).as_array().unwrap().clone()
}

#[test]
fn test_the_recording_is_the_defect() {
    let (data, _) = live();
    let p = data.positions.iter().find(|p| p.position_id == V3_BET).unwrap();
    assert_eq!((p.liquidity_amount.as_str(), p.in_range, p.role.as_deref()), ("0", true, Some("bet")));
    let was = &rec()["data"]["derived_metrics"]["bet_suggestion"];
    assert_eq!((was["status"].clone(), gate(was)["status"].clone()), (json!("bet_in_range"), json!("fail")));
}

#[test]
fn test_an_empty_bet_blocks_nothing() {
    let (data, det) = live();
    let c = build(&data, &det);
    assert_eq!(*gate(&c), json!({ "gate": "no_bet_in_range", "status": "pass", "text": "No bet in range: 1 tracked, and it is empty (withdrawn)." }));
    // The status is what the other gates decide: they all pass on that snapshot.
    assert!(c["gates"].as_array().unwrap().iter().all(|g| g["status"] == json!("pass")), "{}", c["gates"]);
    assert_eq!((c["status"].clone(), c["shown"].clone(), c["tier"].clone()), (json!("ready"), json!(true), json!("top")));
    // The range and the amounts are the ones the deployed worker had worked out and held back.
    assert_eq!(c["suggestion"], rec()["data"]["derived_metrics"]["bet_suggestion"]["suggestion"]);
    assert!(c["floor_crossing"].is_object());
    // Another gate still decides: the gauge not fully read.
    let partial = BetDetection { status: "partial".to_string(), deferred: 1, ..det };
    assert_eq!(build(&data, &partial)["status"], json!("gauge_unread"));
}

#[test]
fn test_an_empty_bet_is_stated_as_empty_with_its_fees() {
    let (mut data, det) = live();
    let c = build(&data, &det);
    assert_eq!((c["bets"][0]["status"].clone(), c["bets"][0]["line"].clone()), (json!("empty"), json!(EMPTY_LINE)));
    assert_eq!(c["bets"][0]["fees_usd"], json!("0.000000"));
    // Fees left uncollected are still stated: the 2026-12-19 reading's figure.
    let owed = held_positions().into_iter().find(|p| p.position_id == V3_BET).unwrap().fees_usd;
    bet_mut(&mut data).fees_usd = owed;
    let c = build(&data, &det);
    assert_eq!(c["bets"][0]["fees_usd"], json!("0.053316"));
    assert!(c["bets"][0]["line"].as_str().unwrap().contains("$0.053316 uncollected in its NFT (WETH and NOCK, not AERO)"));
    // Out of its ticks it is empty too, never "it holds only WETH".
    bet_mut(&mut data).in_range = false;
    assert_eq!(build(&data, &det)["bets"][0]["status"], json!("empty"));
}

#[test]
fn test_an_unstaked_aero_bet_states_its_own_fees() {
    // #8777750 as recorded on 2026-12-19, staked: it earns AERO and has no fee figure.
    let (mut data, det) = live();
    let mut p = held_positions().into_iter().find(|p| p.position_id == "aerodrome-cl:base:8777750").unwrap();
    data.positions = vec![p.clone()];
    let b = build(&data, &det)["bets"][0].clone();
    assert_eq!((b["earns"].clone(), b["fees_usd"].clone()), (json!("aero"), Value::Null));
    assert!(b["line"].as_str().unwrap().ends_with("5.14 AERO earned ($2.05)."), "{}", b["line"]);
    // Taken out of the gauge, as the worker states such a row: collect() is simulated, so
    // there is a fee figure and no fees_note, and no AERO read is attempted.
    (p.staked_in_gauge, p.fees_note, p.unclaimed_aero, p.unclaimed_aero_usd) = (None, None, None, None);
    p.fees_usd = "0.053316".to_string();
    data.positions = vec![p.clone()];
    let b = build(&data, &det)["bets"][0].clone();
    assert_eq!((b["earns"].clone(), b["fees_usd"].clone(), b["staked"].clone()), (json!("swap_fees"), json!("0.053316"), json!(false)));
    assert!(b["line"].as_str().unwrap().ends_with("$0.053316 of swap fees uncollected (WETH and NOCK, not AERO)."), "{}", b["line"]);
    // Then withdrawn, its NFT kept.
    (p.liquidity_amount, p.amount0, p.amount1, p.amount_usd) = ("0".to_string(), "0.000000".to_string(), "0.000000".to_string(), "0.00".to_string());
    data.positions = vec![p];
    let b = build(&data, &det)["bets"][0].clone();
    assert_eq!((b["status"].clone(), b["fees_usd"].clone()), (json!("empty"), json!("0.053316")));
    assert_eq!(b["line"].as_str().unwrap().split(" per NOCK: ").nth(1).unwrap(), "empty: its liquidity was withdrawn and its NFT still exists; $0.00 now; $0.053316 uncollected in its NFT (WETH and NOCK, not AERO).");
}

#[test]
fn test_liquidity_that_was_not_read_is_not_empty() {
    let (mut data, det) = live();
    for unread in ["", "not read"] {
        bet_mut(&mut data).liquidity_amount = unread.to_string();
        assert!(!is_empty_position(bet_mut(&mut data)));
        let c = build(&data, &det);
        assert_eq!((c["status"].clone(), gate(&c)["status"].clone(), c["bets"][0]["status"].clone()), (json!("bet_in_range"), json!("fail"), json!("in_range")), "{unread:?}");
        assert_eq!(gate(&c)["text"], json!("A bet is in range (1 of 1 tracked): it is shown instead of a new one."));
    }
}

#[test]
fn test_the_field_does_not_count_an_empty_bet() {
    let data = cycle();
    let h = &data.derived_metrics.bet_suggestion.as_ref().unwrap()["heavy_side"];
    assert_eq!((h["status"].clone(), h["bets_counted"].clone(), h["bets_left_out"].clone()), (json!("no_bets"), json!(0), json!(0)));
    assert_eq!(h["text"], json!("Bet field: no bets counted this cycle. 1 bet is empty (#6991992): its liquidity was withdrawn."));
    // Tokens can be left uncollected in its NFT, so the text never says it holds nothing.
    let mut c = json!({ "pool": data.derived_metrics.bet_suggestion.as_ref().unwrap()["pool"], "bets": data.derived_metrics.bet_suggestion.as_ref().unwrap()["bets"] });
    c["bets"][0]["fees_usd"] = json!("0.053316");
    let h = bet_field_block(&c, Some(1530.0), &operator_bets(), Err("there is no previous snapshot to compare with"));
    assert_eq!(h["text"], json!("Bet field: no bets counted this cycle. 1 bet is empty (#6991992): its liquidity was withdrawn."));
    // An invalid levels list is said first, and the empty bet is still named.
    let mut bad = operator_bets();
    bad.heavy_side_levels_pct = Some(vec![40.0]);
    let h = bet_field_block(&c, Some(1530.0), &bad, Err("there is no previous snapshot to compare with"));
    assert_eq!(h["status"], json!("invalid"));
    assert!(h["text"].as_str().unwrap().ends_with("1 bet is empty (#6991992): its liquidity was withdrawn."), "{}", h["text"]);
}

#[test]
fn test_the_events_say_empty_and_the_suggestion_is_at_the_top() {
    let ev = events(&cycle());
    let by_id = |id: &str| ev.iter().find(|e| e["id"] == json!(id));
    let bet = by_id("bet:uniswap-v3:base:6991992").unwrap();
    assert_eq!(
        (bet["title"].clone(), bet["what_changed"].clone(), bet["text"].clone(), bet["tier"].clone()),
        (json!("BET EMPTY"), json!("A bet is empty: its liquidity was withdrawn and its NFT still exists."), json!(EMPTY_LINE), json!("quiet"))
    );
    assert_eq!(by_id("bet_suggestion:WETH/NOCK:ready").unwrap()["tier"], json!("top"));
    assert!(by_id("bet_suggestion:WETH/NOCK:bet_in_range").is_none() && by_id("bet_field:split").is_none());
}

#[test]
fn test_empty_and_held_bets_are_told_apart() {
    // The empty bet beside the two Aero CL bets as they stood on 2026-12-19.
    let (mut data, det) = live();
    data.positions.extend(held_positions().into_iter().filter(|p| p.position_id != V3_BET));
    let c = build(&data, &det);
    assert_eq!(gate(&c)["text"], json!("A bet is in range (1 of 3 tracked): it is shown instead of a new one."));
    data.positions.retain(|p| p.role.as_deref() != Some("bet") || is_empty_position(p) || !p.in_range);
    let c = build(&data, &det);
    assert_eq!(*gate(&c), json!({ "gate": "no_bet_in_range", "status": "pass", "text": "No bet in range: 2 tracked, 1 out of range (cashed out) and 1 empty (withdrawn)." }));
    let h = bet_field_block(&c, Some(1530.0), &operator_bets(), Err("there is no previous snapshot to compare with"));
    assert_eq!((h["bets_counted"].clone(), h["bets_left_out"].clone(), h["nock_pct"].clone()), (json!(1), json!(0), json!("100.0")));
}

#[test]
fn test_the_directive_counts_an_empty_bet_as_empty() {
    let (data, _) = live();
    let mut raw = stored_book(&data).raw;
    raw.bets.insert(V3_BET.to_string());
    raw.positions.retain(|p| p.position_id == V3_BET);
    assert_eq!(raw.positions.len(), 1);
    assert_eq!(lp_positions_summary(&raw).0, "No NOCK LP positions tracked. +1 WETH/NOCK bet, measured only (0 in range, 0 cashed out, 1 empty).");
}

#[test]
fn test_a_bet_with_liquidity_is_unchanged() {
    // The 2026-12-19 recording: every bet holds liquidity, and its card's bets, the gate and
    // the field are as that worker stated them.
    let held: Value = serde_json::from_str(LIVE_HELD).unwrap();
    let mut data = live_data();
    data.derived_metrics.global_status.eth_price_usd = Some(held["eth_price_usd"].as_str().unwrap().to_string());
    data.positions = held_positions();
    data.pool_mechanics = serde_json::from_value(held["pool_mechanics"].clone()).unwrap();
    assert!(data.positions.iter().all(|p| !is_empty_position(p)));
    let pool = live_bets_pool(&held);
    let det = BetDetection { status: "ok".to_string(), block: Some(pool.block), pool: Some(pool), staked: Some(vec![]), ..Default::default() };
    let c = build(&data, &det);
    assert_eq!(c["bets"], held["bet_suggestion"]["bets"]);
    assert_eq!(gate(&c)["text"], json!("A bet is in range (2 of 3 tracked): it is shown instead of a new one."));
}

/// The rebuilt card, its bet events and its MCP text, byte for byte: what
/// `frontend/src/emptyBet.fixture.ts` copies. Regenerate only for an intended change:
///   NOCKNOCK_BLESS_GOLDEN=1 cargo test test_golden_empty_bet
#[test]
fn test_golden_empty_bet() {
    let data = cycle();
    let bet = data.derived_metrics.bet_suggestion.clone().unwrap();
    let evs: Vec<Value> = events(&data).into_iter().filter(|e| e["card"] == json!("bet_suggestion")).collect();
    let text = crate::bet_suggest_text::bet_suggestion_lines(&json!({ "derived_metrics": { "bet_suggestion": bet } }), Some("ok"));
    assert!(text.contains(EMPTY_LINE), "{text}");
    let doc = json!({ "from": "tests_empty_bet.rs on testdata/bets/live_empty_v3_bet_2026-12-23.json", "bet_suggestion": bet, "events": evs, "text": text });
    let actual = serde_json::to_string_pretty(&doc).unwrap() + "\n";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/bets/golden_empty_bet.json");
    if std::env::var("NOCKNOCK_BLESS_GOLDEN").is_ok() {
        std::fs::write(path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(path).expect("testdata/bets/golden_empty_bet.json is checked in");
    assert!(actual == expected, "empty bet bytes changed; compare {path} with a fresh NOCKNOCK_BLESS_GOLDEN=1 run and `git diff` it");
}
