//! A Uniswap v3 WETH/NOCK range as a bet (#211; operator, 2026-12-19), on real data only:
//! `testdata/bets/live_v3_bet_2026-12-19.json` is the deployed worker's snapshot of
//! 2026-12-19 19:04 UTC, cut to what the bet field reads: the operator's v3 bet #6991992
//! (ticks 70400..74200, the 1% pool) beside two Aero CL bets, the two pools' rows and the
//! cycle's ETH/USD.
//!
//! The data is never altered, except where a test removes the v3 pool's row to show what
//! is said when that pool was not read.
use super::*;
use crate::tests_bets::{card, live_bets_pool, live_data, operator_bets, profile_with};
use serde_json::{json, Value};

const LIVE_V3: &str = include_str!("../testdata/bets/live_v3_bet_2026-12-19.json");
const V3_BET: &str = "uniswap-v3:base:6991992";
const V3_POOL: &str = "0x71a4a6f6ea5c26ce486b7ed0d8723a897ef5ad9a";
/// Words NockNock's own text never uses about a bet ("swap fees" names what it earns).
const ADVICE: [&str; 8] = ["should", "recommend", "best", "liquidate", "sell", "consider", "you must", "!"];

fn rec() -> Value {
    serde_json::from_str(LIVE_V3).expect("testdata/bets/live_v3_bet_2026-12-19.json parses")
}

/// The card rebuilt from the recording; `with_v3_pool` keeps or drops the v3 pool's row.
fn rebuilt(with_v3_pool: bool) -> (Value, Value) {
    let rec = rec();
    let mut data = live_data();
    data.derived_metrics.global_status.eth_price_usd = Some(rec["eth_price_usd"].as_str().unwrap().to_string());
    data.positions = serde_json::from_value(rec["positions"].clone()).expect("the recorded bets are positions");
    data.pool_mechanics = serde_json::from_value(rec["pool_mechanics"].clone()).expect("the recorded pool rows");
    if !with_v3_pool {
        data.pool_mechanics.retain(|m| m.pool_id != V3_POOL);
    }
    let pool = live_bets_pool(&rec);
    let det = BetDetection { status: "ok".to_string(), block: Some(pool.block), pool: Some(pool), staked: Some(vec![]), ..Default::default() };
    (card(&data, &profile_with(Some(operator_bets())), &det), rec)
}

fn eth(rec: &Value) -> f64 {
    rec["eth_price_usd"].as_str().unwrap().parse().unwrap()
}

fn v3_line(c: &Value) -> &Value {
    c["bets"].as_array().unwrap().iter().find(|b| b["position_id"] == json!(V3_BET)).expect("the v3 bet is on the card")
}

#[test]
fn test_role_bet_is_accepted_on_uniswap_v3_and_still_refused_elsewhere() {
    let yaml = format!("id: v3-bet\nprotocol: uniswap-v3\nnft_id: 6991992\nnpm_address: \"0x03a520b32C04BF3bEEf7BEb72E919cf822Ed34f1\"\npool_address: \"{V3_POOL}\"\nrole: bet\n");
    let parse = |extra: &str| -> PositionConfig { serde_yaml::from_str(&format!("{yaml}{extra}")).unwrap() };
    assert!(validate_positions_config(&[parse("")]).is_ok());
    let refused = |c: PositionConfig| validate_positions_config(&[c]).unwrap_err().to_string();
    for other in ["uniswap-v4", "aerodrome"] {
        let mut c = parse("");
        c.protocol = other.to_string();
        let e = refused(c);
        assert!(e.contains("a bet is an Aero CL position (aerodrome-cl) or a Uniswap v3 position (uniswap-v3)"), "{other}: {e}");
    }
    // The rest of a bet's rules are the same on v3.
    assert!(refused(parse("rebuild_weight_bps: 100\n")).contains("never a rebuild template"));
    assert!(refused(parse("is_price_source: true\n")).contains("is_price_source"));
    assert!(refused(parse("rung: near\n")).contains("rung"));
}

#[test]
fn test_the_live_bets_rebuild_from_the_recording_byte_for_byte() {
    let (c, rec) = rebuilt(true);
    assert_eq!(c["pool"], rec["bet_suggestion"]["pool"]);
    assert_eq!(c["bets"], rec["bet_suggestion"]["bets"]);
    assert_eq!(c["bets"].as_array().unwrap().len(), 3);
}

#[test]
fn test_the_v3_bet_is_valued_at_its_own_pools_price_and_says_what_it_earns() {
    let (c, rec) = rebuilt(true);
    let b = v3_line(&c);
    assert_eq!(
        (b["in_bet_pool"].clone(), b["price_from"].clone(), b["venue"].clone(), b["earns"].clone(), b["staked"].clone()),
        (json!(false), json!("own_pool"), json!("Uniswap v3 1.00%"), json!("swap_fees"), json!(false))
    );
    // Its legs are its recorded amounts at its own pool's tick (72167) and the cycle's
    // ETH/USD, never the bet pool's tick (72170).
    let p = rec["positions"].as_array().unwrap().iter().find(|p| p["position_id"] == json!(V3_BET)).unwrap();
    let (weth, nock): (f64, f64) = (p["amount0"].as_str().unwrap().parse().unwrap(), p["amount1"].as_str().unwrap().parse().unwrap());
    let own = rec["pool_mechanics"].as_array().unwrap().iter().find(|m| m["pool_id"] == json!(V3_POOL)).unwrap()["tick_current"].as_i64().unwrap();
    assert_eq!((own, rec["bet_suggestion"]["pool"]["tick"].as_i64().unwrap()), (72167, 72170));
    let e = eth(&rec);
    let u = usd_per_nock_at(own as f64, true, 18, 16, e);
    assert_eq!(b["nock_usd"], json!(format!("{:.2}", nock * u)));
    assert_eq!(b["weth_usd"], json!(format!("{:.2}", weth * e)));
    assert_eq!((b["nock_usd"].clone(), b["weth_usd"].clone(), b["fees_usd"].clone()), (json!("105.79"), json!("120.88"), json!("0.053316")));
    assert_eq!(
        b["line"],
        json!("Bet $0.009271–$0.01356 per NOCK on Uniswap v3 1.00%: in range; $226.38 now; $0.053316 of swap fees uncollected (WETH and NOCK, not AERO).")
    );
    // An Aero CL bet is unchanged: the bet pool's price, AERO, no swap fees of its own.
    let aero = &c["bets"][1];
    assert_eq!(
        (aero["in_bet_pool"].clone(), aero["price_from"].clone(), aero["venue"].clone(), aero["earns"].clone(), aero["fees_usd"].clone()),
        (json!(true), json!("bet_pool"), json!("Aero CL"), json!("aero"), Value::Null)
    );
    assert!(!aero["line"].as_str().unwrap().contains("Uniswap"));
}

#[test]
fn test_the_field_counts_the_v3_bet() {
    let (c, rec) = rebuilt(true);
    let h = bet_field_block(&c, Some(eth(&rec)), &operator_bets(), Err("there is no previous snapshot to compare with"));
    assert_eq!((h["bets_counted"].clone(), h["bets_left_out"].clone(), h["left_out"].clone()), (json!(3), json!(0), json!([])));
    // $105.79 + $42.25 + $9.39 NOCK against $120.88 + $0.00 + $34.31 WETH.
    assert_eq!(
        (h["nock_usd"].clone(), h["weth_usd"].clone(), h["total_usd"].clone(), h["nock_pct"].clone(), h["weth_pct"].clone()),
        (json!("157.43"), json!("155.19"), json!("312.62"), json!("50.4"), json!("49.6"))
    );
    // The same figures the deployed worker stated.
    let was = &rec["bet_suggestion"]["heavy_side"];
    for k in ["nock_usd", "weth_usd", "total_usd", "nock_pct", "weth_pct", "bets_counted", "statement", "text"] {
        assert_eq!(h[k], was[k], "{k}");
    }
    assert_eq!(h["statement"], json!(HEAVY_STATEMENT_OWN_POOLS));
    assert!(h["statement"].as_str().unwrap().contains("each bet at its own pool's price"));
}

#[test]
fn test_a_v3_bet_whose_pool_was_not_read_is_left_out_and_said_so() {
    let (c, rec) = rebuilt(false);
    let b = v3_line(&c);
    assert!(b["nock_usd"].is_null() && b["weth_usd"].is_null() && b["price_from"].is_null());
    // Never priced at the bet pool instead.
    assert_eq!(b["in_bet_pool"], json!(false));
    let h = bet_field_block(&c, Some(eth(&rec)), &operator_bets(), Err("there is no previous snapshot to compare with"));
    assert_eq!((h["bets_counted"].clone(), h["left_out"].clone()), (json!(2), json!([V3_BET])));
    assert_eq!((h["nock_usd"].clone(), h["weth_usd"].clone()), (json!("51.64"), json!("34.31")));
    assert!(h["text"].as_str().unwrap().ends_with("1 bet left out (#6991992): its NOCK and WETH were not valued at its own pool's price this cycle."), "{}", h["text"]);
    assert_eq!(h["statement"], json!(HEAVY_STATEMENT));
}

#[test]
fn test_get_shot_advice_prints_the_v3_bet_and_no_advice() {
    let (c, _) = rebuilt(true);
    let text = crate::bet_suggest_text::bet_suggestion_lines(&json!({ "derived_metrics": { "bet_suggestion": c } }), None);
    let line = v3_line(&c)["line"].as_str().unwrap();
    assert!(text.contains(line), "{text}");
    for w in ADVICE {
        assert!(!line.to_lowercase().contains(w), "{w} in {line}");
    }
}
