//! The cheap evidence that nothing moved, and what a scheduled tick does with it (quiet.rs).

use crate::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const BASE: ChainBaseline = ChainBaseline { block: 1000, wallet_nonce: 7 };

#[test]
fn test_the_verdict_is_quiet_only_when_neither_signal_changed() {
    assert_eq!(probe_verdict(&BASE, 7, 0), ProbeVerdict::Quiet);
    // The wallet sent a transaction.
    let moved = probe_verdict(&BASE, 8, 0);
    assert_eq!(moved, ProbeVerdict::Moved("the wallet's transaction count went from 7 to 8".to_string()));
    // Any NOCK transfer anywhere: a swap in a NOCK pool is one.
    assert_eq!(probe_verdict(&BASE, 7, 3), ProbeVerdict::Moved("3 NOCK transfer(s) since block 1000".to_string()));
    // A count that went DOWN is not "the same" either (a reorg, another node).
    assert!(matches!(probe_verdict(&BASE, 6, 0), ProbeVerdict::Moved(_)));
}

#[test]
fn test_a_tick_probes_only_with_a_good_cycle_and_a_baseline_behind_it() {
    let s = |secs| Some(Duration::from_secs(secs));
    // Boot.
    assert_eq!(tick_plan(None, false, false, false, 1800, 86_400), TickPlan::Full("no cycle has run yet"));
    // A failed cycle is retried in full, never excused by a quiet chain.
    assert_eq!(tick_plan(s(1800), true, true, false, 1800, 86_400), TickPlan::Full("the last cycle failed"));
    // No baseline (it could not be read): nothing to compare against.
    assert!(matches!(tick_plan(s(1800), false, false, false, 1800, 86_400), TickPlan::Full(_)));

    // Nobody looking: probe for a day, then read in full whatever the evidence says.
    assert_eq!(tick_plan(s(1800), false, true, false, 1800, 86_400), TickPlan::Probe);
    assert_eq!(tick_plan(s(86_399), false, true, false, 1800, 86_400), TickPlan::Probe);
    assert!(matches!(tick_plan(s(86_400), false, true, false, 1800, 86_400), TickPlan::Full(_)));

    // A viewer: probe every tick, but a snapshot 30 minutes old is read again.
    assert_eq!(tick_plan(s(300), false, true, true, 1800, 86_400), TickPlan::Probe);
    assert_eq!(tick_plan(s(1799), false, true, true, 1800, 86_400), TickPlan::Probe);
    assert!(matches!(tick_plan(s(1800), false, true, true, 1800, 86_400), TickPlan::Full(_)));
}

#[test]
fn test_the_oldest_a_standing_snapshot_may_get() {
    assert_eq!(max_snapshot_age_seconds(true, 1800, 86_400), 1800);
    assert_eq!(max_snapshot_age_seconds(false, 1800, 86_400), 86_400);
    // A quiet limit below the idle window is read as the idle window.
    assert_eq!(max_snapshot_age_seconds(false, 1800, 60), 1800);
    assert_eq!(max_snapshot_age_seconds(false, 0, 0), 1);
}

#[test]
fn test_hex_quantities() {
    assert_eq!(parse_hex_quantity(Some(&json!("0x1a"))), Some(26));
    assert_eq!(parse_hex_quantity(Some(&json!("0x0"))), Some(0));
    for bad in [json!("0x"), json!("1a"), json!(26), json!(null), json!("0xzz")] {
        assert_eq!(parse_hex_quantity(Some(&bad)), None, "{bad}");
    }
    assert_eq!(parse_hex_quantity(None), None);
}

/// A node that answers the three methods the quiet check uses and counts every request.
async fn fake_node(nonce: &'static str, logs: serde_json::Value) -> (String, Arc<AtomicUsize>, Arc<std::sync::Mutex<Vec<serde_json::Value>>>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (c, s) = (calls.clone(), seen.clone());
    let app = axum::Router::new().route(
        "/",
        axum::routing::post(move |Json(req): Json<serde_json::Value>| {
            let (c, s, logs) = (c.clone(), s.clone(), logs.clone());
            async move {
                c.fetch_add(1, Ordering::SeqCst);
                s.lock().unwrap().push(req.clone());
                let result = match req["method"].as_str() {
                    Some("eth_blockNumber") => json!("0x3e8"),
                    Some("eth_getTransactionCount") => json!(nonce),
                    Some("eth_getLogs") => logs,
                    _ => return Json(json!({ "jsonrpc": "2.0", "id": req["id"], "error": { "code": -32601, "message": "no such method" } })),
                };
                Json(json!({ "jsonrpc": "2.0", "id": req["id"], "result": result }))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, calls, seen)
}

const WALLET: &str = "0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266";

#[tokio::test]
async fn test_a_quiet_chain_costs_two_requests() {
    let (url, calls, seen) = fake_node("0x7", json!([])).await;
    let client = Client::new();
    assert_eq!(read_baseline(&client, &url, WALLET).await.unwrap(), BASE);
    assert_eq!(calls.swap(0, Ordering::SeqCst), 2, "the baseline: block number and transaction count");

    assert_eq!(probe(&client, &url, WALLET, &BASE).await.unwrap(), ProbeVerdict::Quiet);
    assert_eq!(calls.load(Ordering::SeqCst), 2, "the check: transaction count and one log query");
    let seen = seen.lock().unwrap();
    let logs = seen.iter().find(|r| r["method"] == "eth_getLogs").unwrap();
    // NOCK Transfer logs, from the block after the baseline to the head.
    assert_eq!(logs["params"][0]["address"].as_str(), Some(NOCK_BASE));
    assert_eq!(logs["params"][0]["topics"][0].as_str(), Some(TRANSFER_EVENT_TOPIC));
    assert_eq!(logs["params"][0]["fromBlock"].as_str(), Some("0x3e9"));
    assert_eq!(logs["params"][0]["toBlock"].as_str(), Some("latest"));
    let nonce = seen.iter().find(|r| r["method"] == "eth_getTransactionCount").unwrap();
    assert_eq!(nonce["params"], json!([WALLET, "latest"]));
}

#[tokio::test]
async fn test_a_wallet_transaction_or_a_nock_transfer_is_seen() {
    let client = Client::new();
    // The wallet sent something: one request is enough to know.
    let (url, calls, _) = fake_node("0x8", json!([])).await;
    assert!(matches!(probe(&client, &url, WALLET, &BASE).await.unwrap(), ProbeVerdict::Moved(_)));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    // Somebody swapped NOCK.
    let (url, _, _) = fake_node("0x7", json!([{ "blockNumber": "0x3f0" }, { "blockNumber": "0x3f1" }])).await;
    assert_eq!(probe(&client, &url, WALLET, &BASE).await.unwrap(), ProbeVerdict::Moved("2 NOCK transfer(s) since block 1000".to_string()));
}

#[tokio::test]
async fn test_a_check_that_cannot_be_made_is_an_error_never_quiet() {
    let client = Client::new();
    // A node that answers nonsense for the log query.
    let (url, _, _) = fake_node("0x7", json!("not a list")).await;
    assert!(probe(&client, &url, WALLET, &BASE).await.is_err());
    // A node that is not there, with no URL in the error.
    let err = probe(&client, "http://127.0.0.1:1/v2/SECRETKEY", WALLET, &BASE).await.unwrap_err().to_string();
    assert!(!err.contains("SECRETKEY") && !err.contains("127.0.0.1"), "{err}");
    assert!(read_baseline(&client, "http://127.0.0.1:1/v2/SECRETKEY", WALLET).await.is_err());
}

#[test]
fn test_a_new_snapshot_starts_without_a_quiet_check() {
    let presence = Presence::default();
    let t0 = std::time::Instant::now();
    assert_eq!(presence.baseline(), None);
    assert!(presence.since_last_full_cycle(t0).is_none());
    presence.note_cycle_started(t0);
    presence.set_baseline(Some(BASE));
    let at = Utc.with_ymd_and_hms(2026, 12, 5, 12, 0, 0).unwrap();
    presence.note_quiet_check(at);
    assert_eq!(presence.last_quiet_check(), Some(at));
    // A tick that lets the snapshot stand moves the schedule, not the full cycle's clock.
    let later = t0 + Duration::from_secs(1800);
    presence.note_tick(later);
    assert_eq!(presence.since_last_cycle(later), Some(Duration::ZERO));
    assert_eq!(presence.since_last_full_cycle(later), Some(Duration::from_secs(1800)));
    // The next full cycle: a new baseline, and its snapshot has no quiet check yet.
    presence.note_cycle_started(later);
    presence.set_baseline(Some(ChainBaseline { block: 2000, wallet_nonce: 7 }));
    assert_eq!(presence.last_quiet_check(), None);
    // A failed cycle leaves nothing to compare against.
    presence.set_baseline(None);
    assert_eq!(presence.baseline(), None);
}

#[test]
fn test_which_requests_are_operator_writes() {
    use axum::http::Method;
    for path in ["/v1/positions/track", "/v1/positions/dismiss", "/v1/execute/record-accumulation", "/v1/execute/record-harvest", "/v1/accumulation/candidates/dismiss"] {
        assert!(is_operator_write(&Method::POST, path), "{path}");
    }
    // Reads, the refresh itself, sign-in, the heartbeat and the MCP change nothing a snapshot says.
    assert!(!is_operator_write(&Method::GET, "/v1/positions/found"));
    assert!(!is_operator_write(&Method::GET, "/v1/execute/claim-fees/payload"));
    for path in ["/v1/ingest", "/v1/presence", "/v1/session/verify", "/v1/mcp", "/v1/accumulation/quotes/refresh", "/v1/notifications/test"] {
        assert!(!is_operator_write(&Method::POST, path), "{path}");
    }
}

#[tokio::test]
async fn test_a_refused_operator_write_keeps_the_baseline_and_the_middleware_sees_the_state() {
    // A worker with no database: every operator write fails, so the baseline must stay.
    let config: AppConfig = serde_yaml::from_str("alchemy_api_keys: [\"YOUR_ALCHEMY_API_KEY\"]\n").unwrap();
    let state = Arc::new(AppState {
        db: sqlx::postgres::PgPoolOptions::new().acquire_timeout(Duration::from_millis(200)).connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap(),
        http_client: Client::new(),
        config: Arc::new(config),
        latest_snapshot: Mutex::new(None),
        last_sync_duration_ms: std::sync::atomic::AtomicU64::new(0),
        last_ingest_error: std::sync::Mutex::new(None),
        cycle_gate: CycleGate::default(),
        quote_refresh_at: std::sync::Mutex::new(None),
        exit: ExitState::default(),
        history: HistoryState::default(),
        presence: Presence::default(),
    });
    state.presence.set_baseline(Some(BASE));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let served = state.clone();
    tokio::spawn(async move { axum::serve(listener, api_router(served)).await.unwrap() });
    let client = Client::new();
    let r = client.post(format!("http://{addr}/v1/positions/track")).json(&json!({})).send().await.unwrap();
    assert!(!r.status().is_success(), "{}", r.status());
    assert_eq!(state.presence.baseline(), Some(BASE));
    // The same middleware, on a write that succeeds (sign-out always answers 200), leaves
    // the baseline alone because sign-out is not an operator write.
    let r = client.post(format!("http://{addr}/v1/session/end")).send().await.unwrap();
    assert!(r.status().is_success());
    assert_eq!(state.presence.baseline(), Some(BASE));
}
