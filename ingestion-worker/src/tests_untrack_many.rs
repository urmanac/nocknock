//! UNTRACK many (#202): one request untracks every listed row tracked from the chain, by
//! UNTRACK's own rules, reports each refusal, and the handler runs one cycle after it.
use super::*;
use crate::tests_position_detect::{book, book_without_v4, store_at, OPERATOR};
use serde_json::Value;

fn row(protocol: &str, nft_id: u64, role: Option<&str>) -> TrackedRow {
    let key = if protocol == "aerodrome-cl" { aero_cl_position_key("base", nft_id) } else { v4_position_key("base", nft_id) };
    TrackedRow {
        wallet: OPERATOR.to_string(),
        position_key: key,
        protocol: protocol.to_string(),
        network: "base".to_string(),
        nft_id,
        pool_id: "0xpool".to_string(),
        tick_lower: -600,
        tick_upper: 600,
        role: role.map(str::to_string),
        source: "detected".to_string(),
        ..TrackedRow::default()
    }
}

async fn seeded() -> PositionStore {
    let store = store_at(Utc.timestamp_opt(1_765_800_000, 0).unwrap());
    for r in [row("aerodrome-cl", 5584842, Some("bet")), row("aerodrome-cl", 6306299, Some("bet")), row("uniswap-v4", 3244699, Some("ladder")), row("uniswap-v4", 3244700, Some("ladder"))] {
        assert!(store.insert_tracked_if_absent(&r).await.unwrap());
    }
    store
}

fn keys(v: &Value, field: &str) -> Vec<String> {
    v[field].as_array().unwrap().iter().map(|e| e["position_id"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn untracks_every_listed_row_and_reports_each_refusal_without_stopping() {
    let store = seeded().await;
    let cfg = book_without_v4();
    let ids: Vec<String> = [
        "aerodrome-cl:base:5584842",
        " aerodrome-cl:base:6306299 ",
        "uniswap-v4:base:3244699",
        "aerodrome-cl:base:5584842", // a repeat: dropped
        "",                          // blank: dropped
        "uniswap-v4:base:999",       // not tracked
        "uniswap-v3:base:6336662",   // a config.yaml entry
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let v = untrack_positions(&store, OPERATOR, &cfg.positions, &ids).await.unwrap();
    assert_eq!(v["status"], "partial");
    assert_eq!(keys(&v, "untracked"), vec!["aerodrome-cl:base:5584842", "aerodrome-cl:base:6306299", "uniswap-v4:base:3244699"]);
    assert_eq!(v["untracked"][0]["nft_id"], 5584842);
    assert_eq!(keys(&v, "refused"), vec!["uniswap-v4:base:999", "uniswap-v3:base:6336662"]);
    assert_eq!(v["refused"][0]["error"], "NOT_TRACKED");
    assert_eq!(v["refused"][1]["error"], "CONFIG_POSITION");
    assert!(v["refused"][1]["detail"].as_str().unwrap().contains("config.yaml"));
    assert_eq!(v["note"], "Untracked 3 positions: each NFT is still in your wallet, no longer counted, listed as set aside and can be tracked again. 2 were refused, each with its reason.");
    // Only the row not listed is still tracked, and the untracked ones are set aside.
    let left: Vec<String> = store.tracked(OPERATOR).await.unwrap().into_iter().map(|r| r.position_key).collect();
    assert_eq!(left, vec!["uniswap-v4:base:3244700"]);
    // Asking again untracks nothing and says so.
    let again = untrack_positions(&store, OPERATOR, &cfg.positions, &["aerodrome-cl:base:5584842".to_string()]).await.unwrap();
    assert_eq!(again["status"], "nothing_untracked");
    assert_eq!(again["note"], "Nothing was untracked. 1 was refused, each with its reason.");
    // All of them: "untracked".
    let all = untrack_positions(&store, OPERATOR, &cfg.positions, &["uniswap-v4:base:3244700".to_string()]).await.unwrap();
    assert_eq!(all["status"], "untracked");
    assert_eq!(all["note"], "Untracked 1 position: each NFT is still in your wallet, no longer counted, listed as set aside and can be tracked again.");
    assert!(store.tracked(OPERATOR).await.unwrap().is_empty());
}

#[tokio::test]
async fn an_empty_or_oversized_list_changes_nothing() {
    let store = seeded().await;
    let cfg = book();
    let e = untrack_positions(&store, OPERATOR, &cfg.positions, &[]).await.unwrap_err();
    assert_eq!((e.0, e.1), (StatusCode::BAD_REQUEST, "NO_POSITIONS"));
    let e = untrack_positions(&store, OPERATOR, &cfg.positions, &["  ".to_string()]).await.unwrap_err();
    assert_eq!(e.1, "NO_POSITIONS");
    let many: Vec<String> = (0..=UNTRACK_MANY_MAX as u64).map(|i| v4_position_key("base", i + 1)).collect();
    let e = untrack_positions(&store, OPERATOR, &cfg.positions, &many).await.unwrap_err();
    assert_eq!((e.0, e.1), (StatusCode::BAD_REQUEST, "TOO_MANY"));
    assert!(e.2.ends_with("Nothing changed."));
    assert_eq!(store.tracked(OPERATOR).await.unwrap().len(), 4, "nothing was untracked");
}

#[tokio::test]
async fn an_unreadable_database_is_a_refusal_per_row_never_a_silent_success() {
    let store = seeded().await;
    if let PositionStore::Mem(m) = &store {
        m.lock().unwrap().unreadable = true;
    }
    let v = untrack_positions(&store, OPERATOR, &book().positions, &["aerodrome-cl:base:5584842".to_string()]).await.unwrap();
    assert_eq!(v["status"], "nothing_untracked");
    assert_eq!(v["refused"][0]["error"], "DB_ERROR");
}

#[test]
fn the_route_is_a_guarded_write_and_runs_one_cycle_only_when_something_changed() {
    let router = include_str!("api.rs");
    let at = router.find("\"/v1/positions/untrack-many\"").expect("routed");
    assert!(at < router.find(".layer(axum::middleware::from_fn(refuse_cross_site_writes))").unwrap(), "inside the cross-site guard");
    let src = include_str!("position_detect.rs");
    let handler = &src[src.find("pub(crate) async fn untrack_many_handler").unwrap()..];
    let handler = &handler[..handler.find("\n}\n").unwrap()];
    assert_eq!(handler.matches("with_cycle(").count(), 1, "one cycle for the whole list");
    assert!(handler.contains("not run: nothing changed"));
    let api = include_str!("../../specs/core/api.yaml");
    assert!(api.contains("  /positions/untrack-many:"));
}

#[test]
fn the_mcp_text_calls_a_bet_a_bet_found_in_the_gauge() {
    let tracked = |role: Option<&str>, source: &str| {
        serde_json::json!({ "derived_metrics": { "position_detection": {
            "status": "ok", "tracked": [{ "nft_id": 5584842, "role": role, "rung": null, "source": source, "state": "closed", "note": "the NFT no longer exists" }],
            "found_not_counted": { "positions": [] }, "dismissed": { "positions": [] }
        } } })
    };
    let text = crate::position_detect_text::position_detection_lines(&tracked(Some("bet"), "detected"));
    assert!(text.contains("NFT #5584842 as a WETH/NOCK bet, tracked by itself: found staked in the bet gauge."), "{text}");
    assert!(!text.contains("suggested rung") && !text.contains("as LP"), "{text}");
    let tap = crate::position_detect_text::position_detection_lines(&tracked(Some("bet"), "confirmed"));
    assert!(tap.contains("NFT #5584842 as a WETH/NOCK bet, tracked by your tap."), "{tap}");
    let lp = crate::position_detect_text::position_detection_lines(&tracked(None, "confirmed"));
    assert!(lp.contains("as LP (never a rebuild target), tracked by your tap."), "{lp}");
}
