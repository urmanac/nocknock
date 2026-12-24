//! The transaction inventory (#56): the index's parser, one row, what the rows prove, the
//! read through a local JSON-RPC server, the routes, and the SQL.
//!
//! Fixtures:
//!   - testdata/history/real_nonces_1256_1271.json: REAL. The 16 consecutive transactions
//!     the wallet sent with those nonces, receipts and transactions as the node answered,
//!     and the wallet's balance before and after each block. One failed; two share a block.
//!   - testdata/fills/alchemy_getAssetTransfers_nock_in.json: REAL. One page of the index.
//!   - The index's pages here are ASSEMBLED (`Chain::entries`): no test has the operator's
//!     key, so they are built from the real receipts in the shape Alchemy documents and the
//!     page above shows. Transactions made with `altered` are real ones with the named
//!     fields changed; no such transaction exists.
use super::*;
use crate::history::*;
use crate::history_store::*;
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};
use std::time::Duration;

const WALLET: &str = "0xee114cc97ec5adeb34ba5645e315b497d8487a45";
const FAILED: i64 = 1261;
const FIRST_BLOCK: i64 = 63_626_575;
const LAST_BLOCK: i64 = 63_654_115;
/// The node's finalized block in these tests.
const PINNED: i64 = 63_700_000;
/// Two real unwraps: what WETH paid the wallet in nonces 1258 and 1263.
const UNWRAPPED: i128 = 122_390_630_255_558_623 + 123_410_995_389_052_535;

fn load(name: &str) -> Value {
    let path = format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap()
}

fn real() -> Value {
    load("history/real_nonces_1256_1271.json")
}

fn num(v: &Value, key: &str) -> i64 {
    crate::records::hex_field(v, key).unwrap_or_else(|| panic!("{key} in {v}"))
}

/// (transaction, receipt) of the real window, by nonce.
fn real_txs() -> Vec<(Value, Value)> {
    real()["transactions"].as_array().unwrap().iter().map(|t| (t["tx"].clone(), t["receipt"].clone())).collect()
}

fn real_tx(nonce: i64) -> (Value, Value) {
    real_txs().into_iter().find(|(t, _)| num(t, "nonce") == nonce).unwrap()
}

fn hash_of(nonce: i64) -> String {
    real_tx(nonce).0["hash"].as_str().unwrap().to_string()
}

fn wei_at(block: i64) -> u128 {
    // The balance recorded at the last block at or before this one.
    let all = real()["balances"].as_object().unwrap().iter().map(|(b, v)| (b.parse::<i64>().unwrap(), v.as_str().unwrap().to_string())).collect::<std::collections::BTreeMap<_, _>>();
    let v = all.range(..=block).next_back().map_or_else(|| all.values().next().unwrap().clone(), |(_, v)| v.clone());
    u128::from_str_radix(v.trim_start_matches("0x"), 16).unwrap()
}

/// A real transaction with its hash, block and sender changed: ALTERED, it is not on Base.
fn altered(from: &(Value, Value), hash_digit: char, block: i64, sender: &str) -> (Value, Value) {
    let (mut tx, mut receipt) = from.clone();
    let hash = format!("0x{}", hash_digit.to_string().repeat(64));
    for v in [&mut tx, &mut receipt] {
        v["blockNumber"] = json!(format!("0x{block:x}"));
        v["from"] = json!(sender);
    }
    tx["hash"] = json!(hash);
    receipt["transactionHash"] = json!(hash);
    let at = format!("0x{:x}", time_of(block));
    tx["blockTimestamp"] = json!(at);
    for l in receipt["logs"].as_array_mut().unwrap() {
        l["blockTimestamp"] = json!(at);
    }
    (tx, receipt)
}

const STRANGER: &str = "0x00000000000000000000000000000000000000aa";
const UNKNOWN_TOKEN: &str = "0x00000000000000000000000000000000000000bb";

/// An unknown token sent to the wallet by a stranger: ALTERED from the real approval of
/// nonce 1264, whose one log becomes a Transfer.
fn unsolicited(block: i64) -> (Value, Value) {
    let (tx, mut receipt) = altered(&real_tx(1264), 'c', block, STRANGER);
    receipt["logs"][0]["address"] = json!(UNKNOWN_TOKEN);
    receipt["logs"][0]["topics"] = json!([TRANSFER_EVENT_TOPIC, addr_topic(STRANGER), addr_topic(WALLET)]);
    (tx, receipt)
}

fn addr_topic(a: &str) -> String {
    format!("0x{:0>64}", a.trim_start_matches("0x"))
}

/// Block times for headers: ASSEMBLED between two real points and Base's first block.
fn time_of(block: i64) -> i64 {
    let (genesis, at) = (1_686_789_347f64, 1_795_915_690f64);
    if block <= FIRST_BLOCK {
        (genesis + (at - genesis) * block as f64 / FIRST_BLOCK as f64) as i64
    } else {
        at as i64 + (block - FIRST_BLOCK) / 5
    }
}

// ---------------- A local node ----------------

/// What the test node does wrong.
#[derive(Default, Clone)]
struct Faults {
    /// HTTP 429 to every request after this many.
    limit_after: Option<usize>,
    /// Categories refused, as a node that does not serve them refuses.
    refused: Vec<String>,
    /// Hashes whose receipt is null.
    no_receipt: HashSet<String>,
    /// Hashes whose receipt names the block after the one the index names.
    moved: HashSet<String>,
    /// Hashes the index does not list.
    unlisted: HashSet<String>,
    /// The account's count rises by one here, by no transaction.
    phantom_nonce_at: Option<i64>,
    /// Methods refused.
    no_method: Vec<String>,
    delay: Duration,
}

struct Chain {
    txs: Vec<(Value, Value)>,
    page: usize,
    pinned: i64,
    faults: Faults,
    asked: Vec<(String, Value)>,
}

type SharedChain = Arc<std::sync::Mutex<Chain>>;

impl Chain {
    /// The index's entries for one query, in Alchemy's documented shape. ASSEMBLED from the
    /// receipts: a call is `external`, a Transfer log `erc20` or `erc721`, and a WETH
    /// Withdrawal the wallet called for is the `internal` payment it caused. Failed
    /// transactions are left out: whether the real index lists them is not documented.
    fn entries(&self, direction: &str, category: &str, from: i64, to: i64) -> Vec<Value> {
        let mut out = Vec::new();
        for (tx, r) in &self.txs {
            let (hash, block) = (r["transactionHash"].as_str().unwrap(), num(tx, "blockNumber"));
            if block < from || block > to || r["status"] != "0x1" || self.faults.unlisted.contains(hash) {
                continue;
            }
            let mut add = |id: String, a: Value, b: Value, value: &str, contract: Value, token_id: Value| {
                let e = json!({
                    "blockNum": format!("0x{block:x}"), "uniqueId": format!("{hash}:{id}"), "hash": hash, "from": a, "to": b, "value": null,
                    "erc721TokenId": null, "erc1155Metadata": null, "tokenId": token_id, "asset": null, "category": category,
                    "rawContract": { "value": value, "address": contract, "decimal": null },
                });
                if e[direction].as_str().is_some_and(|x| x.eq_ignore_ascii_case(WALLET)) {
                    out.push(e);
                }
            };
            if category == "external" {
                add("external".into(), tx["from"].clone(), tx["to"].clone(), tx["value"].as_str().unwrap(), Value::Null, Value::Null);
            }
            for l in r["logs"].as_array().unwrap() {
                let t: Vec<&str> = l["topics"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
                let side = |i: usize| json!(format!("0x{}", &t[i][26..]));
                let (id, data) = (num(l, "logIndex"), l["data"].as_str().unwrap());
                match (category, t[0] == TRANSFER_EVENT_TOPIC, t.len()) {
                    ("erc20", true, 3) => add(format!("log:{id}"), side(1), side(2), data, l["address"].clone(), Value::Null),
                    ("erc721", true, 4) => add(format!("log:{id}"), side(1), side(2), data, l["address"].clone(), json!(t[3])),
                    ("internal", false, 2) if t[0].starts_with("0x7fcf532c") => {
                        add("internal:0".into(), l["address"].clone(), json!(WALLET), &format!("0x{}", data[2..].trim_start_matches('0')), Value::Null, Value::Null)
                    }
                    _ => {}
                }
            }
        }
        out.sort_by_key(|e| num(e, "blockNum"));
        out
    }

    fn answer(&self, method: &str, p: &Value) -> Value {
        let block_arg = |v: &Value| v.as_str().and_then(|h| i64::from_str_radix(h.trim_start_matches("0x"), 16).ok());
        let find = |h: &Value| self.txs.iter().find(|(t, _)| t["hash"] == *h);
        if self.faults.no_method.iter().any(|m| m == method) {
            return json!({ "error": { "code": -32600, "message": format!("{method} is not available on your plan at http://node.invalid/v2/SECRETKEY123") } });
        }
        let result = match method {
            "eth_getBlockByNumber" => {
                let b = if p[0] == "finalized" { self.pinned } else { block_arg(&p[0]).unwrap() };
                let mut h = json!({ "number": format!("0x{b:x}"), "hash": format!("0x{b:064x}"), "timestamp": format!("0x{:x}", time_of(b)) });
                if p[1] == true {
                    h["transactions"] = self.txs.iter().filter(|(t, _)| num(t, "blockNumber") == b).map(|(t, _)| t.clone()).collect();
                }
                h
            }
            "eth_getTransactionCount" => {
                let b = block_arg(&p[1]).unwrap();
                let sent = self.txs.iter().filter(|(t, _)| t["from"] == WALLET && num(t, "blockNumber") <= b && num(t, "nonce") >= 1256).count() as i64;
                json!(format!("0x{:x}", 1256 + sent + i64::from(self.faults.phantom_nonce_at.is_some_and(|at| b >= at))))
            }
            "eth_getBalance" => json!(format!("0x{:x}", wei_at(block_arg(&p[1]).unwrap()))),
            "eth_getTransactionByHash" => find(&p[0]).map_or(Value::Null, |(t, _)| t.clone()),
            "eth_getTransactionReceipt" => match find(&p[0]) {
                Some((_, r)) if !self.faults.no_receipt.contains(p[0].as_str().unwrap()) => {
                    let mut r = r.clone();
                    if self.faults.moved.contains(p[0].as_str().unwrap()) {
                        r["blockNumber"] = json!(format!("0x{:x}", num(&r, "blockNumber") + 1));
                    }
                    r
                }
                _ => Value::Null,
            },
            "alchemy_getAssetTransfers" => {
                let q = &p[0];
                assert_eq!((&q["excludeZeroValue"], &q["order"]), (&json!(false), &json!("asc")));
                let category = q["category"][0].as_str().unwrap();
                if self.faults.refused.iter().any(|c| c == category) {
                    return json!({ "error": { "code": -32602, "message": format!("category {category} is not supported on this network") } });
                }
                let direction = if q.get("toAddress").is_some() { "to" } else { "from" };
                let all = self.entries(direction, category, block_arg(&q["fromBlock"]).unwrap(), block_arg(&q["toBlock"]).unwrap());
                let at: usize = q.get("pageKey").map_or(0, |k| k.as_str().unwrap().parse().unwrap());
                let mut r = json!({ "transfers": all.iter().skip(at).take(self.page).collect::<Vec<_>>() });
                if at + self.page < all.len() {
                    r["pageKey"] = json!((at + self.page).to_string());
                }
                r
            }
            other => panic!("the read asked for {other}"),
        };
        json!({ "result": result })
    }
}

async fn node(txs: Vec<(Value, Value)>, faults: Faults) -> (String, SharedChain) {
    let chain: SharedChain = Arc::new(std::sync::Mutex::new(Chain { txs, page: 1000, pinned: PINNED, faults, asked: Vec::new() }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v2/SECRETKEY123", listener.local_addr().unwrap());
    let shared = chain.clone();
    let handler = move |Json(req): Json<Value>| {
        let chain = shared.clone();
        async move {
            let (answer, delay) = {
                let mut c = chain.lock().unwrap();
                let method = req["method"].as_str().unwrap().to_string();
                c.asked.push((method.clone(), req["params"].clone()));
                let limited = c.faults.limit_after.is_some_and(|n| c.asked.len() > n);
                (if limited { None } else { Some(c.answer(&method, &req["params"])) }, c.faults.delay)
            };
            tokio::time::sleep(delay).await;
            match answer {
                None => (StatusCode::TOO_MANY_REQUESTS, Json(json!({ "error": { "code": 429, "message": "compute units per second capacity exceeded" } }))),
                Some(mut a) => {
                    a["jsonrpc"] = json!("2.0");
                    (StatusCode::OK, Json(a))
                }
            }
        }
    };
    tokio::spawn(async move {
        let _ = axum::serve(listener, axum::Router::new().route("/v2/:key", axum::routing::post(handler))).await;
    });
    (url, chain)
}

fn quick() -> HistoryBudgets {
    HistoryBudgets { pace: Duration::ZERO, ..Default::default() }
}

/// An empty store that takes the nonces below the fixture's as accounted for in the
/// chain's first year. The wallet did send them; they are not in the fixture.
async fn store_after_1255() -> HistoryStore {
    let store = HistoryStore::mem();
    store.save_year(WALLET, &the_past()).await.unwrap();
    store
}

fn the_past() -> YearRow {
    YearRow { year: 2023, nonces_without_transaction: (0..1256).map(|n| (n, 0)).collect(), ..Default::default() }
}

async fn tap(url: &str, store: &HistoryStore) -> HistoryRead {
    read_history(&Client::new(), url, store, WALLET, 2026, quick()).await
}

async fn status(store: &HistoryStore) -> Value {
    let scan = store.scan(WALLET).await.unwrap();
    history_status(WALLET, 2026, &store.rows(WALLET).await.unwrap(), &store.years(WALLET).await.unwrap(), &store.cursors(WALLET).await.unwrap(), scan.as_ref())
}

async fn nonces(store: &HistoryStore) -> Vec<i64> {
    store.rows(WALLET).await.unwrap().iter().filter(|r| r.sent_by(WALLET)).map(|r| r.nonce).collect()
}

fn asked(chain: &SharedChain, method: &str) -> usize {
    chain.lock().unwrap().asked.iter().filter(|(m, _)| m == method).count()
}

fn faults(chain: &SharedChain, set: impl FnOnce(&mut Faults)) {
    let mut c = chain.lock().unwrap();
    set(&mut c.faults);
    c.asked.clear();
}

fn row(t: &(Value, Value)) -> TxRow {
    read_row(t.0["hash"].as_str().unwrap(), None, PINNED, &t.1, &t.0, None).unwrap()
}

// ---------------- One transaction ----------------

#[test]
fn test_the_fee_of_a_real_failed_transaction_is_what_left_the_wallet() {
    let r = row(&real_tx(FAILED));
    assert!(!r.succeeded);
    assert_eq!((r.gas_used, r.gas_price_wei, r.l1_fee_wei), (854_010, 9_000_000, Some(1_010_011_675)));
    // 854,010 × 9,000,000 + 1,010,011,675
    assert_eq!(r.fee_wei(), Some(7_687_100_011_675));
    assert_eq!(wei_at(r.block - 1) - wei_at(r.block), 7_687_100_011_675, "the wallet's real balance over that block");
    // A receipt without logs states no time; the transaction does.
    assert_eq!((r.time_source.as_str(), r.at.to_rfc3339().as_str()), ("transaction", "2026-11-29T01:33:46+00:00"));
}

#[test]
fn test_every_real_block_moved_the_balance_by_what_its_transactions_say() {
    let (url_free, mut by_block) = (Chain { txs: real_txs(), page: 1000, pinned: PINNED, faults: Faults::default(), asked: vec![] }, std::collections::BTreeMap::new());
    let internal = url_free.entries("to", "internal", 0, PINNED);
    for t in real_txs() {
        let mut r = row(&t);
        r.absorb(&internal.iter().filter(|e| e["hash"] == json!(r.tx_hash)).cloned().collect::<Vec<_>>());
        *by_block.entry(r.block).or_insert(0i128) += r.eth_change_wei(WALLET).unwrap();
    }
    assert_eq!(by_block.len(), 15, "16 transactions, two of them in one block");
    for (block, change) in by_block {
        assert_eq!(wei_at(block) as i128 - wei_at(block - 1) as i128, change, "block {block}");
    }
}

#[test]
fn test_an_unknown_fee_is_unknown_and_a_deposit_pays_none() {
    let (tx, mut receipt) = real_tx(1264);
    receipt.as_object_mut().unwrap().remove("l1Fee");
    let r = row(&(tx.clone(), receipt.clone()));
    assert_eq!((r.fee_wei(), r.eth_change_wei(WALLET)), (None, None));
    assert_eq!(listed_row(&r, WALLET, None)["fee"]["note"], "the receipt states no L1 fee");
    receipt["type"] = json!("0x7e");
    receipt["effectiveGasPrice"] = json!("0x0");
    assert_eq!(row(&(tx.clone(), receipt)).fee_wei(), Some(0));
    let mut receipt = real_tx(1264).1;
    receipt["operatorFeeScalar"] = json!("0x0");
    assert!(row(&(tx.clone(), receipt.clone())).fee_wei().is_some());
    receipt["operatorFeeConstant"] = json!("0x5");
    let r = row(&(tx, receipt));
    assert_eq!(r.fee_wei(), None);
    assert_eq!(listed_row(&r, WALLET, None)["fee"]["note"], "the receipt states an operator fee, which is not computed here");
}

#[test]
fn test_answers_that_disagree_make_no_row() {
    let (tx, receipt) = real_tx(1256);
    let hash = hash_of(1256);
    let why = |index: Option<i64>, pinned: i64, r: &Value, t: &Value| match read_row(&hash, index, pinned, r, t, None) {
        Err(NotStorable::Because(w)) => w,
        other => panic!("{other:?}"),
    };
    assert_eq!(why(None, PINNED, &Value::Null, &tx), "the node has no receipt for it");
    assert_eq!(why(None, PINNED, &receipt, &Value::Null), "the node has the receipt and not the transaction");
    assert_eq!(why(None, PINNED, &real_tx(1257).1, &tx), "the node answered with another transaction");
    assert_eq!(why(Some(FIRST_BLOCK - 7), PINNED, &receipt, &tx), "the index lists it in block 63626568 and its receipt names block 63626575");
    assert_eq!(why(None, FIRST_BLOCK - 1, &receipt, &tx), "its receipt names block 63626575, above the finalized block 63626574 this read is pinned to");
    let mut other = tx.clone();
    other["blockHash"] = json!(format!("0x{}", "1".repeat(64)));
    assert_eq!(why(None, PINNED, &receipt, &other), "the receipt and the transaction name different blocks");
    let mut removed = receipt.clone();
    removed["logs"][0]["removed"] = json!(true);
    assert_eq!(why(None, PINNED, &removed, &tx), "the receipt's logs were removed by a chain reorganisation");
    let mut no_status = receipt;
    no_status["status"] = Value::Null;
    assert_eq!(why(None, PINNED, &no_status, &tx), "the receipt's status cannot be read");
    // No log and no transaction time: the header is asked for, never the clock.
    let (mut tx, receipt) = real_tx(FAILED);
    tx.as_object_mut().unwrap().remove("blockTimestamp");
    let h = hash_of(FAILED);
    assert!(matches!(read_row(&h, None, PINNED, &receipt, &tx, None), Err(NotStorable::NeedsHeader { block: 63_628_253, .. })));
    assert_eq!(read_row(&h, None, PINNED, &receipt, &tx, Utc.timestamp_opt(5, 0).single()).unwrap().time_source, "header");
}

// ---------------- The index's page ----------------

#[test]
fn test_a_page_that_is_not_what_was_asked_for_is_an_error() {
    let page = |entries: Vec<Value>| json!({ "transfers": entries });
    let chain = Chain { txs: real_txs(), page: 1000, pinned: PINNED, faults: Faults::default(), asked: vec![] };
    let good = chain.entries("from", "external", 0, PINNED);
    assert_eq!(good.len(), 15, "the failed one is not listed");
    let parse = |v: &Value| parse_index_page(v, WALLET, "from", "external", (0, PINNED));
    let (entries, key) = parse(&page(good.clone())).unwrap();
    assert_eq!((entries.len(), key), (15, None));
    assert_eq!(parse(&json!({ "transfers": [], "pageKey": "" })).unwrap(), (vec![], None));
    assert_eq!(parse(&json!({ "transfers": [], "pageKey": "k" })).unwrap().1.as_deref(), Some("k"));
    let broken = |change: &dyn Fn(&mut Vec<Value>)| {
        let mut e = good.clone();
        change(&mut e);
        parse(&page(e)).unwrap_err()
    };
    assert_eq!(parse(&json!({})).unwrap_err(), "the index's answer has no transfers array");
    assert_eq!(broken(&|e| e.reverse()), "transfer 1 is out of order or outside the blocks asked for");
    assert_eq!(broken(&|e| e[2]["hash"] = Value::Null), "transfer 2 has no transaction hash");
    assert_eq!(broken(&|e| e[2]["blockNum"] = Value::Null), "transfer 2 has no block number");
    assert_eq!(broken(&|e| e[2]["category"] = json!("erc20")), "transfer 2 is not of the category asked for (external)");
    assert_eq!(broken(&|e| e[2]["from"] = json!(STRANGER)), "transfer 2 is not from the wallet");
    // A contract created by the wallet has no `to`.
    let mut created = good.clone();
    created[0]["to"] = Value::Null;
    assert!(parse(&page(created)).is_ok());
}

#[test]
fn test_the_real_page_of_the_index_parses() {
    // Recorded newest first, for NOCK sent to the wallet; turned round, as it is asked for here.
    let mut result = load("fills/alchemy_getAssetTransfers_nock_in.json")["result"].clone();
    result["transfers"].as_array_mut().unwrap().reverse();
    let n = result["transfers"].as_array().unwrap().len();
    let (entries, _) = parse_index_page(&result, WALLET, "to", "erc20", (0, PINNED)).unwrap();
    assert_eq!(entries.len(), n);
    assert!(entries.iter().all(|e| entry_key(&e.entry).contains(":log:")));
}

#[test]
fn test_the_request_asks_for_every_token_and_for_calls_that_move_nothing() {
    let p = index_params(WALLET, "from", "external", 16, 255, Some("k"));
    assert_eq!(
        p,
        json!([{ "fromBlock": "0x10", "toBlock": "0xff", "category": ["external"], "withMetadata": false, "excludeZeroValue": false,
                 "order": "asc", "maxCount": "0x3e8", "fromAddress": WALLET, "pageKey": "k" }])
    );
    let p = index_params(WALLET, "to", "erc20", 16, 255, None);
    assert!(p[0].get("contractAddresses").is_none() && p[0].get("fromAddress").is_none() && p[0].get("pageKey").is_none());
}

#[test]
fn test_missing_nonces_are_named_as_ranges() {
    let held: BTreeSet<i64> = [0, 3, 4, 9].into();
    let missing = missing_nonces(0, 11, &held, &[(7, 100)]);
    assert_eq!(missing, vec![1, 2, 5, 6, 8, 10]);
    assert_eq!(as_ranges(&missing), vec![(1, 2), (5, 6), (8, 8), (10, 10)]);
    assert_eq!(as_ranges(&[]), vec![]);
}

// ---------------- The read ----------------

#[tokio::test]
async fn test_one_tap_stores_the_window_and_proves_it() {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 16, stopped: None });
    assert_eq!(nonces(&store).await, (1256..=1271).collect::<Vec<_>>());
    let s = status(&store).await;
    assert_eq!((&s["status"], &s["pinned_block"], &s["last_error"]), (&json!("read"), &json!(PINNED), &Value::Null));
    // 2026 first, then back to the chain's first block.
    assert_eq!(s["years"].as_array().unwrap().iter().map(|y| y["year"].as_i64().unwrap()).collect::<Vec<_>>(), vec![2026, 2025, 2024, 2023]);
    assert_eq!((&s["reaches_the_first_block"], &s["years"][3]["first_block"]), (&json!(true), &json!(0)));
    let y = &s["years"][0];
    assert_eq!((&y["transactions"], &y["failed"], &y["swept"], &y["open"]), (&json!(16), &json!(1), &json!(true), &json!(true)));
    assert_eq!(y["covered"]["to_block"], PINNED);
    assert_eq!(y["nonces"]["text"], "Every nonce from 1256 to 1271 is accounted for: no transaction the wallet sent is missing.");
    assert_eq!(y["eth"]["unexplained_wei"], "0", "real balances, against the stored transactions");
    // The failed one was not in the index: its nonce was missed, and led to it.
    assert_eq!(y["not_listed_by_the_index"], 1);
    let rows = store.rows(WALLET).await.unwrap();
    let failed = rows.iter().find(|r| !r.succeeded).unwrap();
    assert_eq!((failed.nonce, failed.found_by.as_str()), (FAILED, "nonce_walk"));
    // The bisection ran between the neighbours' blocks (264 apart), not over the year.
    assert!(asked(&chain, "eth_getTransactionCount") < 25, "{}", asked(&chain, "eth_getTransactionCount"));
    // The year's edges are exact.
    let years = store.years(WALLET).await.unwrap();
    for y in years.iter().filter(|y| y.first_block > 0) {
        let start = Utc.with_ymd_and_hms(y.year, 1, 1, 0, 0, 0).unwrap().timestamp();
        assert!(time_of(y.first_block) >= start && time_of(y.first_block - 1) < start, "{}", y.year);
    }

    // The next tap reads what is new: the header, and nothing else while the block stands.
    faults(&chain, |_| {});
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    assert_eq!(chain.lock().unwrap().asked.len(), 1);
    // A later block: ten queries and the two edge reads.
    chain.lock().unwrap().pinned = PINNED + 10;
    tap(&url, &store).await;
    assert_eq!(chain.lock().unwrap().asked.len(), 1 + 1 + 10 + 2);
}

#[tokio::test]
async fn test_a_hash_in_several_queries_is_one_row_with_every_entry() {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    let rows = store.rows(WALLET).await.unwrap();
    // Nonce 1258 withdrew liquidity and unwrapped it: a call, tokens and ETH.
    let r = rows.iter().find(|r| r.nonce == 1258).unwrap();
    let kinds: BTreeSet<&str> = r.index_transfers.iter().map(|e| e["category"].as_str().unwrap()).collect();
    assert!(kinds.contains("external") && kinds.contains("internal"), "{kinds:?}");
    let keys: BTreeSet<String> = r.index_transfers.iter().map(entry_key).collect();
    assert_eq!(keys.len(), r.index_transfers.len());
    assert_eq!(asked(&chain, "eth_getTransactionReceipt"), 16, "each receipt once");
}

#[tokio::test]
async fn test_pages_are_followed_and_a_short_read_stops_below_its_last_block() {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    chain.lock().unwrap().page = 4;
    let store = store_after_1255().await;
    assert_eq!(tap(&url, &store).await.stored, 16);
    assert_eq!(status(&store).await["years"][0]["nonces"]["none_missing"], true);

    // One page a query: the cursor stops below the last block it listed, since that block
    // may go on in the next page, and the next taps go on from there. Nonces 1264 and 1265
    // share a block that a page of nine calls cuts in two.
    chain.lock().unwrap().page = 8;
    let store = store_after_1255().await;
    let budgets = HistoryBudgets { pages: 1, overlap_blocks: 0, ..quick() };
    let read = read_history(&Client::new(), &url, &store, WALLET, 2026, budgets).await;
    assert_eq!(read.stopped.as_deref(), Some("2026 has more transfers than one read lists; another tap goes on from here"));
    let cursors = store.cursors(WALLET).await.unwrap();
    let calls = cursors.iter().find(|c| (c.direction.as_str(), c.category.as_str()) == ("from", "external")).unwrap();
    assert_eq!(calls.through, 63_628_874 - 1, "the eighth call listed is nonce 1264; 1265 is in its block");
    assert_eq!(status(&store).await["years"][0]["swept"], false);
    for _ in 0..5 {
        read_history(&Client::new(), &url, &store, WALLET, 2026, budgets).await;
    }
    assert_eq!(nonces(&store).await, (1256..=1271).collect::<Vec<_>>());
    assert_eq!(status(&store).await["years"][0]["swept"], true);
}

#[tokio::test]
async fn test_a_null_receipt_holds_the_cursor_and_nothing_else() {
    let lost = hash_of(1262);
    let (url, chain) = node(real_txs(), Faults { no_receipt: [lost.clone()].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    let read = tap(&url, &store).await;
    assert_eq!((read.stored, read.stopped), (14, None), "all but it and the failed one, which only the nonces tell of");
    let y = status(&store).await["years"][0].clone();
    assert_eq!((&y["backlog"], &y["swept"], &y["nonces"]["read"]), (&json!(1), &json!(false), &json!(false)));
    assert_eq!(y["not_stored"], json!([{ "tx_hash": lost, "block": 63_628_457, "reason": "the node has no receipt for it" }]));
    assert_eq!(y["covered"]["to_block"], 63_628_456);
    // The receipt is there on the next tap.
    faults(&chain, |f| f.no_receipt.clear());
    assert_eq!(tap(&url, &store).await.stored, 2);
    assert_eq!(asked(&chain, "eth_getTransactionReceipt"), 2, "what is stored is not read again");
    let y = status(&store).await["years"][0].clone();
    assert_eq!((&y["backlog"], &y["swept"], &y["nonces"]["none_missing"]), (&json!(0), &json!(true), &json!(true)));
    assert_eq!(y["not_stored"], json!([]));
}

#[tokio::test]
async fn test_a_receipt_in_another_block_than_the_index_names_is_not_stored() {
    let moved = hash_of(1266);
    let (url, chain) = node(real_txs(), Faults { moved: [moved.clone()].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    assert!(!nonces(&store).await.contains(&1266));
    let y = status(&store).await["years"][0].clone();
    assert_eq!(y["not_stored"][0]["reason"], "the index lists it in block 63629554 and its receipt names block 63629555");
    faults(&chain, |f| f.moved.clear());
    tap(&url, &store).await;
    assert_eq!(status(&store).await["years"][0]["nonces"]["none_missing"], true);
}

#[tokio::test]
async fn test_a_rate_limit_stops_the_read_and_keeps_the_oldest() {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    // Up to the tenth query nothing is stored; count those requests on a clean run.
    let budgets = HistoryBudgets { at_once: 1, ..quick() };
    read_history(&Client::new(), &url, &store, WALLET, 2026, budgets).await;
    let before = chain.lock().unwrap().asked.iter().position(|(m, _)| m == "eth_getTransactionReceipt").unwrap();
    // Six transactions of two requests, then 429 on the seventh's second.
    faults(&chain, |f| f.limit_after = Some(before + 13));
    let store = store_after_1255().await;
    let read = read_history(&Client::new(), &url, &store, WALLET, 2026, budgets).await;
    assert_eq!(read, HistoryRead { stored: 6, stopped: Some("the node limited the read (HTTP 429) after 6 transactions were stored".to_string()) });
    assert_eq!(chain.lock().unwrap().asked.len(), before + 14, "it is not asked again");
    // Oldest first; 1261 failed and is not listed.
    assert_eq!(nonces(&store).await, vec![1256, 1257, 1258, 1259, 1260, 1262]);
    let s = status(&store).await;
    assert_eq!(s["last_error"], json!(read.stopped));
    assert_eq!((&s["years"][0]["backlog"], &s["years"][0]["swept"]), (&json!(9), &json!(false)));
    assert_eq!(s["years"][0]["covered"]["to_block"], 63_628_683, "below nonce 1263, the first not stored");
    faults(&chain, |f| f.limit_after = None);
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 10, stopped: None });
    assert_eq!(status(&store).await["years"][0]["nonces"]["none_missing"], true);
}

#[tokio::test]
async fn test_nonces_the_index_left_out_are_walked_to_or_named() {
    // Unlisted: one of the two that share a block, and one whose receipt the node lacks.
    let gone = hash_of(1267);
    let left_out: HashSet<String> = [hash_of(1264), gone.clone()].into();
    let (url, chain) = node(real_txs(), Faults { unlisted: left_out, no_receipt: [gone.clone()].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    let held = nonces(&store).await;
    assert!(held.contains(&1264) && !held.contains(&1267));
    let y = status(&store).await["years"][0].clone();
    assert_eq!((&y["nonces"]["missing"], &y["nonces"]["none_missing"]), (&json!([{ "from": 1267, "to": 1267 }]), &json!(false)));
    assert_eq!(y["nonces"]["text"], "1 transactions the wallet sent are missing: nonces 1267.");
    assert_eq!(y["last_error"], format!("{gone} (nonce 1267): the node has no receipt for it"));
    assert_ne!(y["eth"]["unexplained_wei"], "0", "its fee left the wallet");
    // The node refuses the count: the inventory stands, unproved.
    faults(&chain, |f| f.no_method = vec!["eth_getTransactionCount".to_string()]);
    chain.lock().unwrap().pinned += 1;
    assert_eq!(tap(&url, &store).await.stopped, None);
    let error = status(&store).await["years"][0]["last_error"].as_str().unwrap().to_string();
    assert!(error.contains("not available on your plan") && !error.contains("SECRETKEY"), "{error}");
}

#[tokio::test]
async fn test_a_nonce_no_transaction_used_is_stated_and_not_looked_for_again() {
    // The count rises by one in a block with no transaction of the wallet, as an EIP-7702
    // authorization sent by another makes it. The nonces after it are then one short.
    let mut txs = real_txs();
    let at = 63_640_000;
    for (t, _) in txs.iter_mut().filter(|(t, _)| num(t, "nonce") >= 1270) {
        t["nonce"] = json!(format!("0x{:x}", num(t, "nonce") + 1)); // ALTERED
    }
    let (url, chain) = node(txs, Faults { phantom_nonce_at: Some(at), ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    let y = status(&store).await["years"][0].clone();
    assert_eq!(y["nonces"]["used_by_no_transaction"], json!([{ "nonce": 1270, "block": at }]));
    assert_eq!((&y["nonces"]["none_missing"], &y["nonces"]["expected"], &y["nonces"]["held"]), (&json!(true), &json!(17), &json!(16)));
    faults(&chain, |_| {});
    tap(&url, &store).await;
    assert_eq!(chain.lock().unwrap().asked.len(), 1);
}

#[tokio::test]
async fn test_a_category_the_node_refuses_is_said_and_shows_in_the_balance() {
    let (url, _) = node(real_txs(), Faults { refused: vec!["internal".to_string()], ..Default::default() }).await;
    let store = store_after_1255().await;
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 16, stopped: None });
    let y = status(&store).await["years"][0].clone();
    let internal = y["cursors"].as_array().unwrap().iter().find(|c| c["category"] == "internal" && c["direction"] == "to").unwrap().clone();
    assert_eq!(internal["last_error"], "the RPC answered with error -32602: category internal is not supported on this network");
    assert_eq!((&internal["finished"], &y["swept"]), (&json!(false), &json!(false)));
    assert_eq!(y["nonces"]["none_missing"], true, "the calls are all there");
    // To the wei, the two real unwraps nobody listed.
    assert_eq!(y["eth"]["unexplained_wei"], UNWRAPPED.to_string());
}

#[tokio::test]
async fn test_what_a_stranger_sent_is_kept_and_marked() {
    let mut txs = real_txs();
    txs.push(unsolicited(63_640_000));
    let (url, _) = node(txs, Faults::default()).await;
    let store = store_after_1255().await;
    assert_eq!(tap(&url, &store).await.stored, 17);
    let s = status(&store).await;
    assert_eq!((&s["years"][0]["not_sent_by_the_wallet"], &s["years"][0]["sent_by_the_wallet"]), (&json!(1), &json!(16)));
    // The stranger's fee and nonce are the stranger's.
    assert_eq!((&s["years"][0]["eth"]["unexplained_wei"], &s["years"][0]["nonces"]["none_missing"]), (&json!("0"), &json!(true)));
    let rows = store.rows(WALLET).await.unwrap();
    let r = rows.iter().find(|r| !r.sent_by(WALLET)).unwrap();
    let l = listed_row(r, WALLET, None);
    assert_eq!((&l["mark"], &l["sent_by_the_wallet"], &l["fee"]["paid_by_the_wallet"]), (&json!("incoming_not_sent_by_the_wallet"), &json!(false), &json!(false)));
    assert_eq!((&l["index_transfers"][0]["direction"], &l["index_transfers"][0]["entry"]["rawContract"]["address"]), (&json!("in"), &json!(UNKNOWN_TOKEN)));
    assert_eq!(listed_row(rows.iter().find(|r| r.sent_by(WALLET)).unwrap(), WALLET, None)["mark"], Value::Null);
}

#[tokio::test]
async fn test_a_transfer_the_index_lists_late_is_caught_and_counted() {
    let mut txs = real_txs();
    txs.push(unsolicited(63_640_000));
    let late = txs[16].0["hash"].as_str().unwrap().to_string();
    let (url, chain) = node(txs, Faults { unlisted: [late].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    assert_eq!(tap(&url, &store).await.stored, 16);
    assert_eq!(status(&store).await["years"][0]["swept"], true, "nothing on the chain says that it is missing");
    faults(&chain, |f| f.unlisted.clear());
    chain.lock().unwrap().pinned += 100;
    assert_eq!(tap(&url, &store).await.stored, 1);
    let y = status(&store).await["years"][0].clone();
    let late: i64 = y["cursors"].as_array().unwrap().iter().map(|c| c["listed_late"].as_i64().unwrap()).sum();
    assert_eq!(late, 1);
}

#[tokio::test]
async fn test_2026_is_stored_before_an_earlier_year() {
    let mut txs = real_txs();
    let old = 45_000_000;
    assert_eq!(chrono::Datelike::year(&Utc.timestamp_opt(time_of(old), 0).unwrap()), 2025);
    txs.push(unsolicited(old));
    let (url, _) = node(txs, Faults::default()).await;
    let store = store_after_1255().await;
    let budgets = HistoryBudgets { transactions: 15, ..quick() };
    let read = read_history(&Client::new(), &url, &store, WALLET, 2026, budgets).await;
    assert_eq!(read.stopped.as_deref(), Some("the read stored its 15 transactions; another tap goes on from here"));
    assert!(store.rows(WALLET).await.unwrap().iter().all(|r| r.sent_by(WALLET)), "2026's, though the other is older");
    tap(&url, &store).await;
    let s = status(&store).await;
    assert_eq!((&s["transactions"], &s["years"][1]["year"], &s["years"][1]["transactions"]), (&json!(17), &json!(2025), &json!(1)));
    assert_eq!(s["years"][1]["nonces"]["text"], "The wallet sent nothing in these blocks.");
    assert_eq!(s["earliest_transaction"]["block"], old);
}

#[tokio::test]
async fn test_an_earlier_year_that_was_held_up_is_gone_back_to() {
    // The first tap reaches the chain's first year; 2025 waits for one receipt.
    let mut txs = real_txs();
    let old = unsolicited(45_000_000);
    let hash = old.0["hash"].as_str().unwrap().to_string();
    txs.push(old);
    let (url, chain) = node(txs, Faults { no_receipt: [hash].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 16, stopped: None });
    let s = status(&store).await;
    assert_eq!((&s["reaches_the_first_block"], &s["years"][1]["swept"], &s["years"][3]["swept"]), (&json!(true), &json!(false), &json!(true)));
    faults(&chain, |f| f.no_receipt.clear());
    assert_eq!(tap(&url, &store).await.stored, 1);
    assert_eq!(status(&store).await["years"][1]["swept"], true);
}

#[tokio::test]
async fn test_a_hash_the_database_held_and_the_index_did_not_list_is_read_and_named() {
    let mut txs = real_txs();
    let (known, foreign) = (unsolicited(63_640_000), altered(&real_tx(1259), 'd', 63_641_000, STRANGER));
    let mut foreign = foreign;
    foreign.1["logs"] = json!([]);
    let hashes = [&known, &foreign].map(|t| t.0["hash"].as_str().unwrap().to_string());
    txs.extend([known, foreign]);
    let (url, _) = node(txs, Faults { unlisted: hashes.clone().into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    if let HistoryStore::Mem(m) = &store {
        m.lock().unwrap().known = hashes.to_vec();
        m.lock().unwrap().known.push("0xnot-a-hash".to_string());
    }
    assert_eq!(tap(&url, &store).await.stored, 17, "the one that never names the wallet is not its transaction");
    assert_eq!(status(&store).await["known_hashes_the_index_missed"], json!([hashes[0]]));
}

#[tokio::test]
async fn test_a_dead_node_a_dead_database_and_a_year_to_come_are_said() {
    let store = store_after_1255().await;
    let read = read_history(&Client::new(), "http://127.0.0.1:1/v2/SECRETKEY123", &store, WALLET, 2026, quick()).await;
    assert_eq!(read, HistoryRead { stored: 0, stopped: Some("the connection to the node failed".to_string()) });
    assert_eq!(status(&store).await["last_error"], "the connection to the node failed");
    let (url, _) = node(real_txs(), Faults::default()).await;
    let read = read_history(&Client::new(), &url, &store, WALLET, 2031, quick()).await;
    assert_eq!(read.stopped.as_deref(), Some("wallet_history.first_year is 2031 and the chain is in 2026"));
    let store = store_after_1255().await;
    if let HistoryStore::Mem(m) = &store {
        m.lock().unwrap().unreadable = true;
    }
    let read = tap(&url, &store).await;
    assert_eq!(read.stopped.as_deref(), Some("the database did not take or give a row, so the read stopped"));
}

#[test]
fn test_the_endpoint_is_taken_out_of_a_nodes_words() {
    let url = "https://base-mainnet.g.alchemy.com/v2/SECRETKEY123";
    assert_eq!(without_endpoint("refused at https://base-mainnet.g.alchemy.com/v2/SECRETKEY123/x", url), "refused at [endpoint]/x");
    assert_eq!(without_endpoint("key SECRETKEY123 is over its limit", url), "key [key] is over its limit");
}

// ---------------- The routes ----------------

const TEST_TOKEN: &str = "wallet-history-test-session";

fn state_with(wallets: &str) -> Arc<AppState> {
    let config: AppConfig = serde_yaml::from_str(&format!("alchemy_api_keys: [\"YOUR_ALCHEMY_API_KEY\"]\ntracked_wallets: {wallets}\n")).unwrap();
    Arc::new(AppState {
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
    })
}

fn signed_in(state: &Arc<AppState>) -> HeaderMap {
    state.presence.restore_session(&hex::encode(Sha256::digest(TEST_TOKEN.as_bytes())), Utc::now(), Utc::now());
    let mut headers = HeaderMap::new();
    headers.insert(axum::http::header::AUTHORIZATION, format!("Bearer {TEST_TOKEN}").parse().unwrap());
    headers
}

async fn body_of(resp: Response) -> (u16, Value) {
    let status = resp.status().as_u16();
    (status, serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 1 << 22).await.unwrap()).unwrap())
}

#[tokio::test]
async fn test_a_tap_needs_a_session_and_is_answered_while_the_read_runs_on() {
    let (url, chain) = node(real_txs(), Faults { delay: Duration::from_millis(3), ..Default::default() }).await;
    let (state, store) = (state_with(&format!("[\"{WALLET}\"]")), store_after_1255().await);
    let budgets = HistoryBudgets { answer_within: Duration::from_millis(30), ..quick() };
    let (code, body) = body_of(backfill_history(&state, &HeaderMap::new(), Some(&url), store.clone(), budgets).await).await;
    assert_eq!((code, &body["error"]), (401, &json!("SIGN_IN_REQUIRED")));
    assert_eq!(chain.lock().unwrap().asked.len(), 0);
    let headers = signed_in(&state);
    let (code, body) = body_of(backfill_history(&state, &headers, None, store.clone(), budgets).await).await;
    assert_eq!((code, &body["error"]), (503, &json!("NO_RPC_KEY")));

    let (code, body) = body_of(backfill_history(&state, &headers, Some(&url), store.clone(), budgets).await).await;
    assert_eq!((code, &body["read"]["state"], &body["reading"]), (202, &json!("running"), &json!(true)));
    // Another tap starts no second read.
    let (code, body) = body_of(backfill_history(&state, &headers, Some(&url), store.clone(), budgets).await).await;
    assert_eq!((code, &body["read"]["state"]), (202, &json!("running")));
    for _ in 0..400 {
        if !state.history.reading.load(std::sync::atomic::Ordering::SeqCst) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let (code, body) = body_of(history_status_from(&state, &store).await).await;
    assert_eq!((code, &body["reading"], &body["transactions"]), (200, &json!(false), &json!(16)));
    assert_eq!(asked(&chain, "eth_getTransactionReceipt"), 16);
    // Inside the wait: what is stored, and how long to wait.
    let (code, body) = body_of(backfill_history(&state, &headers, Some(&url), store.clone(), budgets).await).await;
    assert_eq!((code, &body["read"]["state"], &body["transactions"]), (200, &json!("cooldown"), &json!(16)));
    assert!((1..=60).contains(&body["read"]["retry_after_seconds"].as_u64().unwrap()));
    // After it: a whole answer in one tap.
    *state.history.not_before.lock().unwrap() = None;
    let (code, body) = body_of(backfill_history(&state, &headers, Some(&url), store, HistoryBudgets { answer_within: Duration::from_secs(20), ..budgets }).await).await;
    assert_eq!((code, &body["read"]), (200, &json!({ "state": "finished", "stored": 0, "stopped": null })));
}

#[tokio::test]
async fn test_the_two_gets_read_the_database_only() {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let (state, store) = (state_with(&format!("[\"{WALLET}\"]")), store_after_1255().await);
    let (_, body) = body_of(history_status_from(&state, &HistoryStore::mem()).await).await;
    assert_eq!((&body["status"], &body["years"], body["not_proved"].as_array().unwrap().len()), (&json!("not_read"), &json!([]), 3));
    tap(&url, &store).await;
    faults(&chain, |_| {});
    // Every page, three at a time; the two of one block fall on either side of an edge.
    let (mut seen, mut after) = (Vec::new(), None::<String>);
    loop {
        let mut q: HashMap<String, String> = [("limit".to_string(), "3".to_string()), ("year".to_string(), "2026".to_string())].into();
        q.extend(after.clone().map(|a| ("after".to_string(), a)));
        let (code, page) = body_of(history_transactions_from(&state, &store, &q).await).await;
        assert_eq!(code, 200);
        seen.extend(page["transactions"].as_array().unwrap().iter().map(|t| t["nonce"].as_i64().unwrap()));
        match page["next"].as_str() {
            Some(n) => after = Some(n.to_string()),
            None => break,
        }
    }
    assert_eq!(seen, (1256..=1271).collect::<Vec<_>>());
    let get = |k: &str, v: &str| {
        let (state, store, q) = (state.clone(), store.clone(), HashMap::from([(k.to_string(), v.to_string())]));
        async move { body_of(history_transactions_from(&state, &store, &q).await).await }
    };
    assert_eq!(get("year", "2025").await.1["transactions"], json!([]));
    let (_, page) = get("include", "receipts").await;
    let failed = page["transactions"].as_array().unwrap().iter().find(|t| t["status"] == "failed").unwrap();
    assert_eq!((&failed["receipt"], &failed["transaction"]), (&real_tx(FAILED).1, &real_tx(FAILED).0));
    assert_eq!(failed["fee"]["total_wei"], "7687100011675");
    for (k, v) in [("yaer", "2026"), ("year", "last"), ("limit", "0"), ("limit", "501"), ("after", "7"), ("include", "all")] {
        let (code, body) = get(k, v).await;
        assert_eq!((code, &body["error"]), (400, &json!("INVALID_PARAMETER")), "{k}={v}");
    }
    assert_eq!(chain.lock().unwrap().asked.len(), 0, "no GET asked the node for anything");
    // No wallet, and no database, are said; neither is an empty history.
    let (code, body) = body_of(history_status_from(&state_with("[]"), &store).await).await;
    assert_eq!((code, &body["error"]), (409, &json!("NO_TRACKED_WALLET")));
    let (code, body) = body_of(history_status_handler(Extension(state)).await).await;
    assert_eq!((code, &body["error"]), (503, &json!("DATABASE_UNREADABLE")));
}

#[tokio::test]
async fn test_the_three_routes_are_served() {
    let state = state_with(&format!("[\"{WALLET}\"]"));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1/history", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, api_router(state)).await;
    });
    let http = Client::new();
    // No database behind this worker: the GETs answer without a session, and say so.
    for path in ["status", "transactions?year=2026"] {
        assert_eq!(http.get(format!("{base}/{path}")).send().await.unwrap().status().as_u16(), 503, "{path}");
    }
    let post = http.post(format!("{base}/backfill"));
    assert_eq!(post.try_clone().unwrap().send().await.unwrap().status().as_u16(), 401);
    assert_eq!(post.header("sec-fetch-site", "cross-site").send().await.unwrap().status().as_u16(), 403);
}

#[test]
fn test_the_first_year_is_the_operators_when_set() {
    let config: AppConfig = serde_yaml::from_str("wallet_history:\n  first_year: 2025\n").unwrap();
    assert_eq!(config.wallet_history.unwrap().first_year, Some(2025));
    let config: AppConfig = serde_yaml::from_str("wallet_history:\n").unwrap();
    assert!(config.wallet_history.is_none());
    // Its paths are not operator writes: a tap does not make the next cycle a full one.
    assert!(!is_operator_write(&axum::http::Method::POST, "/v1/history/backfill"));
}

#[test]
fn test_the_default_limits() {
    let b = HistoryBudgets::default();
    assert_eq!((b.answer_within, b.whole_read), (Duration::from_secs(20), Duration::from_secs(240)));
    assert!(b.answer_within + Duration::from_secs(5) < Duration::from_secs(60), "nginx's default for a request");
}

// ---------------- SQL, against a scratch database ----------------

/// The same read through the real tables, twice, then each query compared with memory's.
#[tokio::test]
#[ignore = "needs NOCKNOCK_SCRATCH_DATABASE_URL (a scratch PostgreSQL; the migrations are applied to it)"]
async fn test_wallet_history_sql_against_a_scratch_database() {
    let url = std::env::var("NOCKNOCK_SCRATCH_DATABASE_URL").expect("NOCKNOCK_SCRATCH_DATABASE_URL is set");
    let db = PgPool::connect(&url).await.expect("scratch database reachable");
    let name: String = sqlx::query("SELECT current_database() AS n").fetch_one(&db).await.unwrap().get("n");
    assert!(name.ends_with("_scratch"), "refusing to run against database {name:?}: its name must end in _scratch");
    sqlx::migrate!("./migrations").run(&db).await.expect("every migration applies");
    const TABLES: [&str; 4] = ["wallet_transactions", "wallet_scan_cursors", "wallet_scan_years", "wallet_scan_state"];
    let cleanup = |db: PgPool| async move {
        for table in TABLES {
            // `table` is one of four literals above, never input.
            sqlx::query(&format!("DELETE FROM {table} WHERE wallet = $1")).bind(WALLET).execute(&db).await.unwrap();
        }
        sqlx::query("DELETE FROM accumulation_candidates WHERE wallet = $1").bind(WALLET).execute(&db).await.unwrap();
    };
    cleanup(db.clone()).await;
    // The later steps' tables came with the same migration.
    for table in ["pool_price_evidence", "parameter_seen"] {
        sqlx::query(&format!("SELECT * FROM {table}")).fetch_all(&db).await.unwrap();
    }

    let mut txs = real_txs();
    txs.push(unsolicited(63_640_000));
    let known = altered(&unsolicited(63_641_000), 'd', 63_641_000, STRANGER);
    let known_hash = known.0["hash"].as_str().unwrap().to_string();
    txs.push(known);
    let (node_url, chain) = node(txs, Faults { unlisted: [known_hash.clone()].into(), no_receipt: [hash_of(1262)].into(), ..Default::default() }).await;
    let (pg, mem) = (HistoryStore::Pg(db.clone()), store_after_1255().await);
    pg.save_year(WALLET, &the_past()).await.unwrap();
    if let HistoryStore::Mem(m) = &mem {
        m.lock().unwrap().known = vec![known_hash.clone()];
    }
    sqlx::query("INSERT INTO accumulation_candidates (wallet, tx_hash, state) VALUES ($1, $2, 'not_a_purchase')").bind(WALLET).bind(&known_hash).execute(&db).await.unwrap();
    assert_eq!(pg.known_hashes(WALLET).await.unwrap(), vec![known_hash.clone()]);

    let without_clock = |mut s: Value| {
        s["last_read_at"] = Value::Null;
        s
    };
    for round in 0..2 {
        // The first round is held by a null receipt; the second ends the sweep.
        for store in [&pg, &mem] {
            tap(&node_url, store).await;
        }
        assert_eq!(pg.rows(WALLET).await.unwrap(), mem.rows(WALLET).await.unwrap(), "round {round}");
        assert_eq!(without_clock(status(&pg).await), without_clock(status(&mem).await), "round {round}");
        faults(&chain, |f| f.no_receipt.clear());
    }
    let s = status(&pg).await;
    assert_eq!((&s["transactions"], &s["years"][0]["nonces"]["none_missing"], &s["years"][0]["eth"]["unexplained_wei"]), (&json!(18), &json!(true), &json!("0")));
    assert_eq!(s["known_hashes_the_index_missed"], json!([known_hash]));

    // Pages, with and without the stored answers.
    let year = |y: i32| (Utc.with_ymd_and_hms(y, 1, 1, 0, 0, 0).unwrap(), Utc.with_ymd_and_hms(y + 1, 1, 1, 0, 0, 0).unwrap());
    for q in [
        PageQuery { limit: 5, raw: true, ..Default::default() },
        PageQuery { limit: 50, between: Some(year(2026)), ..Default::default() },
        PageQuery { limit: 50, between: Some(year(2025)), ..Default::default() },
        PageQuery { limit: 3, after: Some((63_628_874, 0)), ..Default::default() },
    ] {
        assert_eq!(pg.page(WALLET, &q).await.unwrap(), mem.page(WALLET, &q).await.unwrap(), "{q:?}");
    }
    // A row that exists is left as it is; a read that reached no block keeps the last one.
    let (mut again, receipt, tx) = { let t = real_tx(1256); (row(&t), t.1, t.0) };
    again.found_by = "known_hash".to_string();
    pg.insert(WALLET, &again, &receipt, &tx).await.unwrap();
    assert!(pg.rows(WALLET).await.unwrap().iter().all(|r| r.nonce != 1256 || r.found_by == "index"));
    pg.save_scan(WALLET, &ScanRow { pinned_block: None, last_error: Some("x".into()), last_stored: 0, last_read_at: Utc::now() }).await.unwrap();
    assert_eq!(pg.scan(WALLET).await.unwrap().unwrap().pinned_block, Some(PINNED));
    cleanup(db).await;
}
