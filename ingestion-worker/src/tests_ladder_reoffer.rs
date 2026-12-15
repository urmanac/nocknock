//! An emptied ladder offered again (#187). When the ladder was laid (every near and deep
//! rung of the shape deposited; the cap is optional) and every tracked rung is empty, the
//! emptied rungs stand for nothing: the plan unfreezes and the shape is measured at the
//! price now, as on day one. The re-offer is quiet (operator, 2026-12-15), the cycle sets the
//! emptied rows tracked from the chain aside, and a ladder partly withdrawn stays as it is.
//! Tested on the bottle fixture (tests_ladder_bottle.rs) and on the snapshot the deployed
//! worker stored on 2026-12-06 with all four rungs empty.
use super::*;
use crate::tests_ladder_bottle::{card, deposit, fresh, row, st, stated_liquidity, CAP, DEEP, NEAR};
use crate::tests_ladder_liquidity::{moved, replanned};
use crate::tests_position_detect::{candidate, OPERATOR};
use chrono::Utc;
use serde_json::{json, Value};

pub(crate) fn live_2026_12_06() -> SnapshotData {
    let doc: Value = serde_json::from_str(include_str!("../testdata/events/live_2026-12-06.json")).unwrap();
    serde_json::from_value(doc["data"].clone()).expect("the stored snapshot reads as SnapshotData")
}

/// What each tracked rung was deposited with, as its reading states it, then re-planned.
fn with_deposits(mut env: SnapshotEnvelope, deposits: &[(u64, u128, i64)]) -> SnapshotEnvelope {
    for (nft, l, block) in deposits {
        let r = env.data.ladders.iter_mut().find(|r| r.position_id == format!("uniswap-v4:base:{nft}")).unwrap_or_else(|| panic!("no reading for {nft}"));
        r.since_deposit.deposit_liquidity = Some(l.to_string());
        r.since_deposit.deposit_block = Some(*block);
    }
    replanned(env)
}

/// The bottle laid in full (cap, near, deep), then every rung withdrawn whole.
fn all_emptied() -> SnapshotEnvelope {
    let (c, n, d) = stated_liquidity();
    with_deposits(moved(&[(CAP, 0), (NEAR, 0), (DEEP, 0)], 0.0), &[(9000002, c, 50), (9000003, n, 100), (9000001, d, 200)])
}

fn ladder_event(data: &SnapshotData) -> Option<Value> {
    crate::events::events_block(data, None, false, Utc::now()).as_array().unwrap().iter().find(|e| e["kind"] == "ladder_suggestion").cloned()
}

const EMPTIED: [&str; 3] = ["uniswap-v4:base:9000001", "uniswap-v4:base:9000002", "uniswap-v4:base:9000003"];

#[test]
fn test_a_laid_ladder_emptied_whole_is_offered_again_as_on_day_one_and_quietly() {
    let env = all_emptied();
    let shape = env.data.derived_metrics.ladder_shape.as_ref().unwrap();
    assert_eq!(shape["reoffer"]["emptied"], json!(EMPTIED));
    assert!(st(shape, "/rest_rule").starts_with("what the reserve gate allows now"), "not frozen by the emptied rungs: {}", shape["rest_rule"]);
    let l = card(&env);
    let day_one = card(&fresh());
    // The same three deposits, the same amounts as the fresh bottle at the same price.
    assert_eq!((st(&l, "/status"), &l["shown"]), ("ready", &json!(true)), "{l:#}");
    assert_eq!(st(&l, "/headline"), st(&day_one, "/headline"));
    for role in ["cap", "near", "deep"] {
        assert_eq!(st(deposit(&l, role), "/usdc/to_enter"), st(deposit(&day_one, role), "/usdc/to_enter"), "{role}");
        assert_eq!(st(row(&l, role), "/status"), "to_deposit", "{role}");
    }
    // Quiet, by the operator's choice; a first ladder stays at the top.
    assert_eq!(l["tier"], "quiet");
    assert_eq!(day_one["tier"], "top");
    assert!(day_one.get("reoffer").is_none(), "absent unless it is a re-offer");
    assert_eq!(l["reoffer"]["emptied"], json!(EMPTIED));
    assert_eq!((&l["reoffer"]["carried"], &l["reoffer"]["set_aside"]), (&json!(false), &json!([])));
    assert_eq!(
        st(&l, "/reoffer/text"),
        "Your previous ladder is empty (#9000001, #9000002, #9000003): every rung was withdrawn, so they no longer stand for your shape, and it is measured again at today's price, sized by the reserve gate, as on day one."
    );
    let mut data = env.data.clone();
    data.derived_metrics.ladder_suggestion = Some(l);
    assert_eq!(ladder_event(&data).unwrap()["tier"], "quiet");
    data.derived_metrics.ladder_suggestion = Some(day_one);
    assert_eq!(ladder_event(&data).unwrap()["tier"], "top");
}

#[test]
fn test_the_cap_is_optional_and_burned_rungs_count_as_empty() {
    let (_, n, d) = stated_liquidity();
    // The reserve left no room for the cap; the near and deep rungs were laid, then emptied.
    let l = card(&with_deposits(moved(&[(NEAR, 0), (DEEP, 0)], 0.0), &[(9000003, n, 100), (9000001, d, 200)]));
    assert_eq!(l["reoffer"]["emptied"], json!(["uniswap-v4:base:9000001", "uniswap-v4:base:9000003"]));
    assert_eq!(st(&l, "/status"), "ready");
    assert_eq!(st(row(&l, "cap"), "/status"), "to_deposit", "the cap is offered again too");
    // Both burned: no longer read as positions; detection states them closed.
    let mut env = moved(&[], 0.0);
    env.data.derived_metrics.position_detection = Some(json!({ "status": "ok", "tracked": [
        { "position_id": "uniswap-v4:base:9000003", "nft_id": 9000003, "role": "ladder", "rung": "near", "tick_lower": 273900, "tick_upper": 275400, "state": "closed", "mint_block": 100, "deposit_liquidity": n.to_string() },
        { "position_id": "uniswap-v4:base:9000001", "nft_id": 9000001, "role": "ladder", "rung": "deep", "tick_lower": 275400, "tick_upper": 276300, "state": "not_owned", "mint_block": 200, "deposit_liquidity": d.to_string() },
    ] }));
    let l = card(&replanned(env));
    assert_eq!(l["reoffer"]["emptied"], json!(["uniswap-v4:base:9000001", "uniswap-v4:base:9000003"]));
    assert_eq!(st(&l, "/status"), "ready");
}

#[test]
fn test_a_ladder_partly_withdrawn_or_never_laid_stays_as_it_is() {
    let (c, n, d) = stated_liquidity();
    // The cap still holds its NOCK; the near and deep rungs emptied: partly withdrawn.
    let l = card(&with_deposits(moved(&[(CAP, c), (NEAR, 0), (DEEP, 0)], 0.0), &[(9000002, c, 50), (9000003, n, 100), (9000001, d, 200)]));
    assert!(l.get("reoffer").is_none(), "{:#}", l["reoffer"]);
    assert_eq!(st(&l, "/status"), "ladder_deployed");
    assert_eq!(st(row(&l, "near"), "/status"), "withdrawn");
    // Half the deep still in: partly withdrawn, nothing offered again.
    let l = card(&with_deposits(moved(&[(CAP, 0), (NEAR, 0), (DEEP, d / 2)], 0.0), &[(9000002, c, 50), (9000003, n, 100), (9000001, d, 200)]));
    assert!(l.get("reoffer").is_none());
    assert_eq!(st(row(&l, "deep"), "/status"), "partly_withdrawn");
    // Only the deep was ever deposited, then pulled: the near rung was never laid, so the
    // plan stays frozen by the deep and still offers the near (not a dead end).
    let l = card(&with_deposits(moved(&[(DEEP, 0)], -2000.0), &[(9000001, d, 100)]));
    assert!(l.get("reoffer").is_none());
    assert_eq!(st(row(&l, "deep"), "/status"), "withdrawn");
    assert_eq!(st(row(&l, "near"), "/target_usdc"), "114.86", "frozen by what the deep rung was deposited with");
}

#[test]
fn test_the_live_ladder_of_2026_12_06_is_measured_again_below_its_bottom() {
    // All four rungs empty that day (cap #3244699, near #3244700, deep #3244701, a second
    // cap #3249844), NOCK at $0.00941, under the $0.01 bottom. Stored: "nothing is left to
    // deposit (3 withdrawn)" and "it is not offered again". Now the emptied rungs stand for
    // nothing, and the shape says plainly that no deposit is measured below its bottom.
    let mut data = live_2026_12_06();
    let stored = data.derived_metrics.ladder_suggestion.clone().unwrap();
    assert_eq!(st(&stored, "/headline"), "Ladder: nothing is left to deposit (3 withdrawn).");
    data.derived_metrics.ladder_shape = ladder_shape_block(&data, Utc::now());
    let env = SnapshotEnvelope {
        meta: SnapshotMeta { generated_at: Utc::now(), state_hash: String::new(), version: SNAPSHOT_SPEC_VERSION.to_string(), snapshot_id: uuid::Uuid::nil() },
        data,
    };
    let l = ladder_suggestion(&env, Ok(Some(0.01)));
    assert_eq!(
        l["reoffer"]["emptied"],
        json!(["uniswap-v4:base:3244699", "uniswap-v4:base:3244700", "uniswap-v4:base:3244701", "uniswap-v4:base:3249844"])
    );
    assert_eq!(st(&l, "/status"), "price_at_or_below_bottom");
    assert_eq!(l["tier"], "quiet");
    assert!(!serde_json::to_string(&l).unwrap().contains("not offered again"), "{l:#}");
}

#[test]
fn test_the_reoffer_is_carried_quiet_until_the_shape_is_deposited_in_full() {
    let reoffered = card(&all_emptied());
    // The next cycle: the rows are set aside, so the plan sees a first ladder.
    let mut next = fresh().data;
    next.derived_metrics.ladder_suggestion = Some(card(&fresh()));
    carry_reoffer(Some(&reoffered), &mut next);
    let l = next.derived_metrics.ladder_suggestion.as_ref().unwrap();
    assert_eq!((&l["tier"], &l["reoffer"]["carried"]), (&json!("quiet"), &json!(true)));
    assert_eq!(l["reoffer"]["emptied"], json!(EMPTIED));
    assert_eq!(ladder_event(&next).unwrap()["tier"], "quiet");
    // Deposited in full: the carry ends.
    let all = crate::tests_ladder_bottle::all_deployed();
    let mut done = all.data.clone();
    done.derived_metrics.ladder_suggestion = Some(card(&all));
    carry_reoffer(next.derived_metrics.ladder_suggestion.as_ref(), &mut done);
    assert!(done.derived_metrics.ladder_suggestion.as_ref().unwrap().get("reoffer").is_none());
    // No previous re-offer: nothing is carried.
    let mut first = fresh().data;
    first.derived_metrics.ladder_suggestion = Some(card(&fresh()));
    carry_reoffer(None, &mut first);
    carry_reoffer(Some(&card(&fresh())), &mut first);
    assert_eq!(first.derived_metrics.ladder_suggestion.as_ref().unwrap()["tier"], "top");
}

fn tracked_ladder(nft: u64, rung: &str) -> TrackedRow {
    TrackedRow {
        wallet: OPERATOR.to_string(),
        position_key: format!("uniswap-v4:base:{nft}"),
        protocol: TRACKED_PROTOCOL_V4.to_string(),
        network: TRACKED_NETWORK_BASE.to_string(),
        nft_id: nft,
        role: Some(LADDER_ROLE.to_string()),
        rung: Some(rung.to_string()),
        source: TRACKED_SOURCE_DETECTED.to_string(),
        ..TrackedRow::default()
    }
}

#[tokio::test]
async fn test_the_cycle_sets_aside_only_rows_it_reads_empty_and_never_a_config_entry() {
    let env = all_emptied();
    let mut data = env.data.clone();
    data.derived_metrics.ladder_suggestion = Some(card(&env));
    let store = PositionStore::mem();
    // The cap and the near tracked from the chain; the deep is a config.yaml entry (no row).
    for (nft, rung) in [(9000002, "cap"), (9000003, "near")] {
        store.insert_tracked_if_absent(&tracked_ladder(nft, rung)).await.unwrap();
        store.upsert_candidate(&candidate(nft)).await.unwrap();
    }
    let done = crate::position_detect::set_aside_emptied_rungs(&store, OPERATOR, &data).await;
    assert_eq!(done, vec!["uniswap-v4:base:9000002".to_string(), "uniswap-v4:base:9000003".to_string()]);
    assert!(store.tracked(OPERATOR).await.unwrap().is_empty());
    let choices: Vec<Option<String>> = store.candidates(OPERATOR).await.unwrap().iter().map(|c| c.choice.clone()).collect();
    assert_eq!(choices, vec![Some(CHOICE_DISMISSED.to_string()); 2], "set aside, as UNTRACK does");
    record_set_aside(&mut data, &done);
    let r = &data.derived_metrics.ladder_suggestion.as_ref().unwrap()["reoffer"];
    assert_eq!(r["set_aside"], json!(done));
    assert!(st(r, "/text").ends_with("The emptied rungs tracked from the chain are set aside (#9000002, #9000003), as UNTRACK does; each can be tracked again under Found on-chain."), "{}", r["text"]);
    // A row this snapshot does not read empty is never set aside, whatever the list says.
    let store = PositionStore::mem();
    store.insert_tracked_if_absent(&tracked_ladder(9000003, "near")).await.unwrap();
    let mut data2 = data.clone();
    data2.ladders.iter_mut().filter(|r| r.position_id.ends_with("9000003")).for_each(|r| r.state = "in_range".to_string());
    assert!(crate::position_detect::set_aside_emptied_rungs(&store, OPERATOR, &data2).await.is_empty());
    assert_eq!(store.tracked(OPERATOR).await.unwrap().len(), 1);
    // No re-offer: nothing is read or written.
    let mut plain = fresh().data;
    plain.derived_metrics.ladder_suggestion = Some(card(&fresh()));
    assert!(crate::position_detect::set_aside_emptied_rungs(&store, OPERATOR, &plain).await.is_empty());
    assert_eq!(store.tracked(OPERATOR).await.unwrap().len(), 1);
}

#[test]
fn test_both_transports_state_the_reoffer() {
    let env = all_emptied();
    let mut data = env.data.clone();
    data.derived_metrics.ladder_suggestion = Some(card(&env));
    let v = serde_json::to_value(&data).unwrap();
    let advice = crate::mcp_text::format_shot_advice_text(&v);
    let text = crate::ladder_suggest_text::with_ladder_suggestion(&advice, &v, Some("ok"));
    assert!(text.contains("  Your previous ladder is empty (#9000001, #9000002, #9000003): every rung was withdrawn"), "{text}");
}
