//! The note beside the reserve event (#204), on the operator's second bottle as chudmax
//! read it on 2026-12-15T04:09Z (testdata/reserve_path/live_2026-12-15.json): wallet USDC
//! $671.42 under the $950.00 reserve after depositing cap #3356084, near #3356093 and deep
//! #3356096; the v4 range #3163450 and the Aero full range hold the rest.
//!
//! The stable balances are checked against the ladder simulator's grid, read independently
//! from the same stored snapshot (simulate_ladder, a $0.01 rung at $0.0030..$0.0031, grid
//! step 5%): $939.32 at $0.00964570, $920.65 at $0.00904284, $816.16 at $0.00602856.
use super::*;
use crate::reserve_path::{reserve_path, stable_at_price, usdc_out_ratio, RESERVE_PATH_STEPS};
use serde_json::Value;

fn live() -> SnapshotEnvelope {
    serde_json::from_str(include_str!("../testdata/reserve_path/live_2026-12-15.json")).expect("the live snapshot parses")
}

fn reserve_ev(env: &SnapshotEnvelope) -> Value {
    reserve_event(&env.data).expect("wallet USDC is under the reserve")
}

fn num(v: &Value) -> f64 {
    v.as_str().unwrap().parse().unwrap()
}

/// The stable balance at `price`, as the path states it.
fn stable_at(path: &[Value], price: f64) -> Option<f64> {
    path.iter().find(|p| (num(&p["price_usd"]) / price - 1.0).abs() < 1e-6).map(|p| num(&p["stable_usdc"]))
}

#[test]
fn the_note_says_the_reserve_holds_at_the_bottom_and_the_shortfall_below_it() {
    let e = reserve_ev(&live());
    // The event itself is unchanged: top, its title and its text.
    assert_eq!(e["tier"], "top");
    assert_eq!(e["title"], "WALLET USDC BELOW THE STANDING RESERVE");
    assert!(e["text"].as_str().unwrap().starts_with("Wallet USDC $671.42 is $278.58 below your $950.00 reserve."));
    let n = &e["numbers"];
    assert_eq!(n["ladder_bottom_usd"], "0.01000000");
    assert_eq!(n["max_shortfall_usdc"], "278.58");
    // At the bottom the reserve holds: the ladder was sized to it (the gate's $950.01).
    let at_bottom = num(&n["stable_at_bottom_usdc"]);
    assert!((at_bottom - 950.01).abs() <= 0.02, "{at_bottom}");
    let path = e["below_bottom_path"].as_array().unwrap();
    assert_eq!(path[0]["mark"], "ladder_bottom");
    // The simulator's grid on the same snapshot, at its own prices (the grid moves the
    // pool of #3163450 by a percentage; every pool moves by the same ratio).
    let env = live();
    let book = ladder::stored_book(&env.data);
    let spot = book.raw.spot_price_nock_usd;
    for (price, sim) in [(0.00964570, 939.32), (0.00904284, 920.65), (0.00602856, 816.16), (0.00542571, 794.51), (0.00301937, 763.24)] {
        let st = stable_at_price(&book.raw.positions, spot, 671.4169, price);
        assert!((st - sim).abs() <= 0.05, "at {price}: {st} vs the simulator's {sim}");
    }
    // The steps under the bottom fall as the price does.
    let p90 = stable_at(path, 0.009).unwrap();
    let p75 = stable_at(path, 0.0075).unwrap();
    let p50 = stable_at(path, 0.005).unwrap();
    assert!(p90 < at_bottom && p75 < p90 && p50 < p75, "{p90} {p75} {p50}");
    // Never below wallet USDC: no range spends it.
    assert!(path.iter().all(|p| num(&p["stable_usdc"]) >= 671.42 - 0.005));
    let note = e["note"].as_str().unwrap();
    assert!(note.starts_with("At your $0.01000 ladder bottom the reserve holds: wallet USDC $671.42 + $"), "{note}");
    assert!(note.contains("Below it those ranges keep buying NOCK with that USDC: $"), "{note}");
    assert!(note.contains("the most it can be short is $278.58."), "{note}");
    // Descriptive: no advice words.
    let low = note.to_lowercase();
    for w in ["should", "pull now", "sell now", "buy now", "recommend"] {
        assert!(!low.contains(w), "{w} in {note}");
    }
}

#[test]
fn the_v4_ranges_bottom_is_a_point_where_it_runs_out_of_usdc() {
    let env = live();
    let book = ladder::stored_book(&env.data);
    let spot = book.raw.spot_price_nock_usd;
    let v4 = book.raw.positions.iter().find(|p| p.position_id == "uniswap-v4:base:3163450").expect("the v4 range");
    let r = usdc_out_ratio(v4).expect("a concentrated range holding USDC");
    // The dashboard draws this range from $0.005501; every pool moves by the same ratio.
    let price = spot * r;
    assert!((price - 0.005501).abs() < 0.00002, "{price}");
    // It holds no USDC there, and a hair above it still does.
    assert!(ladder::existing_at_ratio(v4, r * 0.9999).0 < 1e-6);
    assert!(ladder::existing_at_ratio(v4, r * 1.01).0 > 0.0);
    let e = reserve_ev(&env);
    let path = e["below_bottom_path"].as_array().unwrap();
    let edge = path.iter().find(|p| p["mark"] == "range_bottom" && p["position_id"] == "uniswap-v4:base:3163450").expect("the v4 edge");
    assert!((num(&edge["price_usd"]) - price).abs() < 1e-8);
    assert!(e["note"].as_str().unwrap().contains("(the bottom of #3163450: all NOCK under it)"), "{}", e["note"]);
    // A full range has no such price; the ladder rungs' bottoms are above the ladder bottom.
    let aero = book.raw.positions.iter().find(|p| is_full_range(p.tick_lower, p.tick_upper)).expect("the Aero full range");
    assert!(usdc_out_ratio(aero).is_none());
    // Points run downward, and every step is listed.
    let prices: Vec<f64> = path.iter().map(|p| num(&p["price_usd"])).collect();
    assert!(prices.windows(2).all(|w| w[0] > w[1]), "{prices:?}");
    for s in RESERVE_PATH_STEPS {
        assert!(stable_at(path, 0.01 * s).is_some(), "step {s}");
    }
}

#[test]
fn the_cap_is_all_usdc_above_its_top_and_the_note_says_what_it_would_leave() {
    let e = reserve_ev(&live());
    let n = &e["numbers"];
    assert_eq!(n["cap_top_usd"], "0.01236633");
    assert_eq!(n["cap_usdc_at_top"], "234.51");
    // 671.42 + 234.51.
    assert_eq!(n["wallet_usdc_if_cap_withdrawn_at_top"], "905.93");
    let note = e["note"].as_str().unwrap();
    assert!(note.ends_with("Above $0.01237, cap #3356084 is all USDC, $234.51; withdrawn there, wallet USDC would be $905.93, $44.07 short of $950.00."), "{note}");
    // When the cap's USDC covers the shortfall, the line says so.
    let mut env = live();
    env.data.derived_metrics.global_status.cash_reserve_usdc = Some("900.00".to_string());
    let note = reserve_ev(&env)["note"].as_str().unwrap().to_string();
    assert!(note.ends_with("withdrawn there, wallet USDC would be $905.93, which covers the $228.58 shortfall."), "{note}");
    // A cap that holds no NOCK has nothing to hand back on a rise: no cap line.
    let mut env = live();
    for l in env.data.ladders.iter_mut().filter(|l| l.rung.as_deref() == Some("cap")) {
        l.nock_now = "0.0000".to_string();
    }
    let e = reserve_ev(&env);
    assert!(!e["note"].as_str().unwrap().contains("cap #"), "{}", e["note"]);
    assert!(e["numbers"].get("cap_usdc_at_top").is_none());
}

#[test]
fn no_note_without_a_bottom_or_at_or_under_it_and_the_reserve_rule_is_unchanged() {
    // No ladder bottom set: no note, and the event is as before.
    let mut env = live();
    env.data.derived_metrics.global_status.ladder_bottom_usd = None;
    let e = reserve_ev(&env);
    assert!(e["note"].is_null());
    assert!(e["below_bottom_path"].is_null());
    assert!(e["numbers"].get("max_shortfall_usdc").is_none());
    assert_eq!(e["tier"], "top");
    // NOCK at or under the bottom: the below-bottom block speaks, not this note.
    let env = live();
    let spot = ladder::stored_book(&env.data).raw.spot_price_nock_usd;
    let mut env2 = live();
    env2.data.derived_metrics.global_status.ladder_bottom_usd = Some(format!("{:.8}", spot * 1.01));
    assert!(reserve_ev(&env2)["note"].is_null());
    // Called directly with wallet USDC at the reserve: nothing to explain.
    assert!(reserve_path(&env.data, 950.0, 950.0).is_none());
    // A bottom under which the stable balance is already short says so.
    let mut env3 = live();
    env3.data.derived_metrics.global_status.ladder_bottom_usd = Some("0.0090".to_string());
    let note = reserve_ev(&env3)["note"].as_str().unwrap().to_string();
    assert!(note.contains("short of the reserve there already"), "{note}");
}

