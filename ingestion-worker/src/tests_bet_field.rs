//! The bet field's heavy-side levels (#196; operator, 2026-12-06), on real data only:
//!
//! - the deployed worker's snapshot of 2026-12-06 16:15 UTC, rebuilt by
//!   `tests_bets::live_bet_card` (four bets; the field is 42.8% NOCK, 57.2% WETH);
//! - `testdata/bets/history_bet_field.json`, the stored snapshots from 2026-11-29 to
//!   2026-12-05 that the dashboard's bet field fixture copies (2.12.0, before the legs were
//!   stated, so the legs are worked out from each row's own pool price and ETH/USD).
//!
//! Where a test needs a level between two real shares, the level is chosen to fit the data;
//! the data is never altered.
use super::*;
use crate::tests_bets::{card, live_bet_card, live_bets, live_bets_pool, live_data, operator_bets, profile_with};
use serde_json::{json, Value};

const HISTORY: &str = include_str!("../testdata/bets/history_bet_field.json");
/// The operator's levels of 2026-12-06, as the example in config.yaml.example. One
/// operator's numbers, never a default.
const OPERATOR_LEVELS: [f64; 5] = [60.0, 65.0, 70.0, 75.0, 80.0];
/// Words NockNock's own text never uses about the bet field.
const ADVICE: [&str; 11] = ["should", "recommend", "best", "liquidate", "sell", "consider", "withdraw", "swap", "pull now", "you must", "!"];

fn history() -> Vec<Value> {
    let v: Value = serde_json::from_str(HISTORY).expect("testdata/bets/history_bet_field.json parses");
    v["rows"].as_array().unwrap().clone()
}

/// A stored row by its time: (its bet card, its ETH/USD).
fn row(at: &str) -> (Value, Option<f64>) {
    let r = history().into_iter().find(|r| r["meta"]["generated_at"] == json!(at)).unwrap_or_else(|| panic!("no stored row at {at}"));
    let card = r["data"]["derived_metrics"]["bet_suggestion"].clone();
    let eth = r["data"]["derived_metrics"]["global_status"]["eth_price_usd"].as_str().and_then(|s| s.parse().ok());
    (card, eth)
}

fn levels(l: &[f64]) -> NockBetsConfig {
    NockBetsConfig { heavy_side_levels_pct: Some(l.to_vec()), ..operator_bets() }
}

const ETH_LIVE: f64 = 1455.68;

fn live_card() -> Value {
    live_bet_card().0
}

/// The block of two stored rows, `was` then `now`.
fn between(was: &str, now: &str, l: &[f64]) -> Value {
    let (pc, pe) = row(was);
    let (nc, ne) = row(now);
    bet_field_block(&nc, ne, &levels(l), Ok((&pc, pe)))
}

/// The live card against the last stored row before it (2026-12-05 11:52 UTC).
fn live_after_last_row(l: &[f64]) -> Value {
    let (pc, pe) = row("2026-12-05T11:52:39.408510Z");
    bet_field_block(&live_card(), Some(ETH_LIVE), &levels(l), Ok((&pc, pe)))
}

fn t(h: &Value) -> &str {
    h["text"].as_str().unwrap()
}

fn assert_no_advice(text: &str) {
    let low = text.to_lowercase();
    for w in ADVICE {
        let hit = if w.chars().all(|c| c.is_ascii_alphabetic()) {
            low.split(|c: char| !c.is_ascii_alphabetic()).any(|x| x == w)
        } else {
            low.contains(w)
        };
        assert!(!hit, "advice word {w:?} in: {text}");
    }
}

// ------------------------------------------------------------------
// The setting
// ------------------------------------------------------------------

#[test]
fn test_the_levels_have_no_default_and_an_invalid_list_is_a_stated_config_error() {
    assert!(operator_bets().heavy_side_levels_pct.is_none());
    assert_eq!(heavy_side_levels(&operator_bets()), Ok(vec![]));
    assert_eq!(heavy_side_levels(&levels(&[])), Ok(vec![]));
    assert_eq!(heavy_side_levels(&levels(&OPERATOR_LEVELS)), Ok(OPERATOR_LEVELS.to_vec()));
    assert_eq!(heavy_side_levels(&levels(&[100.0])), Ok(vec![100.0]));
    for (l, want) in [
        (vec![50.0], "must list levels above 50 and at most 100; got 50 in [50]"),
        (vec![60.0, 101.0], "got 101 in [60, 101]"),
        (vec![-1.0], "got -1 in [-1]"),
        (vec![f64::NAN], "got NaN in [NaN]"),
        (vec![60.0, 60.0, 70.0], "must be in ascending order with no duplicates; got [60, 60, 70]"),
        (vec![70.0, 60.0], "must be in ascending order with no duplicates; got [70, 60]"),
    ] {
        let e = heavy_side_levels(&levels(&l)).unwrap_err();
        assert!(e.starts_with(BET_KEY_HEAVY_LEVELS) && e.contains(want), "{e}");
        // Stated in the snapshot, with the split, and no rule applies.
        let h = live_after_last_row(&l);
        assert_eq!(h["status"], json!("invalid"));
        assert_eq!(h["invalid"], json!(e));
        assert_eq!(t(&h), format!("Bet field: 42.8% NOCK, 57.2% WETH; {e}, so no heavy-side rule applies."));
        assert!(h["crossing"].is_null());
    }
}

#[test]
fn test_unset_is_no_rule_and_the_quiet_line_says_so() {
    let (pc, pe) = row("2026-12-05T11:52:39.408510Z");
    let h = bet_field_block(&live_card(), Some(ETH_LIVE), &operator_bets(), Ok((&pc, pe)));
    assert_eq!(h["status"], json!("no_setting"));
    assert_eq!(t(&h), "Bet field: 42.8% NOCK, 57.2% WETH; no heavy-side levels are configured (operator_profile.nock_bets.heavy_side_levels_pct).");
    assert!(h["crossing"].is_null() && h["levels_pct"].is_null());
    let e = bet_field_event(&json!({ "heavy_side": h })).unwrap();
    assert_eq!((e["tier"].clone(), e["id"].clone(), e["push"].clone()), (json!("quiet"), json!("bet_field:split"), Value::Null));
}

// ------------------------------------------------------------------
// The measurement, at field level
// ------------------------------------------------------------------

#[test]
fn test_the_live_field_is_the_sum_of_the_bets_legs() {
    let h = live_after_last_row(&OPERATOR_LEVELS);
    assert_eq!(
        (h["nock_usd"].clone(), h["weth_usd"].clone(), h["total_usd"].clone(), h["nock_pct"].clone(), h["weth_pct"].clone()),
        (json!("68.83"), json!("91.85"), json!("160.68"), json!("42.8"), json!("57.2"))
    );
    assert_eq!((h["bets_counted"].clone(), h["bets_left_out"].clone(), h["block"].clone()), (json!(4), json!(0), json!(66916618)));
    // The previous row is 2.12.0: its legs come from its own pool price and ETH/USD.
    assert_eq!(h["previous"], json!({ "status": "known", "reason": null, "nock_pct": "44.8", "weth_pct": "55.2", "block": 66405877 }));
    assert!(h["field_only_note"].as_str().unwrap().contains("always 100% one side"));
}

#[test]
fn test_a_bet_whose_legs_are_unknown_is_left_out_and_counted() {
    // The same real recording, with bet #6556250 read in another pool: the worker does not
    // price it at the bet pool, and that other pool was not read (no pool_mechanics row),
    // so its legs are null (tests_bets proves that).
    let rec = live_bets();
    let mut data = live_data();
    data.derived_metrics.global_status.eth_price_usd = Some(rec["eth_price_usd"].as_str().unwrap().to_string());
    data.positions = serde_json::from_value(rec["positions"].clone()).unwrap();
    data.positions[1].pool_id = "0x0000000000000000000000000000000000000001".to_string();
    let pool = live_bets_pool(&rec);
    let det = BetDetection { status: "ok".to_string(), block: Some(pool.block), pool: Some(pool), staked: Some(vec![]), ..Default::default() };
    let c = card(&data, &profile_with(Some(operator_bets())), &det);
    assert!(c["bets"][1]["nock_usd"].is_null());
    let h = bet_field_block(&c, Some(ETH_LIVE), &levels(&OPERATOR_LEVELS), Err("there is no previous snapshot to compare with"));
    assert_eq!((h["bets_counted"].clone(), h["bets_left_out"].clone()), (json!(3), json!(1)));
    assert_eq!(h["left_out"], json!(["aerodrome-cl:base:6556250"]));
    // $39.11 NOCK against $39.12 + $40.98 WETH.
    assert_eq!((h["nock_usd"].clone(), h["weth_usd"].clone(), h["nock_pct"].clone(), h["weth_pct"].clone()), (json!("39.11"), json!("80.10"), json!("32.8"), json!("67.2")));
    assert_eq!(
        t(&h),
        "Bet field: 32.8% NOCK, 67.2% WETH; next levels 70% WETH (up) and 65% WETH (down); no crossing is measured this cycle: there is no previous snapshot to compare with. 1 bet left out (#6556250): its NOCK and WETH were not valued at its own pool's price this cycle."
    );
}

#[test]
fn test_no_per_bet_rule_an_out_of_range_bet_alone_never_fires() {
    // On 2026-11-29 05:56 the field was one bet, #5477100, out of range and 100% NOCK by
    // construction; from that row to itself nothing crosses, whatever the levels.
    let (c, e) = row("2026-11-29T05:56:20.227594Z");
    let h = bet_field_block(&c, e, &levels(&OPERATOR_LEVELS), Ok((&c, e)));
    assert_eq!(h["status"], json!("in_band"));
    assert_eq!(t(&h), "Bet field: 100.0% NOCK, 0.0% WETH; past every level; the next is 80% NOCK (down).");
    assert_eq!(h["bets_counted"], json!(1));
    // The live field holds #6565296, out of range and 100% NOCK, and #6543553 and #6727969,
    // 100% WETH: the rule reads the field's sums, 42.8% NOCK, and names no bet by itself.
    let live = live_after_last_row(&OPERATOR_LEVELS);
    assert_eq!(live["nock_pct"], json!("42.8"));
    assert!(live["heavy_bets"].as_array().unwrap().is_empty());
}

// ------------------------------------------------------------------
// Tidal crossings
// ------------------------------------------------------------------

#[test]
fn test_inside_a_band_there_is_no_event_only_the_quiet_line() {
    // 2026-12-05 11:52 (55.2% WETH) to the live snapshot (57.2% WETH): no level of the
    // operator's is between them.
    let h = live_after_last_row(&OPERATOR_LEVELS);
    assert_eq!(h["status"], json!("in_band"));
    assert!(h["crossing"].is_null());
    assert_eq!(t(&h), "Bet field: 42.8% NOCK, 57.2% WETH; next levels 60% WETH (up) and 60% NOCK (the other side).");
    let e = bet_field_event(&json!({ "heavy_side": h })).unwrap();
    assert_eq!((e["tier"].clone(), e["push"].clone()), (json!("quiet"), Value::Null));
    // Two levels on the heavier side: up and down.
    let (pc, pe) = row("2026-12-04T20:59:21.025027Z");
    let h = bet_field_block(&pc, pe, &levels(&OPERATOR_LEVELS), Ok((&pc, pe)));
    assert_eq!(t(&h), "Bet field: 69.9% NOCK, 30.1% WETH; next levels 70% NOCK (up) and 65% NOCK (down).");
}

#[test]
fn test_a_rise_past_one_level_on_the_live_data() {
    // A level fitted between the two real shares, 55.2% and 57.2% WETH.
    let h = live_after_last_row(&[56.0]);
    assert_eq!(h["status"], json!("crossed"));
    let c = &h["crossing"];
    assert_eq!((c["side"].clone(), c["level_pct"].clone(), c["direction"].clone(), c["count"].clone()), (json!("WETH"), json!("56"), json!("rose"), json!(1)));
    assert_eq!(c["push"], json!("Bet field rose past 56% WETH: now 57.2% WETH ($91.85 WETH, $68.83 NOCK) at block 66916618; it was 55.2% at block 66405877."));
    assert_eq!(
        t(&h),
        "Bet field rose past 56% WETH: now 57.2% WETH ($91.85 WETH, $68.83 NOCK) at block 66916618; it was 55.2% at block 66405877. Bets holding WETH: #6543553 $39.12 WETH of $39.12; #6556250 $11.75 WETH of $41.47; #6727969 $40.98 WETH of $40.98."
    );
    assert_eq!(h["heavy_bets"].as_array().unwrap().len(), 3);
    assert_eq!(h["heavy_bets"][1], json!({ "position_id": "aerodrome-cl:base:6556250", "nft_id": "6556250", "status": "in_range", "side_usd": "11.75", "nock_usd": "29.72", "weth_usd": "11.75", "total_usd": "41.47" }));
}

#[test]
fn test_exactly_at_a_level_is_past_it() {
    // The stated share is the one compared: 57.2% WETH is past 57.2, not past 57.3.
    assert_eq!(live_after_last_row(&[57.2])["crossing"]["level_pct"], json!("57.2"));
    assert_eq!(live_after_last_row(&[57.3])["status"], json!("in_band"));
    // And falling to exactly a level is not falling below it: 55.2% WETH stays past 55.2.
    let (pc, pe) = row("2026-12-05T05:59:21.642416Z"); // 70.2% WETH
    let (nc, ne) = row("2026-12-05T11:52:39.408510Z"); // 55.2% WETH
    assert_eq!(bet_field_block(&nc, ne, &levels(&[55.2]), Ok((&pc, pe)))["status"], json!("in_band"));
    assert_eq!(bet_field_block(&nc, ne, &levels(&[55.3]), Ok((&pc, pe)))["crossing"]["direction"], json!("fell"));
}

#[test]
fn test_a_fall_back_below_a_level() {
    // 2026-12-04 19:09 (100.0% NOCK) to 20:59 (69.9% NOCK), one fitted level.
    let h = between("2026-12-04T19:09:20.636680Z", "2026-12-04T20:59:21.025027Z", &[75.0]);
    assert_eq!(h["crossing"]["push"], json!("Bet field fell back below 75% NOCK: now 69.9% NOCK ($27.46 NOCK, $11.80 WETH) at block 66137888; it was 100.0% at block 66104889."));
    assert_eq!(h["crossing"]["direction"], json!("fell"));
}

#[test]
fn test_several_levels_in_one_cycle_are_one_event_naming_the_level_now_passed_and_the_count() {
    // Rising: 2026-12-02 (40.1% NOCK) to 2026-12-03 (66.6% NOCK) passes 60% and 65% NOCK.
    let h = between("2026-12-02T11:56:22.062661Z", "2026-12-03T11:59:21.490624Z", &OPERATOR_LEVELS);
    assert_eq!(
        h["crossing"]["push"],
        json!("Bet field rose past 65% NOCK: now 66.6% NOCK ($118.79 NOCK, $59.50 WETH) at block 65543889; it was 40.1% at block 65110994. 2 levels crossed: 60% and 65% NOCK.")
    );
    // Falling: 2026-12-04 19:09 (100.0% NOCK) to 20:59 (69.9% NOCK) falls below 80, 75 and 70.
    // A fall names the lowest level crossed, the one the share now sits under.
    let h = between("2026-12-04T19:09:20.636680Z", "2026-12-04T20:59:21.025027Z", &OPERATOR_LEVELS);
    assert_eq!(
        h["crossing"]["push"],
        json!("Bet field fell back below 70% NOCK: now 69.9% NOCK ($27.46 NOCK, $11.80 WETH) at block 66137888; it was 100.0% at block 66104889. 3 levels crossed: 80%, 75% and 70% NOCK.")
    );
    assert_eq!(h["crossing"]["count"], json!(3));
    assert_eq!(h["crossing"]["level_pct"], json!("70"));
    // A swing from one side to the other: 2026-11-29 11:56 (75.8% NOCK) to 2026-11-30 (61.8% WETH).
    let h = between("2026-11-29T11:56:20.612055Z", "2026-11-30T11:56:22.144355Z", &OPERATOR_LEVELS);
    assert_eq!(
        h["crossing"]["push"],
        json!("Bet field fell back below 60% NOCK: now 38.2% NOCK ($40.76 NOCK, $65.89 WETH) at block 64246994; it was 75.8% at block 63814994. 5 levels crossed: 75%, 70%, 65% and 60% NOCK (fell) and 60% WETH (rose).")
    );
    // One event for the cycle, whatever the count.
    let mut data = live_data();
    data.derived_metrics.bet_suggestion = Some(json!({ "heavy_side": h }));
    let events: Vec<Value> = crate::events::events_block(&data, None, false, Utc::now()).as_array().unwrap().iter().filter(|e| e["kind"] == json!("bet_field")).cloned().collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["id"], json!("bet_field:fell:NOCK:60"));
    assert_eq!(events[0]["what_changed"], json!("The bet field's NOCK share fell back below 60% since the previous snapshot."));
}

#[test]
fn test_a_fall_names_the_lowest_level_crossed_and_a_rise_the_highest() {
    // The real shares of the tests above, through the operator's levels.
    let lv = |c: Option<&crate::bet_field::LevelCrossing>| c.map(|c| (c.side, c.level, c.rose));
    // 100.0% to 69.9% NOCK: below 80, 75 and 70; the share now sits under 70.
    assert_eq!(lv(named_crossing(&crossings((100.0, 0.0), (69.9, 30.1), &OPERATOR_LEVELS))), Some(("NOCK", 70.0, false)));
    // 40.1% to 66.6% NOCK: past 60 and 65; a rise still names the highest.
    assert_eq!(lv(named_crossing(&crossings((40.1, 59.9), (66.6, 33.4), &OPERATOR_LEVELS))), Some(("NOCK", 65.0, true)));
    // 75.8% NOCK to 61.8% WETH: NOCK falls below 75 down to 60, WETH rises past 60. The
    // highest level crossed is a NOCK fall, so the NOCK side's lowest is named.
    assert_eq!(lv(named_crossing(&crossings((75.8, 24.2), (38.2, 61.8), &OPERATOR_LEVELS))), Some(("NOCK", 60.0, false)));
    // One level: the same either way.
    assert_eq!(lv(named_crossing(&crossings((100.0, 0.0), (69.9, 30.1), &[75.0]))), Some(("NOCK", 75.0, false)));
    assert_eq!(named_crossing(&crossings((42.8, 57.2), (42.8, 57.2), &OPERATOR_LEVELS)), None);
}

#[test]
fn test_an_unknown_previous_share_states_why_and_fires_nothing() {
    // 2026-12-04 11:59 counted no bets; 17:59 counted one, 52.8% NOCK.
    let h = between("2026-12-04T11:59:19.838495Z", "2026-12-04T17:59:20.918873Z", &OPERATOR_LEVELS);
    assert_eq!(h["status"], json!("previous_unknown"));
    assert!(h["crossing"].is_null());
    assert_eq!(t(&h), "Bet field: 52.8% NOCK, 47.2% WETH; next levels 60% NOCK (up) and 60% WETH (the other side); no crossing is measured this cycle: the previous snapshot counted no bets.");
    assert_eq!(h["previous"]["reason"], json!("the previous snapshot counted no bets"));
    // The first cycle, and a previous snapshot with no bet card.
    let mut data = live_data();
    data.derived_metrics.bet_suggestion = Some(live_card());
    data.derived_metrics.global_status.eth_price_usd = Some("1455.68".to_string());
    let profile = profile_with(Some(levels(&OPERATOR_LEVELS)));
    attach_bet_field(&mut data, &profile, None);
    let h = data.derived_metrics.bet_suggestion.as_ref().unwrap()["heavy_side"].clone();
    assert!(t(&h).ends_with("no crossing is measured this cycle: there is no previous snapshot to compare with."), "{}", t(&h));
    let prev = live_data();
    assert!(prev.derived_metrics.bet_suggestion.is_none());
    attach_bet_field(&mut data, &profile, Some(&prev));
    assert_eq!(data.derived_metrics.bet_suggestion.as_ref().unwrap()["heavy_side"]["previous"]["reason"], json!("the previous snapshot has no bet card"));
    assert_eq!(bet_field_push(&data), None);
    // A previous row whose bets were not valued (no pool price in that row).
    let (mut pc, pe) = row("2026-12-03T11:59:21.490624Z");
    pc["pool"] = Value::Null;
    let (nc, ne) = row("2026-12-04T17:59:20.918873Z");
    let h = bet_field_block(&nc, ne, &levels(&OPERATOR_LEVELS), Ok((&pc, pe)));
    assert_eq!(h["previous"]["reason"], json!("the previous snapshot's bets were not valued at its bet pool's price"));
}

/// Two cycles through the events, as ingest.rs runs them: the first measures the crossing
/// against the previous snapshot and pushes it; the next is measured against the first, so the
/// same field pushes nothing and the event is gone.
#[test]
fn test_a_crossing_is_pushed_once_and_shown_for_one_cycle() {
    let profile = profile_with(Some(levels(&OPERATOR_LEVELS)));
    let snap = |at: &str| {
        let (c, e) = row(at);
        let mut env = crate::tests_ladder_suggest::live();
        env.data.derived_metrics.bet_suggestion = Some(c);
        env.data.derived_metrics.global_status.eth_price_usd = e.map(|v| v.to_string());
        env
    };
    let now = Utc::now();
    let prev = snap("2026-12-02T11:56:22.062661Z");
    let mut first = snap("2026-12-03T11:59:21.490624Z");
    attach_maintenance_and_events(&mut first.data, &profile, Some(&prev), 3600, now);
    let push = bet_field_push(&first.data).expect("the crossing is pushed by the cycle that measures it");
    assert!(push.starts_with("Bet field rose past 65% NOCK: now 66.6% NOCK"));
    let top: Vec<&Value> = first.data.derived_metrics.events.as_ref().unwrap().as_array().unwrap().iter().filter(|e| e["kind"] == json!("bet_field")).collect();
    assert_eq!(top.len(), 1);
    assert_eq!((top[0]["tier"].clone(), top[0]["push"].clone()), (json!("top"), json!(push)));
    assert_eq!(top[0]["links"], json!([{ "label": "Bet field", "url": "#bet-field" }]));
    assert_eq!((top[0]["card"].clone(), top[0]["would_sign"].clone()), (json!("bet_field"), Value::Null));
    // The push is a fact of its own beside an unchanged directive, as a closed position is.
    let action = first.data.derived_metrics.global_status.shot_advice_action.clone();
    let text = cycle_notification_with_closed(Some(&action), &action, "details", None, None, None, &[push.clone()], None).unwrap();
    assert_eq!(text, format!("🛡️ NockNock: {push}\nDirective unchanged: {action}"));
    // The next cycle, the same field: measured against the first, it crosses nothing.
    let mut second = snap("2026-12-03T11:59:21.490624Z");
    attach_maintenance_and_events(&mut second.data, &profile, Some(&first), 3600, now + chrono::Duration::minutes(5));
    assert_eq!(bet_field_push(&second.data), None);
    let quiet: Vec<&Value> = second.data.derived_metrics.events.as_ref().unwrap().as_array().unwrap().iter().filter(|e| e["kind"] == json!("bet_field")).collect();
    assert_eq!((quiet.len(), quiet[0]["tier"].clone(), quiet[0]["id"].clone()), (1, json!("quiet"), json!("bet_field:split")));
    assert_eq!(cycle_notification_with_closed(Some(&action), &action, "details", None, None, None, &[], None), None);
}

#[test]
fn test_ingest_pushes_the_crossing_after_the_events_are_attached() {
    let ingest = include_str!("ingest.rs");
    let events = ingest.find("attach_maintenance_and_events(&mut snapshot_data").unwrap();
    let push = ingest.find("closed_notes.extend(bet_field_push(&snapshot_data));").expect("the crossing joins the cycle's pushed facts");
    let decided = ingest.find("let notification = cycle_notification_with_closed(").unwrap();
    let stored = ingest.find("store_snapshot(&state.db, &envelope).await?;").unwrap();
    let sent = ingest.find("dispatch_notifications(state, &text).await;").unwrap();
    assert!(events < push && push < decided && decided < stored && stored < sent);
    // No new chain read: the module reads only the snapshot.
    let module = include_str!("bet_field.rs");
    for w in ["reqwest", "rpc", "eth_call", "sqlx", "async fn"] {
        assert!(!module.contains(w), "bet_field.rs mentions {w}");
    }
}

#[test]
fn test_no_state_says_what_to_do() {
    let (pc, pe) = row("2026-12-05T11:52:39.408510Z");
    let mut texts: Vec<String> = Vec::new();
    for l in [&OPERATOR_LEVELS[..], &[56.0][..], &[50.0][..], &[][..]] {
        texts.push(t(&live_after_last_row(l)).to_string());
    }
    texts.push(t(&bet_field_block(&live_card(), Some(ETH_LIVE), &operator_bets(), Ok((&pc, pe)))).to_string());
    for (a, b) in [
        ("2026-12-02T11:56:22.062661Z", "2026-12-03T11:59:21.490624Z"),
        ("2026-12-04T19:09:20.636680Z", "2026-12-04T20:59:21.025027Z"),
        ("2026-11-29T11:56:20.612055Z", "2026-11-30T11:56:22.144355Z"),
        ("2026-12-04T11:59:19.838495Z", "2026-12-04T17:59:20.918873Z"),
    ] {
        let h = between(a, b, &OPERATOR_LEVELS);
        texts.push(t(&h).to_string());
        let e = bet_field_event(&json!({ "heavy_side": h })).unwrap();
        texts.push(e["what_changed"].as_str().unwrap().to_string());
    }
    let (nc, ne) = row("2026-11-29T02:56:19.952808Z");
    texts.push(t(&bet_field_block(&nc, ne, &levels(&OPERATOR_LEVELS), Ok((&pc, pe)))).to_string());
    texts.push(HEAVY_STATEMENT.to_string());
    texts.push(HEAVY_FIELD_ONLY_NOTE.to_string());
    for x in &texts {
        assert_no_advice(x);
    }
}

#[test]
fn test_with_no_bets_there_is_no_event_unless_the_setting_is_invalid() {
    let (nc, ne) = row("2026-11-29T02:56:19.952808Z");
    let h = bet_field_block(&nc, ne, &levels(&OPERATOR_LEVELS), Err("there is no previous snapshot to compare with"));
    assert_eq!((h["status"].clone(), t(&h)), (json!("no_bets"), "Bet field: no bets counted this cycle."));
    assert!(bet_field_event(&json!({ "heavy_side": h })).is_none());
    let h = bet_field_block(&nc, ne, &levels(&[50.0]), Err("there is no previous snapshot to compare with"));
    assert_eq!(h["status"], json!("invalid"));
    assert_eq!(bet_field_event(&json!({ "heavy_side": h })).unwrap()["tier"], json!("quiet"));
}

#[test]
fn test_the_mcp_text_carries_the_line_and_no_anchor_link() {
    let h = live_after_last_row(&[56.0]);
    let mut c = live_card();
    c["heavy_side"] = h.clone();
    let data = json!({ "derived_metrics": { "bet_suggestion": c, "events": [bet_field_event(&c).unwrap()] } });
    let bet = crate::bet_suggest_text::bet_suggestion_lines(&data, Some("ok"));
    assert!(bet.contains(&format!("  {}\n", t(&h))), "{bet}");
    let ev = crate::events_text::events_lines(&data, Some("ok"));
    assert!(ev.contains("  – BET FIELD: Bet field rose past 56% WETH"), "{ev}");
    assert!(!ev.contains("#bet-field"), "{ev}");
}

#[test]
fn test_the_docs_state_the_setting() {
    let spec = include_str!("../../specs/core/snapshot.yaml");
    for f in ["heavy_side_levels_pct", "heavy_side", "previous_unknown", "never per bet"] {
        assert!(spec.contains(f), "snapshot.yaml does not mention {f}");
    }
    let example = include_str!("../config.yaml.example");
    assert!(example.contains("#   heavy_side_levels_pct: [60, 65, 70, 75, 80]"));
    let guidance = include_str!("../../OPERATOR_GUIDANCE.md");
    assert!(guidance.contains("Amendment for the bet field's heavy side only (#196)"));
    assert!(guidance.contains("crosses one of a list of operator-set levels, up or down"));
}

/// Every state on the real data, as the dashboard's fixture copies it
/// (frontend/src/betFieldHeavy.fixture.ts, checked against this file by its test).
/// Regenerate only for an intended change:
///   NOCKNOCK_BLESS_GOLDEN=1 cargo test test_golden_bet_field_heavy_side
#[test]
fn test_golden_bet_field_heavy_side() {
    let (pc, pe) = row("2026-12-05T11:52:39.408510Z");
    let state = |name: &str, h: Value| {
        let e = bet_field_event(&json!({ "heavy_side": h.clone() }));
        json!({ "name": name, "heavy_side": h, "event": e })
    };
    let states = vec![
        state("live, no levels set", bet_field_block(&live_card(), Some(ETH_LIVE), &operator_bets(), Ok((&pc, pe)))),
        state("live after 2026-12-05 11:52, the operator's levels: in a band", live_after_last_row(&OPERATOR_LEVELS)),
        state("live after 2026-12-05 11:52, a level at 56: a rise", live_after_last_row(&[56.0])),
        state("2026-12-02 to 2026-12-03, the operator's levels: two levels risen past", between("2026-12-02T11:56:22.062661Z", "2026-12-03T11:59:21.490624Z", &OPERATOR_LEVELS)),
        state("2026-12-04 19:09 to 20:59, the operator's levels: three levels fallen below", between("2026-12-04T19:09:20.636680Z", "2026-12-04T20:59:21.025027Z", &OPERATOR_LEVELS)),
        state("2026-12-04 11:59 to 17:59: the previous share unknown", between("2026-12-04T11:59:19.838495Z", "2026-12-04T17:59:20.918873Z", &OPERATOR_LEVELS)),
        state("live, levels [50]: invalid", live_after_last_row(&[50.0])),
    ];
    let doc = json!({ "from": "tests_bet_field.rs on testdata/bets/live_bets_2026-12-06.json and testdata/bets/history_bet_field.json", "states": states });
    let actual = serde_json::to_string_pretty(&doc).unwrap() + "\n";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/bets/golden_bet_field_heavy_side.json");
    if std::env::var("NOCKNOCK_BLESS_GOLDEN").is_ok() {
        std::fs::write(path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(path).expect("testdata/bets/golden_bet_field_heavy_side.json is checked in");
    assert!(actual == expected, "heavy-side bytes changed; compare {path} with a fresh NOCKNOCK_BLESS_GOLDEN=1 run and `git diff` it");
}
