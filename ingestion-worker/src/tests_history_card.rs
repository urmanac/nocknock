//! The bodies the dashboard's inventory card (#232) is tested on, written and pinned here.
//!
//! Each file `testdata/history/card_<state>.json` is what the worker's own handlers
//! (`history_status_from`, `backfill_history`) answer after a read of the local test node,
//! never a body typed by hand. `frontend/src/inventory.fixture.ts` reads the same files, so
//! the worker and the card cannot drift: a changed body fails here, and once rewritten
//! runs through the card's tests. The only edits are of the worker's clock: `last_read_at`,
//! and the time in the words of a try that did not reach the chain.
//!
//! The wallet of these bodies sent nothing before the sixteen real transactions: their
//! nonces are ALTERED to 0 to 15, so that the years before 2026 are read whole.
//!
//! After an intended change:
//!   NOCKNOCK_BLESS_HISTORY=1 SQLX_OFFLINE=true cargo test tests_history::card
//! then review the diff and run the frontend's tests.
use super::*;

const READ_AT: &str = "2026-12-23T14:05:00+00:00";
/// When a try that did not reach the chain was made, in the worker's words.
const TRIED_AT: &str = "2026-12-24 03:49:00 UTC";

/// `words` with the time of a try that did not reach the chain made fixed.
fn at_a_fixed_time(words: &mut Value) {
    if let Some(rest) = words.as_str().and_then(|w| w.strip_prefix(NOT_REACHED)) {
        *words = json!(format!("{NOT_REACHED}{TRIED_AT}{}", &rest[TRIED_AT.len()..]));
    }
}

/// One line per field and one per year: a body is a few hundred lines when printed in full.
fn printed(body: &Value) -> String {
    let fields: Vec<String> = body
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| match v.as_array().filter(|a| k == "years" && !a.is_empty()) {
            Some(years) => format!("  \"years\": [\n{}\n  ]", years.iter().map(|y| format!("    {y}")).collect::<Vec<_>>().join(",\n")),
            None => format!("  \"{k}\": {v}"),
        })
        .collect();
    format!("{{\n{}\n}}\n", fields.join(",\n"))
}

fn assert_pinned(state: &str, mut body: Value) {
    if !body["last_read_at"].is_null() {
        body["last_read_at"] = json!(READ_AT);
    }
    for words in ["/last_error", "/read/stopped"] {
        body.pointer_mut(words).map(at_a_fixed_time);
    }
    let actual = printed(&body);
    assert_eq!(serde_json::from_str::<Value>(&actual).unwrap(), body);
    let path = format!("{}/testdata/history/card_{state}.json", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("NOCKNOCK_BLESS_HISTORY").is_ok() {
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{path} is checked in"));
    assert!(actual == expected, "{path} changed; run with NOCKNOCK_BLESS_HISTORY=1 and review the diff");
}

fn state() -> Arc<AppState> {
    state_with(&format!("[\"{WALLET}\"]"))
}

/// GET /v1/history/status, as a worker that is not reading answers it.
async fn got(store: &HistoryStore) -> Value {
    let (code, body) = body_of(history_status_from(&state(), store).await).await;
    assert_eq!(code, 200);
    body
}

/// POST /v1/history/backfill of a signed-in viewer.
async fn tapped(state: &Arc<AppState>, url: &str, store: &HistoryStore, budgets: HistoryBudgets) -> (u16, Value) {
    let headers = signed_in(state);
    body_of(backfill_history(state, &headers, Some(url), store.clone(), budgets).await).await
}

/// A test node whose chain holds the real window as the wallet's first transactions, and
/// `more`.
async fn young(more: Vec<(Value, Value)>, faults: Faults) -> (String, SharedChain) {
    let mut txs = real_txs();
    for (tx, _) in &mut txs {
        tx["nonce"] = json!(format!("0x{:x}", num(tx, "nonce") - 1256));
    }
    txs.extend(more);
    let (url, chain) = node(txs, faults).await;
    chain.lock().unwrap().first_nonce = 0;
    (url, chain)
}

fn mem(store: &HistoryStore, change: impl FnOnce(&mut MemHistory)) {
    match store {
        HistoryStore::Mem(m) => change(&mut m.lock().unwrap()),
        HistoryStore::Pg(_) => unreachable!(),
    }
}

#[tokio::test]
async fn test_card_bodies_from_never_read_to_nothing_left() {
    assert_pinned("never_read", got(&HistoryStore::mem()).await);

    let (url, _) = young(vec![], Faults::default()).await;
    let (state, store) = (state(), HistoryStore::mem());
    let (code, first) = tapped(&state, &url, &store, quick()).await;
    assert_eq!((code, &first["read"]), (200, &json!({ "state": "finished", "stored": 16, "stopped": AGAIN })));
    assert_pinned("first_read", first);

    // Inside the wait. The tap is answered well within the second that is rounded up.
    *state.history.not_before.lock().unwrap() = Some(std::time::Instant::now() + Duration::from_millis(41_900));
    let (code, body) = tapped(&state, &url, &store, quick()).await;
    assert_eq!((code, &body["read"]), (200, &json!({ "state": "cooldown", "retry_after_seconds": 42 })));
    assert_pinned("cooldown", body);

    // While another read is under way: the figures are the last read's.
    state.history.reading.store(true, std::sync::atomic::Ordering::SeqCst);
    let (code, body) = tapped(&state, &url, &store, quick()).await;
    assert_eq!((code, &body["reading"], &body["read"]["state"]), (202, &json!(true), &json!("running")));
    assert_pinned("running", body);

    let (_, second) = tapped(&self::state(), &url, &store, quick()).await;
    assert_eq!(second["read"], json!({ "state": "finished", "stored": 0, "stopped": null }));
    assert_pinned("nothing_left", second);
}

/// A first read that has not ended, or that a restart cut off: rows and years are stored
/// and how the read ended is not. The open year has no known end then, and the body's
/// `swept` is true for it: the card must not take that for a proof.
#[tokio::test]
async fn test_card_body_while_the_first_read_runs() {
    let (url, _) = young(vec![], Faults::default()).await;
    let store = HistoryStore::mem();
    tap(&url, &store).await;
    mem(&store, |m| {
        m.scan = None;
        m.years.retain(|y| y.year == 2026);
        m.cursors.retain(|c| c.year == 2026);
    });
    let state = state();
    state.history.reading.store(true, std::sync::atomic::Ordering::SeqCst);
    let (code, body) = tapped(&state, &url, &store, quick()).await;
    assert_eq!((code, &body["status"], &body["pinned_block"], &body["transactions"]), (202, &json!("not_read"), &Value::Null, &json!(16)));
    assert_eq!((&body["years"][0]["open"], &body["years"][0]["swept"]), (&json!(true), &json!(true)));
    assert_pinned("first_read_running", body);
}

#[tokio::test]
async fn test_card_body_of_a_read_the_node_limited() {
    let (url, chain) = young(vec![], Faults::default()).await;
    let budgets = HistoryBudgets { at_once: 1, ..quick() };
    read_history(&Client::new(), &url, &HistoryStore::mem(), WALLET, 2026, budgets).await;
    let before = chain.lock().unwrap().asked.iter().position(|(m, _)| m == "eth_getTransactionReceipt").unwrap();
    faults(&chain, |f| f.limit_after = Some(before + 13));
    // The years before 2026 were not reached.
    let (_, body) = tapped(&state(), &url, &HistoryStore::mem(), budgets).await;
    let y = &body["years"][0];
    assert_eq!((body["years"].as_array().unwrap().len(), &y["nonces"]["read"], &y["backlog"]), (1, &json!(false), &json!(9)));
    assert_pinned("limited", body);
}

/// All at once: a sent transaction missing, ETH not explained, a hash not stored, a query
/// refused and a hash of another table that cannot be read.
#[tokio::test]
async fn test_card_body_with_everything_missing() {
    let txs = vec![incoming('a', 63_640_000)];
    let (gone, stuck, known) = (hash_of(1267), hash_with('a'), hash_with('b'));
    let faults = Faults {
        unlisted: [gone.clone()].into(),
        no_receipt: [gone, stuck, known.clone()].into(),
        refused: vec!["erc721".to_string()],
        ..Default::default()
    };
    let (url, _) = young(txs, faults).await;
    let store = HistoryStore::mem();
    know(&store, &[known]);
    let (_, body) = tapped(&state(), &url, &store, quick()).await;
    let y = &body["years"][0];
    assert_eq!((&y["nonces"]["missing_count"], &y["backlog"], &y["swept"]), (&json!(1), &json!(1), &json!(false)));
    assert!(y["eth"]["unexplained_wei"].as_str().unwrap() != "0" && y["last_error"].is_string());
    assert_eq!(body["known_hashes"]["not_stored"].as_array().unwrap().len(), 1);
    assert_pinned("missing", body);
}

/// The list is read further than the count, and the balance not at all.
#[tokio::test]
async fn test_card_body_of_checks_that_stop_early() {
    let (url, chain) = young(vec![], Faults { no_method: vec!["eth_getBalance".to_string()], ..Default::default() }).await;
    let store = HistoryStore::mem();
    tap(&url, &store).await;
    chain.lock().unwrap().pinned = PINNED + 100;
    faults(&chain, |f| f.no_method.push("eth_getTransactionCount".to_string()));
    let (_, body) = tapped(&state(), &url, &store, quick()).await;
    let y = &body["years"][0];
    assert_eq!((&y["nonces"]["none_missing"], &y["eth"]["unexplained_wei"], &y["checked_to_block"]), (&Value::Null, &Value::Null, &json!(PINNED)));
    assert_pinned("half_checked", body);
}

/// 2026 is closed and its second listing is not due, 2027 is open, and the index listed a
/// hash of 2026 that is not on the chain. The worker's order is 2026, 2027, 2025.
#[tokio::test]
async fn test_card_body_after_the_year_ended() {
    let txs = vec![incoming('a', 63_640_000)];
    let (url, chain) = young(txs, Faults { no_receipt: [hash_with('a')].into(), ..Default::default() }).await;
    let store = HistoryStore::mem();
    chain.lock().unwrap().pinned = IN_2027 + 50;
    tap(&url, &store).await;
    chain.lock().unwrap().txs.truncate(16);
    for _ in 0..2 {
        tap(&url, &store).await;
    }
    let body = got(&store).await;
    assert_eq!((&body["years"][0]["year"], &body["years"][1]["year"], &body["years"][2]["year"]), (&json!(2026), &json!(2027), &json!(2025)));
    assert_eq!((&body["years"][0]["listed_again"]["done"], body["years"][0]["not_on_chain"].as_array().unwrap().len()), (&json!(false), 1));
    assert_pinned("year_ended", body);
}

/// More hashes wait than the body lists.
#[tokio::test]
async fn test_card_body_with_more_not_stored_than_listed() {
    let extra: Vec<_> = (0..60)
        .map(|i| {
            let mut t = incoming('a', 63_640_000 + i);
            let hash = json!(format!("0x{:064x}", 0xabc000 + i));
            (t.0["hash"], t.1["transactionHash"]) = (hash.clone(), hash);
            t
        })
        .collect();
    let refused = extra.iter().map(|t| t.0["hash"].as_str().unwrap().to_string()).collect();
    let (url, _) = young(extra, Faults { no_receipt: refused, ..Default::default() }).await;
    let (_, body) = tapped(&state(), &url, &HistoryStore::mem(), HistoryBudgets { at_once: 1, ..quick() }).await;
    let y = &body["years"][0];
    assert_eq!((&y["backlog"], y["not_stored"].as_array().unwrap().len()), (&json!(60), NOT_STORED_LISTED));
    assert_pinned("many_not_stored", body);
}

/// Nothing is missing by count and the check still fails: ALTERED, the year's stored edge
/// is set below the rows'. `missing_count` 0 alone must not read as a proof.
#[tokio::test]
async fn test_card_body_when_the_edges_disagree() {
    let (url, _) = young(vec![], Faults::default()).await;
    let store = HistoryStore::mem();
    tap(&url, &store).await;
    mem(&store, |m| m.years.iter_mut().find(|y| y.year == 2026).unwrap().nonce_end = Some(14));
    let body = got(&store).await;
    let n = &body["years"][0]["nonces"];
    assert_eq!((&n["missing_count"], &n["none_missing"], &n["outside"]), (&json!(0), &json!(false), &json!([14, 15])));
    assert_pinned("edges_disagree", body);
}

/// The chain has gone on for weeks and the next try gets HTTP 429 on its first request. The
/// date and the block stay those of the last read that reached the chain: together they say
/// how far the open year was checked. The words say that there was a later try.
#[tokio::test]
async fn test_card_body_of_a_try_that_did_not_reach_the_chain() {
    let (url, chain) = young(vec![], Faults::default()).await;
    let store = HistoryStore::mem();
    for _ in 0..2 {
        tap(&url, &store).await;
    }
    let before = Utc::now() - chrono::Duration::days(60);
    mem(&store, |m| m.scan.as_mut().unwrap().last_read_at = before);
    assert_eq!(got(&store).await["last_try_reached_the_chain"], true);
    chain.lock().unwrap().pinned = PINNED + 2_500_000;
    faults(&chain, |f| f.limited_methods.push("eth_getBlockByNumber".to_string()));
    for _ in 0..2 {
        let (_, body) = tapped(&state(), &url, &store, quick()).await;
        assert_eq!((&body["pinned_block"], &body["last_read_at"]), (&json!(PINNED), &json!(before.to_rfc3339())), "one read's block and date");
        assert_eq!((&body["last_try_reached_the_chain"], &body["last_stored"], &body["last_error"]), (&json!(false), &json!(0), &body["read"]["stopped"]));
        let words = body["last_error"].as_str().unwrap();
        assert!(words.starts_with(NOT_REACHED) && words.ends_with(" did not reach the chain, so nothing was checked: the node limited the read (HTTP 429)."), "{words}");
    }
    let (_, body) = tapped(&state(), &url, &store, quick()).await;
    assert_pinned("not_reached", body);

    // The next read that reaches it states its own.
    faults(&chain, |f| f.limited_methods.clear());
    let (_, body) = tapped(&state(), &url, &store, quick()).await;
    assert_eq!((&body["pinned_block"], &body["last_try_reached_the_chain"]), (&json!(PINNED + 2_500_000), &json!(true)));
    assert!(body["last_read_at"].as_str().unwrap() > before.to_rfc3339().as_str());
}

/// No read has reached the chain yet: there is no date and no block to state.
#[tokio::test]
async fn test_card_body_when_the_chain_was_never_reached() {
    let (url, _) = young(vec![], Faults { limited_methods: vec!["eth_getBlockByNumber".to_string()], ..Default::default() }).await;
    let store = HistoryStore::mem();
    let (_, body) = tapped(&state(), &url, &store, quick()).await;
    assert_eq!((&body["status"], &body["pinned_block"], &body["last_read_at"], &body["last_try_reached_the_chain"]), (&json!("read"), &Value::Null, &Value::Null, &json!(false)));
    assert_pinned("never_reached", body);
}

/// A read ends after the status read its row and before the body is whole. Those figures are
/// the old ones, so the body must not say that no read is running: the card stops asking.
#[tokio::test]
async fn test_a_status_with_old_figures_never_says_that_the_read_is_over() {
    use std::sync::atomic::Ordering;
    let (url, _) = young(vec![], Faults::default()).await;
    let (state, store) = (state(), HistoryStore::mem());
    tap(&url, &store).await;
    let old = got(&store).await["last_read_at"].clone();
    for tapping in [false, true] {
        state.history.reading.store(true, Ordering::SeqCst);
        let ends = state.clone();
        mem(&store, |m| {
            m.after_scan.0 = Some(Box::new(move |m| {
                m.scan.as_mut().unwrap().last_read_at += chrono::Duration::hours(1);
                ends.history.reading.store(false, Ordering::SeqCst);
            }))
        });
        let body = if tapping {
            tapped(&state, &url, &store, quick()).await.1
        } else {
            body_of(history_status_from(&state, &store).await).await.1
        };
        assert_eq!(body["reading"], true, "tapping: {tapping}");
        let (_, next) = body_of(history_status_from(&state, &store).await).await;
        assert_eq!(next["reading"], false);
        assert!(next["last_read_at"].as_str().unwrap() > old.as_str().unwrap());
    }
}

/// A read that starts while the status is built: the figures can be of two moments.
#[tokio::test]
async fn test_a_status_built_while_a_read_starts_says_that_one_is_running() {
    let (state, store) = (state(), HistoryStore::mem());
    let starts = state.clone();
    mem(&store, |m| m.after_scan.0 = Some(Box::new(move |_| starts.history.reading.store(true, std::sync::atomic::Ordering::SeqCst))));
    let (_, body) = body_of(history_status_from(&state, &store).await).await;
    assert_eq!(body["reading"], true);
}

/// The refusals the card puts into words.
#[tokio::test]
async fn test_card_refusals() {
    let (state, store) = (state(), HistoryStore::mem());
    let said = |(code, body): (u16, Value)| json!({ "status": code, "body": body });
    let signed_out = body_of(backfill_history(&state, &HeaderMap::new(), None, store.clone(), quick()).await).await;
    let headers = signed_in(&state);
    let no_key = body_of(backfill_history(&state, &headers, None, store.clone(), quick()).await).await;
    let no_wallet = body_of(history_status_from(&state_with("[]"), &store).await).await;
    mem(&store, |m| m.unreadable = true);
    let no_database = body_of(history_status_from(&state, &store).await).await;
    let all = json!({ "signed_out": said(signed_out), "no_rpc_key": said(no_key), "no_wallet": said(no_wallet), "no_database": said(no_database) });
    assert_eq!(["signed_out", "no_rpc_key", "no_wallet", "no_database"].map(|k| all[k]["status"].as_u64().unwrap()), [401, 503, 409, 503]);
    assert_pinned("refusals", all);
}
