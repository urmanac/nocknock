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

/// The bodies the dashboard's card is tested on (#232).
#[path = "tests_history_card.rs"]
mod card;

const WALLET: &str = "0xee114cc97ec5adeb34ba5645e315b497d8487a45";
const FAILED: i64 = 1261;
const FIRST_BLOCK: i64 = 63_626_575;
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
    /// Hashes whose receipt the node refuses to give.
    refused_receipts: HashSet<String>,
    /// Blocks the node refuses to give with their transactions.
    refused_blocks: HashSet<i64>,
    /// Hashes whose receipt names the block after the one the index names.
    moved: HashSet<String>,
    /// Hashes the index does not list.
    unlisted: HashSet<String>,
    /// The account's count rises by one here, by no transaction.
    phantom_nonce_at: Option<i64>,
    /// Methods refused, with this many characters before the URL in the refusal.
    no_method: Vec<String>,
    refusal_padding: usize,
    /// Methods, and categories of the index, answered with HTTP 429.
    limited_methods: Vec<String>,
    /// Categories of the index answered with HTTP 500 and no JSON.
    silent: Vec<String>,
    /// (category, page key) the index refuses.
    refused_pages: Vec<(String, String)>,
    /// The same, answered with HTTP 429, and answered after 1.5 seconds.
    limited_pages: Vec<(String, String)>,
    slow_pages: Vec<(String, String)>,
    /// Hashes whose entry in the index cannot be read.
    garbled: HashSet<String>,
    /// Hashes the index lists in another block than theirs.
    index_block: HashMap<String, i64>,
    /// Blocks list their transactions as hashes, though objects were asked for.
    bare_blocks: bool,
    /// A page is cut at its size and no key says that more follows.
    no_page_key: bool,
    /// Every page is empty and names another one after it.
    empty_pages: bool,
    /// The symbol the index states for every ERC-20.
    asset: Option<String>,
    delay: Duration,
}

struct Chain {
    txs: Vec<(Value, Value)>,
    page: usize,
    pinned: i64,
    faults: Faults,
    asked: Vec<(String, Value)>,
    host: String,
    wallet: String,
    /// The nonce of the first transaction in `txs`: what the wallet sent before them.
    first_nonce: i64,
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
            let hash = r["transactionHash"].as_str().unwrap();
            let block = self.faults.index_block.get(hash).copied().unwrap_or_else(|| num(tx, "blockNumber"));
            if block < from || block > to || r["status"] != "0x1" || self.faults.unlisted.contains(hash) {
                continue;
            }
            let mut add = |id: String, a: Value, b: Value, value: &str, contract: Value, token_id: Value| {
                let e = json!({
                    "blockNum": format!("0x{block:x}"), "uniqueId": format!("{hash}:{id}"), "hash": hash, "from": a, "to": b, "value": null,
                    "erc721TokenId": null, "erc1155Metadata": null, "tokenId": token_id, "category": category,
                    "asset": self.faults.asset.as_ref().filter(|_| category == "erc20"),
                    "rawContract": { "value": value, "address": contract, "decimal": null },
                });
                if e[direction].as_str().is_some_and(|x| x.eq_ignore_ascii_case(&self.wallet)) {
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
                        add("internal:0".into(), l["address"].clone(), json!(self.wallet), &format!("0x{}", data[2..].trim_start_matches('0')), Value::Null, Value::Null)
                    }
                    _ => {}
                }
            }
        }
        out.sort_by_key(|e| num(e, "blockNum"));
        for e in out.iter_mut().filter(|e| self.faults.garbled.contains(e["hash"].as_str().unwrap())) {
            e["category"] = Value::Null;
        }
        out
    }

    fn answer(&self, method: &str, p: &Value) -> Value {
        let block_arg = |v: &Value| v.as_str().and_then(|h| i64::from_str_radix(h.trim_start_matches("0x"), 16).ok());
        let find = |h: &Value| self.txs.iter().find(|(t, _)| t["hash"] == *h);
        if self.faults.no_method.iter().any(|m| m == method) {
            return json!({ "error": { "code": -32600, "message": format!("{}{method} is not available on your plan at http://{}/v2/SECRETKEY123", "x".repeat(self.faults.refusal_padding), self.host) } });
        }
        let refusal = |what: &str| json!({ "error": { "code": -32000, "message": format!("{what} is not available") } });
        if method == "eth_getTransactionReceipt" && self.faults.refused_receipts.contains(p[0].as_str().unwrap()) {
            return refusal("this receipt");
        }
        let result = match method {
            "eth_getBlockByNumber" => {
                let b = if p[0] == "finalized" { self.pinned } else { block_arg(&p[0]).unwrap() };
                if p[1] == true && self.faults.refused_blocks.contains(&b) {
                    return refusal("this block");
                }
                let mut h = json!({ "number": format!("0x{b:x}"), "hash": format!("0x{b:064x}"), "timestamp": format!("0x{:x}", time_of(b)) });
                let inside = self.txs.iter().filter(|(t, _)| num(t, "blockNumber") == b);
                h["transactions"] = if p[1] == true {
                    inside.map(|(t, _)| if self.faults.bare_blocks { t["hash"].clone() } else { t.clone() }).collect()
                } else {
                    // As hashes. Every block of Base begins with a deposit from L1 (its hash here
                    // is ASSEMBLED from the block's number).
                    std::iter::once(json!(format!("0x{b:064x}"))).chain(inside.map(|(t, _)| t["hash"].clone())).collect()
                };
                h
            }
            "eth_getTransactionCount" => {
                let b = block_arg(&p[1]).unwrap();
                let sent = self.txs.iter().filter(|(t, _)| t["from"] == self.wallet.as_str() && num(t, "blockNumber") <= b && num(t, "nonce") >= self.first_nonce).count() as i64;
                json!(format!("0x{:x}", self.first_nonce + sent + i64::from(self.faults.phantom_nonce_at.is_some_and(|at| b >= at))))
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
                if self.faults.refused_pages.iter().any(|(c, k)| c == category && q["pageKey"] == k.as_str()) {
                    return refusal("this page");
                }
                let direction = if q.get("toAddress").is_some() { "to" } else { "from" };
                let all = self.entries(direction, category, block_arg(&q["fromBlock"]).unwrap(), block_arg(&q["toBlock"]).unwrap());
                let at: usize = q.get("pageKey").map_or(0, |k| k.as_str().unwrap().parse().unwrap());
                if self.faults.empty_pages {
                    return json!({ "result": { "transfers": [], "pageKey": (at + 1).to_string() } });
                }
                let mut r = json!({ "transfers": all.iter().skip(at).take(self.page).collect::<Vec<_>>() });
                if at + self.page < all.len() && !self.faults.no_page_key {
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
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let url = format!("http://{host}/v2/SECRETKEY123");
    let chain: SharedChain = Arc::new(std::sync::Mutex::new(Chain { txs, page: 1000, pinned: PINNED, first_nonce: 1256, faults, asked: Vec::new(), host, wallet: WALLET.to_string() }));
    let shared = chain.clone();
    let handler = move |Json(req): Json<Value>| {
        let chain = shared.clone();
        async move {
            let (answer, delay) = {
                let mut c = chain.lock().unwrap();
                let method = req["method"].as_str().unwrap().to_string();
                let category = req["params"][0]["category"][0].as_str().unwrap_or_default().to_string();
                let page = (category.clone(), req["params"][0]["pageKey"].as_str().unwrap_or_default().to_string());
                c.asked.push((method.clone(), req["params"].clone()));
                let limited = c.faults.limit_after.is_some_and(|n| c.asked.len() > n) || c.faults.limited_methods.iter().any(|m| *m == method || *m == category) || c.faults.limited_pages.contains(&page);
                let delay = if c.faults.slow_pages.contains(&page) { Duration::from_millis(1500) } else { c.faults.delay };
                if c.faults.silent.contains(&category) {
                    return (StatusCode::INTERNAL_SERVER_ERROR, "upstream error").into_response();
                }
                (if limited { None } else { Some(c.answer(&method, &req["params"])) }, delay)
            };
            tokio::time::sleep(delay).await;
            match answer {
                None => (StatusCode::TOO_MANY_REQUESTS, Json(json!({ "error": { "code": 429, "message": "compute units per second capacity exceeded" } }))).into_response(),
                Some(mut a) => {
                    a["jsonrpc"] = json!("2.0");
                    (StatusCode::OK, Json(a)).into_response()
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

/// What a first read of every year leaves open: the closed years' second listing.
const AGAIN: &str = "The transfers of 2025, 2024, 2023 are listed again by another tap, in case the index left one out.";

fn left(stored: usize, words: &str) -> HistoryRead {
    HistoryRead { stored, stopped: Some(words.to_string()) }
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
    let (url_free, mut by_block) = (Chain { txs: real_txs(), page: 1000, pinned: PINNED, first_nonce: 1256, faults: Faults::default(), asked: vec![], host: String::new(), wallet: WALLET.to_string() }, std::collections::BTreeMap::new());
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
    let chain = Chain { txs: real_txs(), page: 1000, pinned: PINNED, first_nonce: 1256, faults: Faults::default(), asked: vec![], host: String::new(), wallet: WALLET.to_string() };
    let good = chain.entries("from", "external", 0, PINNED);
    assert_eq!(good.len(), 15, "the failed one is not listed");
    let parse = |v: &Value| parse_index_page(v, WALLET, "from", "external", (0, PINNED), 0);
    let whole = parse(&page(good.clone()));
    assert_eq!((whole.entries.len(), whole.in_order_to, whole.next), (15, num(&good[14], "blockNum"), Ok(None)));
    assert_eq!(parse(&json!({ "transfers": [], "pageKey": "" })), IndexPage { entries: vec![], in_order_to: 0, next: Ok(None) });
    assert_eq!(parse(&json!({ "transfers": [], "pageKey": "k" })).next, Ok(Some("k".to_string())));
    let broken = |change: &dyn Fn(&mut Vec<Value>)| {
        let mut e = good.clone();
        change(&mut e);
        let p = parse(&page(e));
        // The others are given all the same, and the cursor rests on none after the fault.
        assert!(p.entries.len() >= 14 && p.in_order_to <= num(&good[14], "blockNum"));
        (p.next.unwrap_err(), p.in_order_to)
    };
    let second = num(&good[1], "blockNum");
    assert_eq!(parse(&json!({})).next.unwrap_err(), "the index's answer has no transfers array");
    assert_eq!(broken(&|e| e.swap(1, 2)), ("transfer 2 is out of order".to_string(), num(&good[2], "blockNum")));
    assert_eq!(broken(&|e| e[2]["blockNum"] = json!(format!("0x{:x}", PINNED + 1))), ("transfer 2 is outside the blocks asked for".to_string(), second));
    assert_eq!(broken(&|e| e[2]["hash"] = Value::Null), ("transfer 2 has no transaction hash".to_string(), second));
    assert_eq!(broken(&|e| e[2]["blockNum"] = Value::Null), ("transfer 2 has no block number".to_string(), second));
    assert_eq!(broken(&|e| e[2]["category"] = json!("erc20")), ("transfer 2 is not of the category asked for (external)".to_string(), second));
    assert_eq!(broken(&|e| e[2]["from"] = json!(STRANGER)), ("transfer 2 is not from the wallet".to_string(), second));
    // A contract created by the wallet has no `to`.
    let mut created = good.clone();
    created[0]["to"] = Value::Null;
    assert_eq!(parse(&page(created)).next, Ok(None));
}

#[test]
fn test_the_real_page_of_the_index_parses() {
    // Recorded newest first, for NOCK sent to the wallet; turned round, as it is asked for here.
    let mut result = load("fills/alchemy_getAssetTransfers_nock_in.json")["result"].clone();
    result["transfers"].as_array_mut().unwrap().reverse();
    let n = result["transfers"].as_array().unwrap().len();
    let IndexPage { entries, next, .. } = parse_index_page(&result, WALLET, "to", "erc20", (0, PINNED), 0);
    assert!(next.is_ok(), "{next:?}");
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
    assert_eq!(tap(&url, &store).await, left(16, AGAIN));
    assert_eq!(nonces(&store).await, (1256..=1271).collect::<Vec<_>>());
    let s = status(&store).await;
    assert_eq!((&s["status"], &s["pinned_block"], &s["last_error"]), (&json!("read"), &json!(PINNED), &json!(AGAIN)));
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

    // The next tap lists the three closed years again, and that ends them. After it a tap
    // reads what is new: the header, and nothing else while the block stands.
    faults(&chain, |_| {});
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    assert_eq!(chain.lock().unwrap().asked.len(), 1 + 30);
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
    assert_eq!(read.stored, 15, "all but it; the failed one is found by its nonce");
    let words = read.stopped.unwrap();
    assert!(words.contains("2026: 1 listed transaction not stored") && words.contains("(nonce 1262): the node has no receipt for it"), "{words}");
    let y = status(&store).await["years"][0].clone();
    assert_eq!((&y["backlog"], &y["swept"], &y["nonces"]["missing"]), (&json!(1), &json!(false), &json!([{ "from": 1262, "to": 1262 }])));
    assert_eq!(y["not_stored"], json!([{ "tx_hash": lost, "block": 63_628_457, "reason": "the node has no receipt for it" }]));
    assert_eq!(y["covered"]["to_block"], 63_628_456);
    // The receipt is there on the next tap.
    faults(&chain, |f| f.no_receipt.clear());
    assert_eq!(tap(&url, &store).await.stored, 1);
    assert_eq!(asked(&chain, "eth_getTransactionReceipt"), 1, "what is stored is not read again");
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
    assert_eq!(tap(&url, &store).await, left(10, AGAIN));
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
    assert!(tap(&url, &store).await.stopped.unwrap().contains("eth_getTransactionCount is not available"));
    let error = status(&store).await["years"][0]["last_error"].as_str().unwrap().to_string();
    assert!(error.contains("not available on your plan") && !error.contains("SECRETKEY"), "{error}");
}

/// An EIP-7702 authorization for `nonce` signed by the test's own key: ASSEMBLED.
fn authorization(nonce: u8) -> Value {
    let rlp = [&[0x05, 0xdb, 0x82, 0x21, 0x05, 0x94][..], &[0x11; 20], &[0x82, 0x04, nonce]].concat();
    let (signature, recovery) = test_key().sign_prehash_recoverable(&sha3::Keccak256::digest(&rlp)).unwrap();
    let hex = hex::encode(signature.to_bytes());
    json!({
        "chainId": "0x2105", "address": format!("0x{}", "11".repeat(20)), "nonce": format!("0x4{nonce:02x}"),
        "yParity": format!("0x{}", recovery.to_byte()), "r": format!("0x{}", &hex[..64]), "s": format!("0x{}", &hex[64..]),
    })
}

fn test_key() -> k256::ecdsa::SigningKey {
    k256::ecdsa::SigningKey::from_slice(&[7u8; 32]).unwrap()
}

fn test_wallet() -> String {
    let point = test_key().verifying_key().to_encoded_point(false);
    format!("0x{}", hex::encode(&sha3::Keccak256::digest(&point.as_bytes()[1..])[12..]))
}

#[test]
fn test_the_signer_of_a_real_authorization_is_recovered() {
    let tx = load("history/real_eip7702_block_74429853.json");
    let signers: Vec<Option<String>> = tx["transaction"]["authorizationList"].as_array().unwrap().iter().map(authorization_signer).collect();
    let real: Vec<Option<String>> = tx["accounts"].as_array().unwrap().iter().map(|a| Some(a["address"].as_str().unwrap().to_string())).collect();
    assert_eq!(signers, real);
    // Each account's real count passed its nonce in this very block.
    for (a, auth) in tx["accounts"].as_array().unwrap().iter().zip(tx["transaction"]["authorizationList"].as_array().unwrap()) {
        let n = num(auth, "nonce");
        assert_eq!((num(a, "count_before"), num(a, "count_after")), (n, n + 1));
    }
    assert_eq!(authorization_signer(&authorization(0xf6)), Some(test_wallet()));
    assert_eq!(authorization_signer(&json!({ "chainId": "0x2105" })), None);
}

#[tokio::test]
async fn test_a_nonce_no_transaction_used_is_kept_only_on_a_signed_authorization() {
    // The count rises by one in a block with no transaction of the wallet, as an EIP-7702
    // authorization sent by another makes it. The nonces after it are then one short.
    let at = 63_640_000;
    let mut txs = real_txs();
    for (t, _) in txs.iter_mut().filter(|(t, _)| num(t, "nonce") >= 1270) {
        t["nonce"] = json!(format!("0x{:x}", num(t, "nonce") + 1)); // ALTERED
    }
    // A stranger's transaction in that block, of type 4, and not of the wallet's concern.
    let mut sponsor = altered(&real_tx(1264), 'f', at, STRANGER);
    sponsor.1["logs"] = json!([]);
    sponsor.0["type"] = json!("0x4");
    sponsor.0["authorizationList"] = json!([authorization(0xf6)]);
    txs.push(sponsor);
    // Signed by another key, it proves nothing about this wallet.
    let (url, _) = node(txs.clone(), Faults { phantom_nonce_at: Some(at), ..Default::default() }).await;
    let store = store_after_1255().await;
    let words = tap(&url, &store).await.stopped.unwrap();
    assert!(words.contains("nonce 1270: the wallet's count passed it in block 63640000, where the node lists neither"), "{words}");
    assert!(words.contains("CREATE"), "an authorization is not the only way: {words}");
    let y = year_2026(&store).await;
    assert_eq!((&y["nonces"]["used_by_no_transaction"], &y["nonces"]["none_missing"]), (&json!([]), &json!(false)));

    // The same chain with the test's own wallet in the place of the operator's: ALTERED.
    let wallet = test_wallet();
    let text = serde_json::to_string(&txs).unwrap().replace(&WALLET[2..], &wallet[2..]);
    let (url, chain) = node(serde_json::from_str(&text).unwrap(), Faults { phantom_nonce_at: Some(at), ..Default::default() }).await;
    chain.lock().unwrap().wallet = wallet.clone();
    let store = HistoryStore::mem();
    store.save_year(&wallet, &the_past()).await.unwrap();
    for _ in 0..2 {
        read_history(&Client::new(), &url, &store, &wallet, 2026, quick()).await;
    }
    let scan = store.scan(&wallet).await.unwrap();
    let s = history_status(&wallet, 2026, &store.rows(&wallet).await.unwrap(), &store.years(&wallet).await.unwrap(), &store.cursors(&wallet).await.unwrap(), scan.as_ref());
    let y = &s["years"][0];
    assert_eq!(y["nonces"]["used_by_no_transaction"], json!([{ "nonce": 1270, "block": at }]));
    assert_eq!((&y["nonces"]["none_missing"], &y["nonces"]["expected"], &y["nonces"]["held"]), (&json!(true), &json!(17), &json!(16)));
    faults(&chain, |_| {});
    let read = read_history(&Client::new(), &url, &store, &wallet, 2026, quick()).await;
    assert_eq!((read, chain.lock().unwrap().asked.len()), (HistoryRead { stored: 0, stopped: None }, 1), "it is not looked for again");
}

#[tokio::test]
async fn test_a_category_the_node_refuses_is_said_and_shows_in_the_balance() {
    let (url, _) = node(real_txs(), Faults { refused: vec!["internal".to_string()], ..Default::default() }).await;
    let store = store_after_1255().await;
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 16);
    assert!(read.stopped.unwrap().starts_with("2026: internal to the wallet, internal from the wallet not listed (the RPC answered with error -32602"));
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
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 16);
    assert!(read.stopped.unwrap().starts_with("2025: 1 listed transaction not stored"));
    let s = status(&store).await;
    assert_eq!((&s["reaches_the_first_block"], &s["years"][1]["swept"], &s["years"][3]["swept"]), (&json!(false), &json!(false), &json!(true)));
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
    let s = status(&store).await;
    assert_eq!(s["known_hashes_the_index_missed"], json!([hashes[0]]));
    assert_eq!(s["known_hashes"]["not_stored"], json!([{ "tx_hash": "0xnot-a-hash", "reason": "it is not a transaction hash" }]));
}

#[tokio::test]
async fn test_a_dead_node_a_dead_database_and_a_year_to_come_are_said() {
    let store = store_after_1255().await;
    let read = read_history(&Client::new(), "http://127.0.0.1:1/v2/SECRETKEY123", &store, WALLET, 2026, quick()).await;
    let words = read.stopped.unwrap();
    assert!(words.starts_with(NOT_REACHED) && words.ends_with(" did not reach the chain, so nothing was checked: the connection to the node failed."), "{words}");
    assert_eq!((read.stored, &status(&store).await["last_error"]), (0, &json!(words)));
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
    // A node that cut its own message inside the key.
    assert_eq!(without_endpoint("refused at https://base-mainnet.g.alchemy.com/v2/SECRE", url), "refused at [endpoint]");
}

// ---------------- What may not be passed over in silence ----------------

/// The real failed transaction again, as nonce 1272 in a later block: ALTERED.
fn a_later_failure(block: i64) -> (Value, Value) {
    let mut t = altered(&real_tx(FAILED), 'e', block, WALLET);
    t.0["nonce"] = json!("0x4f8");
    t
}

async fn year_2026(store: &HistoryStore) -> Value {
    status(store).await["years"].as_array().unwrap().iter().find(|y| y["year"] == 2026).unwrap().clone()
}

#[tokio::test]
async fn test_a_read_that_ends_with_nonces_missing_says_so() {
    // The index lists none of four calls, and the walk looks for one nonce a tap.
    let left_out: HashSet<String> = [1259, 1263, 1264].map(hash_of).into();
    let (url, _) = node(real_txs(), Faults { unlisted: left_out, ..Default::default() }).await;
    let store = store_after_1255().await;
    let budgets = HistoryBudgets { nonces: 1, ..quick() };
    let read = read_history(&Client::new(), &url, &store, WALLET, 2026, budgets).await;
    assert_eq!(read.stored, 13);
    let words = read.stopped.expect("three nonces are missing");
    assert!(words.contains("2026: 3 transactions the wallet sent are missing: nonces 1261, 1263 to 1264"), "{words}");
    assert_eq!(status(&store).await["last_error"], json!(words));
    for _ in 0..5 {
        read_history(&Client::new(), &url, &store, WALLET, 2026, budgets).await;
    }
    assert_eq!(read_history(&Client::new(), &url, &store, WALLET, 2026, budgets).await, HistoryRead { stored: 0, stopped: None });
    assert_eq!(year_2026(&store).await["nonces"]["none_missing"], true);
}

#[tokio::test]
async fn test_a_proof_is_not_stretched_over_blocks_it_did_not_see() {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    // The wallet sends one more, it fails, the index does not list it, and the count is refused.
    chain.lock().unwrap().txs.push(a_later_failure(PINNED + 50));
    chain.lock().unwrap().pinned = PINNED + 100;
    faults(&chain, |f| f.limited_methods = vec!["eth_getTransactionCount".to_string()]);
    tap(&url, &store).await;
    let y = year_2026(&store).await;
    assert_eq!((&y["covered"]["to_block"], &y["checked_to_block"]), (&json!(PINNED + 100), &json!(PINNED)));
    assert_eq!((&y["nonces"]["none_missing"], &y["eth"]["unexplained_wei"]), (&Value::Null, &Value::Null));
    for text in [&y["nonces"]["text"], &y["eth"]["text"]] {
        assert!(text.as_str().unwrap().contains("Blocks 63700001 to 63700100 are not checked."), "{text}");
    }
    assert!(y["last_error"].as_str().unwrap().contains("HTTP 429"), "{}", y["last_error"]);
    faults(&chain, |f| f.limited_methods.clear());
    assert_eq!(tap(&url, &store).await.stored, 1);
    assert_eq!(year_2026(&store).await["nonces"]["none_missing"], true);
}

#[tokio::test]
async fn test_an_incoming_hash_that_cannot_be_stored_does_not_keep_the_nonces_unproved() {
    let mut txs = real_txs();
    let stuck = unsolicited(63_640_000);
    let hash = stuck.0["hash"].as_str().unwrap().to_string();
    txs.extend([stuck, a_later_failure(PINNED - 5)]);
    let (url, _) = node(txs, Faults { no_receipt: [hash.clone()].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 17, "the failure is found by its nonce");
    assert!(read.stopped.unwrap().contains("2026: 1 listed transaction not stored"));
    let y = year_2026(&store).await;
    assert_eq!((&y["nonces"]["none_missing"], &y["checked_to_block"], &y["swept"]), (&json!(true), &json!(PINNED), &json!(false)));
    assert_eq!(y["not_stored"][0]["tx_hash"], hash);
}

/// The first test block of 2027, and one a day later (see `time_of`).
const IN_2027: i64 = 77_856_125;
const A_DAY_LATER: i64 = IN_2027 + 86_400 * 5;

#[tokio::test]
async fn test_a_closed_year_is_listed_again_after_it_ended() {
    assert_eq!(Utc.timestamp_opt(time_of(IN_2027), 0).unwrap().to_rfc3339(), "2027-01-01T00:00:00+00:00");
    let mut txs = real_txs();
    txs.push(unsolicited(IN_2027 - 100));
    let late = txs[16].0["hash"].as_str().unwrap().to_string();
    let (url, chain) = node(txs, Faults { unlisted: [late].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    chain.lock().unwrap().pinned = IN_2027 + 50;
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 16);
    assert!(read.stopped.as_ref().unwrap().contains("The transfers of 2026 are listed again by a tap after 2027-01-02"), "{:?}", read.stopped);
    let y = year_2026(&store).await;
    assert_eq!((&y["swept"], &y["listed_again"]["done"], &y["cursors"][0]["listed_late"]), (&json!(true), &json!(false), &Value::Null), "lateness is not measured by one listing");
    // On the same day a tap lists it again, but that does not end it.
    tap(&url, &store).await;
    assert_eq!(year_2026(&store).await["listed_again"]["done"], false);
    faults(&chain, |f| f.unlisted.clear());
    chain.lock().unwrap().pinned = A_DAY_LATER + 50;
    assert_eq!(tap(&url, &store).await.stored, 1);
    let y = year_2026(&store).await;
    assert_eq!((&y["not_sent_by_the_wallet"], &y["listed_again"]["done"]), (&json!(1), &json!(false)), "that listing brought something, so one more has to agree");
    let late: i64 = y["cursors"].as_array().unwrap().iter().map(|c| c["listed_late"].as_i64().unwrap()).sum();
    assert_eq!(late, 1);
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    assert_eq!(year_2026(&store).await["listed_again"]["done"], true);
    faults(&chain, |_| {});
    tap(&url, &store).await;
    assert_eq!(chain.lock().unwrap().asked.len(), 1, "then it is not listed again");
}

#[tokio::test]
async fn test_a_known_hash_that_cannot_be_read_is_named() {
    let mut txs = real_txs();
    let known = unsolicited(63_640_000);
    let hash = known.0["hash"].as_str().unwrap().to_string();
    txs.push(known);
    let (url, chain) = node(txs, Faults { unlisted: [hash.clone()].into(), no_receipt: [hash.clone()].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    assert!(status(&store).await["known_hashes"]["checked_to_block"].is_null());
    if let HistoryStore::Mem(m) = &store {
        m.lock().unwrap().known = vec![hash.clone()];
    }
    let read = tap(&url, &store).await;
    assert!(read.stopped.unwrap().contains("1 transaction that other tables name could not be read"));
    let s = status(&store).await;
    assert_eq!(s["known_hashes"]["not_stored"], json!([{ "tx_hash": hash, "reason": "the node has no receipt for it" }]));
    assert_eq!(s["known_hashes"]["checked_to_block"], PINNED);
    // A read that ends before them keeps what the last one found.
    faults(&chain, |f| f.limited_methods = vec!["alchemy_getAssetTransfers".to_string()]);
    chain.lock().unwrap().pinned = PINNED + 10;
    tap(&url, &store).await;
    let s = status(&store).await;
    assert_eq!((&s["known_hashes"]["checked_to_block"], &s["known_hashes"]["not_stored"][0]["tx_hash"]), (&json!(PINNED), &json!(hash)));
    faults(&chain, |f| (f.limited_methods, f.no_receipt) = Default::default());
    assert_eq!(tap(&url, &store).await.stored, 1);
    let s = status(&store).await;
    assert_eq!((&s["known_hashes"]["not_stored"], &s["known_hashes_the_index_missed"]), (&json!([]), &json!([hash])));
}

#[tokio::test]
async fn test_a_hash_not_stored_stays_named_when_its_query_is_refused() {
    let mut txs = real_txs();
    let stuck = unsolicited(63_640_000);
    let hash = stuck.0["hash"].as_str().unwrap().to_string();
    txs.push(stuck);
    let (url, chain) = node(txs, Faults { no_receipt: [hash.clone()].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    assert_eq!(year_2026(&store).await["not_stored"][0]["tx_hash"], hash);
    faults(&chain, |f| f.refused = vec!["erc20".to_string()]);
    let read = tap(&url, &store).await;
    let y = year_2026(&store).await;
    assert_eq!((&y["backlog"], &y["not_stored"][0]["tx_hash"], &y["swept"]), (&json!(1), &json!(hash), &json!(false)));
    let words = read.stopped.expect("a category is refused");
    assert!(words.contains("2026: erc20 to the wallet not listed (the RPC answered with error -32602"), "{words}");
    faults(&chain, |f| (f.refused, f.no_receipt) = Default::default());
    assert_eq!(tap(&url, &store).await.stored, 1);
    assert_eq!(year_2026(&store).await["backlog"], 0);
}

#[tokio::test]
async fn test_a_block_that_cannot_be_read_proves_nothing_about_a_nonce() {
    let (url, chain) = node(real_txs(), Faults { bare_blocks: true, ..Default::default() }).await;
    let store = store_after_1255().await;
    assert!(tap(&url, &store).await.stopped.is_some());
    let y = year_2026(&store).await;
    assert_eq!((&y["nonces"]["used_by_no_transaction"], &y["nonces"]["missing"]), (&json!([]), &json!([{ "from": 1261, "to": 1261 }])));
    assert!(y["last_error"].as_str().unwrap().contains("nonce 1261"), "{}", y["last_error"]);
    faults(&chain, |f| f.bare_blocks = false);
    assert_eq!(tap(&url, &store).await.stored, 1);
    assert_eq!(year_2026(&store).await["nonces"]["none_missing"], true);
}

#[test]
fn test_a_page_key_that_is_not_text_is_an_error() {
    for key in [json!(5), json!({ "k": 1 }), json!(true)] {
        let why = parse_index_page(&json!({ "transfers": [], "pageKey": key }), WALLET, "to", "erc20", (0, PINNED), 0).next.unwrap_err();
        assert_eq!(why, "the index's key for the next page cannot be read");
    }
    assert_eq!(parse_index_page(&json!({ "transfers": [], "pageKey": null }), WALLET, "to", "erc20", (0, PINNED), 0).next, Ok(None));
}

#[tokio::test]
async fn test_a_row_the_database_refuses_is_named_and_the_others_are_stored() {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    let bad = hash_of(1257);
    let refuse = |hashes: Vec<String>| match &store {
        HistoryStore::Mem(m) => m.lock().unwrap().refused = hashes.into_iter().collect(),
        _ => unreachable!(),
    };
    refuse(vec![bad.clone()]);
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 15);
    let y = year_2026(&store).await;
    assert_eq!(y["not_stored"], json!([{ "tx_hash": bad, "block": num(&real_tx(1257).0, "blockNumber"), "reason": "the database refused its row (SQLSTATE 22P05)" }]));
    assert_eq!((&y["backlog"], &y["swept"], &y["checked_to_block"]), (&json!(1), &json!(false), &json!(PINNED)));
    refuse(vec![]);
    assert_eq!(tap(&url, &store).await.stored, 1);
    assert_eq!(year_2026(&store).await["nonces"]["none_missing"], true);
    // The same for entries that come later for a row that is stored.
    let known = hash_of(FAILED);
    refuse(vec![known.clone()]);
    chain.lock().unwrap().txs.iter_mut().find(|(t, _)| t["hash"] == known.as_str()).unwrap().1["status"] = json!("0x1"); // ALTERED: listed now
    chain.lock().unwrap().pinned += 10;
    tap(&url, &store).await;
    let y = year_2026(&store).await;
    assert_eq!((&y["not_stored"][0]["tx_hash"], &y["swept"]), (&json!(known), &json!(false)));
    refuse(vec![]);
    tap(&url, &store).await;
    assert_eq!((&year_2026(&store).await["backlog"], &year_2026(&store).await["not_listed_by_the_index"]), (&json!(0), &json!(0)));
}

#[test]
fn test_a_symbol_the_database_cannot_hold_is_made_visible() {
    let chain = Chain { txs: vec![unsolicited(63_640_000)], page: 1000, pinned: PINNED, first_nonce: 1256, faults: Faults { asset: Some("SPAM\0\0".to_string()), ..Default::default() }, asked: vec![], host: String::new(), wallet: WALLET.to_string() };
    let entries = parse_index_page(&json!({ "transfers": chain.entries("to", "erc20", 0, PINNED) }), WALLET, "to", "erc20", (0, PINNED), 0).entries;
    assert_eq!((&entries[0].entry["asset"], &entries[0].entry["nul_replaced"]), (&json!("SPAM\u{2400}\u{2400}"), &json!(true)));
}

#[tokio::test]
async fn test_the_page_limit_counts_from_the_cursor_on() {
    // Two pages below the cursor and one above it, with a limit of one page: the overlap
    // alone would use the limit up on every tap.
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    chain.lock().unwrap().page = 6;
    chain.lock().unwrap().pinned = PINNED + 100;
    chain.lock().unwrap().txs.push(altered(&real_tx(1264), 'e', PINNED + 50, STRANGER));
    chain.lock().unwrap().txs.last_mut().unwrap().0["to"] = json!(WALLET);
    let read = read_history(&Client::new(), &url, &store, WALLET, 2026, HistoryBudgets { pages: 1, ..quick() }).await;
    assert_eq!(read.stored, 1);
    assert_eq!(year_2026(&store).await["covered"]["to_block"], PINNED + 100);
}

/// `n` transfers of an unknown token to the wallet in one transaction: ALTERED.
fn many(n: usize, digit: char, block: i64) -> (Value, Value) {
    let mut t = unsolicited(block);
    let hash = json!(format!("0x{}", digit.to_string().repeat(64)));
    let log = t.1["logs"][0].clone();
    t.1["logs"] = (0..n)
        .map(|i| {
            let mut l = log.clone();
            l["logIndex"] = json!(format!("0x{i:x}"));
            l
        })
        .collect();
    (t.0["hash"], t.1["transactionHash"]) = (hash.clone(), hash);
    t
}

#[tokio::test]
async fn test_a_full_page_without_a_key_is_not_the_last_one() {
    let mut txs = real_txs();
    txs.extend([many(600, 'a', 63_640_000), many(600, 'b', 63_640_001), many(3, 'c', 63_640_002)]);
    let (url, chain) = node(txs, Faults { no_page_key: true, ..Default::default() }).await;
    let store = store_after_1255().await;
    assert_eq!(tap(&url, &store).await.stored, 19);
    let rows = store.rows(WALLET).await.unwrap();
    let entries: Vec<usize> = rows.iter().filter(|r| !r.sent_by(WALLET)).map(|r| r.index_transfers.len()).collect();
    assert_eq!(entries, vec![600, 600, 3]);
    // A page full of one block cannot be gone past: said, and the cursor stays below it. The
    // transaction it named is stored.
    chain.lock().unwrap().txs.push(many(1200, 'd', PINNED + 5));
    chain.lock().unwrap().pinned = PINNED + 10;
    let read = tap(&url, &store).await;
    let words = read.stopped.unwrap();
    assert!(words.contains("a full page of one block and no key for the next page"), "{words}");
    let y = year_2026(&store).await;
    assert_eq!((read.stored, &y["swept"], &y["covered"]["to_block"]), (1, &json!(false), &json!(PINNED + 4)));
}

#[tokio::test]
async fn test_the_first_block_is_reached_only_when_every_year_is_swept() {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    // 2023 is the configured first year; the node gives out while 2024 is listed.
    let read = |url: String, store: HistoryStore| async move { read_history(&Client::new(), &url, &store, WALLET, 2023, quick()).await };
    read(url.clone(), store.clone()).await;
    let nth = |c: &SharedChain| c.lock().unwrap().asked.iter().enumerate().filter(|(_, (m, _))| m == "alchemy_getAssetTransfers").nth(12).unwrap().0;
    let after = nth(&chain);
    let store = store_after_1255().await;
    faults(&chain, |f| f.limit_after = Some(after));
    assert!(read(url.clone(), store.clone()).await.stopped.unwrap().contains("HTTP 429"));
    let s = status(&store).await;
    assert_eq!((&s["years"].as_array().unwrap().iter().find(|y| y["year"] == 2023).unwrap()["swept"], &s["reaches_the_first_block"]), (&json!(true), &json!(false)));
    faults(&chain, |f| f.limit_after = None);
    read(url, store.clone()).await;
    assert_eq!(status(&store).await["reaches_the_first_block"], true);
}

#[tokio::test]
async fn test_no_part_of_the_key_survives_a_cut_message() {
    // The refusal is cut at 160 characters; wherever the cut falls, no part of the key is left.
    for refusal_padding in [0, 40, 60, 66, 70, 75, 80, 90] {
        let (url, _) = node(real_txs(), Faults { no_method: vec!["eth_getTransactionCount".to_string()], refusal_padding, ..Default::default() }).await;
        let store = store_after_1255().await;
        tap(&url, &store).await;
        let s = status(&store).await.to_string();
        assert!(s.contains("the RPC answered with error -32600") && !s.contains("SECR") && !s.contains("/v2/"), "{refusal_padding}: {s}");
    }
}

#[tokio::test]
async fn test_no_request_starts_after_the_limit_even_inside_the_nonce_walk() {
    // Many nonces to look for, a slow node, and a limit that falls among them.
    let left_out: HashSet<String> = (1257..=1270).map(hash_of).collect();
    let (url, chain) = node(real_txs(), Faults { unlisted: left_out, ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    let quick_requests = chain.lock().unwrap().asked.iter().position(|(m, _)| m == "eth_getTransactionCount").unwrap();
    let store = store_after_1255().await;
    faults(&chain, |f| f.delay = Duration::from_millis(50));
    let whole_read = Duration::from_millis(52 * (quick_requests as u64 + 14));
    let begun = std::time::Instant::now();
    let read = read_history(&Client::new(), &url, &store, WALLET, 2026, HistoryBudgets { whole_read, ..quick() }).await;
    assert!(begun.elapsed() < whole_read + Duration::from_millis(400), "{:?} for a limit of {whole_read:?}", begun.elapsed());
    assert!(read.stopped.unwrap().contains("the read used its time; another tap goes on from here"));
}

// ---------------- What may not hold up everything after it ----------------

/// `unsolicited` with its own hash.
fn incoming(digit: char, block: i64) -> (Value, Value) {
    many(1, digit, block)
}

fn hash_with(digit: char) -> String {
    format!("0x{}", digit.to_string().repeat(64))
}

async fn tap_with(url: &str, store: &HistoryStore, budgets: HistoryBudgets) -> HistoryRead {
    read_history(&Client::new(), url, store, WALLET, 2026, budgets).await
}

#[tokio::test]
async fn test_hashes_the_node_always_refuses_do_not_end_every_later_read() {
    // Three with others between them, and one of an earlier year.
    let mut txs = real_txs();
    txs.extend([incoming('a', 63_627_000), incoming('b', 63_628_600), incoming('c', 63_640_000), incoming('d', 45_000_000)]);
    let refused: HashSet<String> = ['a', 'b', 'c'].map(hash_with).into();
    let (url, chain) = node(txs, Faults { refused_receipts: refused.clone(), ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    // The wallet sends one more, which the index does not list: only the check finds it.
    chain.lock().unwrap().txs.push(a_later_failure(PINNED + 50));
    chain.lock().unwrap().pinned = PINNED + 100;
    let words = tap(&url, &store).await.stopped.unwrap();
    assert!(words.contains("2026: 3 listed transactions not stored"), "{words}");
    let y = year_2026(&store).await;
    assert_eq!((&y["checked_to_block"], &y["nonces"]["none_missing"], &y["backlog"]), (&json!(PINNED + 100), &json!(true), &json!(3)));
    assert!(store.rows(WALLET).await.unwrap().iter().any(|r| r.tx_hash == hash_with('d')), "2025 was read");
    // A read cut short does not forget that they failed before.
    faults(&chain, |f| f.limited_methods = vec!["eth_getTransactionReceipt".to_string()]);
    assert!(tap(&url, &store).await.stopped.unwrap().contains("HTTP 429"));
    assert_eq!(asked(&chain, "eth_getTransactionReceipt"), 3, "429 stops at once");
    for n in year_2026(&store).await["not_stored"].as_array().unwrap() {
        assert_eq!(n["reason"], "the RPC answered with error -32000: this receipt is not available");
    }
    faults(&chain, |f| f.limited_methods.clear());
    assert!(tap(&url, &store).await.stopped.unwrap().contains("2026: 3 listed transactions not stored"));
    faults(&chain, |f| f.refused_receipts.clear());
    assert_eq!(tap(&url, &store).await.stored, 3);
}

#[tokio::test]
async fn test_a_node_that_gives_no_receipts_ends_the_read_early() {
    let (url, chain) = node(real_txs(), Faults { no_method: vec!["eth_getTransactionReceipt".to_string()], ..Default::default() }).await;
    let store = store_after_1255().await;
    let words = tap(&url, &store).await.stopped.unwrap();
    assert_eq!(asked(&chain, "eth_getTransactionReceipt"), 5, "one handful");
    assert!(words.contains("0x") && words.contains("eth_getTransactionReceipt is not available"), "a hash is named: {words}");
    // Those five are asked for last, so a node that recovers in part is read further.
    faults(&chain, |f| f.no_method.clear());
    assert_eq!(tap(&url, &store).await.stored, 16);
}

#[tokio::test]
async fn test_known_hashes_the_node_always_refuses_are_named_and_passed() {
    let mut txs = real_txs();
    let digits = ['a', 'b', 'c', 'd', 'e'];
    txs.extend(digits.map(|d| incoming(d, 63_640_000)));
    let hashes = digits.map(hash_with);
    let refused: HashSet<String> = hashes[..3].iter().cloned().collect();
    let (url, _) = node(txs, Faults { unlisted: hashes.clone().into(), refused_receipts: refused, ..Default::default() }).await;
    let store = store_after_1255().await;
    know(&store, &hashes);
    let budgets = HistoryBudgets { at_once: 1, ..quick() };
    let words = tap_with(&url, &store, budgets).await.stopped.unwrap();
    assert!(words.contains(&hashes[2]), "it names the last one asked for: {words}");
    let known = status(&store).await["known_hashes"].clone();
    let why = "the RPC answered with error -32000: this receipt is not available";
    let named = |reasons: &[&str]| json!(hashes.iter().zip(reasons).map(|(h, r)| json!({ "tx_hash": h, "reason": r })).collect::<Vec<_>>());
    assert_eq!(known["not_stored"], named(&[why, why, why, "not asked for yet", "not asked for yet"]));
    assert_eq!(known["checked_to_block"], PINNED);
    let read = tap_with(&url, &store, budgets).await;
    assert_eq!(read.stored, 2);
    assert!(read.stopped.unwrap().contains("3 transactions that other tables name could not be read"));
    assert_eq!(status(&store).await["known_hashes"]["not_stored"], named(&[why, why, why]));
}

#[tokio::test]
async fn test_a_hash_a_listing_leaves_out_is_asked_for_and_not_forgotten() {
    let mut txs = real_txs();
    txs.push(incoming('a', 63_640_000));
    let hash = hash_with('a');
    let (url, chain) = node(txs, Faults { no_receipt: [hash.clone()].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    // The index leaves it out, and the node still has no receipt. Its block holds it.
    faults(&chain, |f| f.unlisted = [hash.clone()].into());
    for _ in 0..2 {
        let read = tap(&url, &store).await;
        assert!(read.stopped.expect("one is not stored").contains("2026: 1 listed transaction not stored"));
        let y = year_2026(&store).await;
        assert_eq!((&y["backlog"], &y["swept"], &y["not_on_chain"]), (&json!(1), &json!(false), &json!([])));
        assert_eq!(y["not_stored"], json!([{ "tx_hash": hash, "block": 63_640_000, "reason": "the index no longer lists it; the node has no receipt for it" }]));
    }
    // The receipt is there; the index still leaves it out.
    faults(&chain, |f| f.no_receipt.clear());
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 1, stopped: None });
    assert_eq!((&year_2026(&store).await["backlog"], &year_2026(&store).await["swept"]), (&json!(0), &json!(true)));
}

#[tokio::test]
async fn test_a_hash_that_does_not_exist_is_let_go_on_its_blocks_word() {
    let mut txs = real_txs();
    txs.push(incoming('a', 63_640_000));
    let hash = hash_with('a');
    let (url, chain) = node(txs, Faults { no_receipt: [hash.clone()].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    // It was never there: no list, no receipt, and a block without it.
    chain.lock().unwrap().txs.pop();
    faults(&chain, |_| {});
    assert!(tap(&url, &store).await.stopped.unwrap().contains("2026: 1 listed transaction not stored"), "one read's word is not enough");
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    let y = year_2026(&store).await;
    assert_eq!((&y["backlog"], &y["swept"]), (&json!(0), &json!(true)));
    assert_eq!((&y["not_on_chain"][0]["tx_hash"], &y["not_on_chain"][0]["block"]), (&json!(hash), &json!(63_640_000)));
    assert!(y["not_on_chain"][0]["reason"].as_str().unwrap().contains("its block, read whole, does not hold it"));
    // Listed after all, it is asked for like any other.
    chain.lock().unwrap().txs.push(incoming('a', 63_640_000));
    chain.lock().unwrap().pinned += 10;
    faults(&chain, |f| f.no_receipt.clear());
    assert_eq!(tap(&url, &store).await.stored, 1);
    assert_eq!(year_2026(&store).await["not_on_chain"], json!([]), "what is stored is on the chain");
}

#[tokio::test]
async fn test_a_held_cursor_does_not_keep_the_listing_on_the_same_pages() {
    // One hash that cannot be stored, and more pages after it than a read lists.
    let mut txs = real_txs();
    txs.push(incoming('a', 63_640_000));
    txs.extend("bcdef0123456789".chars().zip(1i64..).map(|(d, i)| incoming(d, 63_640_000 + i)));
    let (url, chain) = node(txs, Faults { no_receipt: [hash_with('a')].into(), ..Default::default() }).await;
    chain.lock().unwrap().page = 2;
    let store = store_after_1255().await;
    let budgets = HistoryBudgets { pages: 2, overlap_blocks: 0, ..quick() };
    for _ in 0..12 {
        tap_with(&url, &store, budgets).await;
    }
    let y = year_2026(&store).await;
    assert_eq!((&y["not_sent_by_the_wallet"], &y["backlog"], &y["nonces"]["none_missing"]), (&json!(15), &json!(1), &json!(true)));
    assert_eq!(y["covered"]["to_block"], 63_639_999, "still below the one not stored");
}

#[tokio::test]
async fn test_a_listing_never_ends_where_it_began() {
    // One transfer a page, one page a read: the first page past the cursor ends in the very
    // next block, which may go on, so nothing would be gained by stopping there.
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    chain.lock().unwrap().txs.extend("abcdef".chars().zip(1i64..).map(|(d, i)| incoming(d, PINNED + i)));
    chain.lock().unwrap().pinned = PINNED + 100;
    chain.lock().unwrap().page = 1;
    let budgets = HistoryBudgets { pages: 1, ..quick() };
    for _ in 0..8 {
        tap_with(&url, &store, budgets).await;
    }
    let y = year_2026(&store).await;
    assert_eq!((&y["not_sent_by_the_wallet"], &y["covered"]["to_block"]), (&json!(6), &json!(PINNED + 100)));
}

#[tokio::test]
async fn test_empty_pages_without_an_end_are_given_up() {
    let (url, chain) = node(real_txs(), Faults { empty_pages: true, ..Default::default() }).await;
    let store = store_after_1255().await;
    let words = tap(&url, &store).await.stopped.unwrap();
    assert!(words.contains("the index gave 10 empty pages in a row and a key for one more"), "{words}");
    assert_eq!(asked(&chain, "alchemy_getAssetTransfers"), 4 * 10 * 10, "four years, ten queries, ten pages");
    assert_eq!(year_2026(&store).await["swept"], false);
}

#[test]
fn test_only_a_block_read_whole_says_that_it_lacks_a_hash() {
    let (hash, other) = (hash_with('a'), hash_with('b'));
    let block = |list: Value| json!({ "number": "0x10", "transactions": list });
    assert!(block_lacks(&block(json!([other])), 16, &hash));
    assert!(!block_lacks(&block(json!([other])), 17, &hash), "another block");
    assert!(!block_lacks(&block(json!([other, hash.to_uppercase().replace("0X", "0x")])), 16, &hash));
    for not_whole in [json!([]), json!([other, null]), json!([other, { "hash": other }]), Value::Null] {
        assert!(!block_lacks(&block(not_whole), 16, &hash));
    }
    assert!(!block_lacks(&Value::Null, 16, &hash), "the node does not have the block");
}

#[tokio::test]
async fn test_a_first_year_before_the_chain_began_is_refused() {
    let (url, _) = node(real_txs(), Faults::default()).await;
    let store = HistoryStore::mem();
    let read = read_history(&Client::new(), &url, &store, WALLET, 2020, quick()).await;
    assert_eq!(read, HistoryRead { stored: 0, stopped: Some("wallet_history.first_year is 2020 and the chain began in 2023".to_string()) });
    assert!(store.years(WALLET).await.unwrap().is_empty(), "no year that has no block");
}

#[tokio::test]
async fn test_a_refusal_in_the_nonce_walk_does_not_hide_the_nonces_after_it() {
    // The index lists none of 1257, 1261 (it failed) and 1266; the node refuses the first's block.
    let block = num(&real_tx(1257).0, "blockNumber");
    let left_out: HashSet<String> = [1257, 1266].map(hash_of).into();
    let (url, chain) = node(real_txs(), Faults { unlisted: left_out, refused_blocks: [block].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 15);
    let words = read.stopped.unwrap();
    assert!(words.contains("nonce 1257: the RPC answered with error -32000: this block is not available"), "{words}");
    assert_eq!(year_2026(&store).await["nonces"]["missing"], json!([{ "from": 1257, "to": 1257 }]));
    faults(&chain, |f| f.refused_blocks.clear());
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 1, stopped: None });
}

// ---------------- What a listing brought before it ended early ----------------

fn know(store: &HistoryStore, hashes: &[String]) {
    if let HistoryStore::Mem(m) = store {
        m.lock().unwrap().known = hashes.to_vec();
    }
}

/// A store whose closed years are done, and transactions that came after that.
async fn settled_with(txs: Vec<(Value, Value)>) -> (String, SharedChain, HistoryStore) {
    let (url, chain) = node(real_txs(), Faults::default()).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    let mut c = chain.lock().unwrap();
    c.txs.extend(txs);
    c.pinned = PINNED + 100;
    drop(c);
    (url, chain, store)
}

#[tokio::test]
async fn test_what_a_listing_brought_before_the_node_limited_it_is_not_lost() {
    let hash = hash_with('a');
    let (url, chain, store) = settled_with(vec![incoming('a', PINNED + 10)]).await;
    // The erc20 query lists it, and the next one is answered with HTTP 429.
    faults(&chain, |f| f.limited_methods = vec!["erc721".to_string()]);
    let read = tap(&url, &store).await;
    assert_eq!(read, left(0, "the node limited the read (HTTP 429) after 0 transactions were stored"));
    assert_eq!(asked(&chain, "alchemy_getAssetTransfers"), 4, "it is not asked again");
    let y = year_2026(&store).await;
    assert_eq!(y["not_stored"], json!([{ "tx_hash": hash, "block": PINNED + 10, "reason": "not asked for yet" }]));
    assert_eq!((&y["backlog"], &y["swept"]), (&json!(1), &json!(false)));
    // Another replica of the index is behind and leaves it out.
    faults(&chain, |f| (f.limited_methods, f.unlisted) = (vec![], [hash.clone()].into()));
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 1, stopped: None });
    assert_eq!(year_2026(&store).await["backlog"], 0);
}

#[tokio::test]
async fn test_a_limit_or_the_clock_inside_a_query_loses_none_of_its_pages() {
    let txs: Vec<_> = "abcdef".chars().zip(1i64..).map(|(d, i)| incoming(d, PINNED + i)).collect();
    for by_clock in [false, true] {
        let (url, chain, store) = settled_with(txs.clone()).await;
        chain.lock().unwrap().page = 2;
        // Two or three of the six are on the pages before this one.
        let real = chain.lock().unwrap().entries("to", "erc20", 0, PINNED).len();
        let page = ("erc20".to_string(), ((real + 3) / 2 * 2).to_string());
        faults(&chain, |f| if by_clock { f.slow_pages = vec![page] } else { f.limited_pages = vec![page] });
        let read = tap_with(&url, &store, HistoryBudgets { whole_read: Duration::from_millis(1500), ..quick() }).await;
        assert!(read.stopped.unwrap().contains(if by_clock { "the read used its time" } else { "HTTP 429" }));
        let y = year_2026(&store).await;
        assert!(y["backlog"].as_u64().unwrap() >= 2, "by_clock {by_clock}: {y}");
        assert_eq!(y["covered"]["to_block"], PINNED, "below the first not stored");
        // What it named is asked for, though the index no longer lists it.
        faults(&chain, |f| *f = Faults { unlisted: y["not_stored"].as_array().unwrap().iter().map(|n| n["tx_hash"].as_str().unwrap().to_string()).collect(), ..Default::default() });
        assert_eq!(tap(&url, &store).await, HistoryRead { stored: 6, stopped: None });
    }
}

#[tokio::test]
async fn test_a_page_that_never_comes_keeps_out_only_what_is_on_it() {
    // Six transfers to the wallet, two entries a page, and one page that is always refused.
    let (url, chain, store) = settled_with("abcdef".chars().zip(1i64..).map(|(d, i)| incoming(d, PINNED + i)).collect()).await;
    chain.lock().unwrap().page = 2;
    let real = chain.lock().unwrap().entries("to", "erc20", 0, PINNED).len();
    // Pages begin at even entries: this one holds the last of the six, or the last two.
    let key = (real + 5) / 2 * 2;
    faults(&chain, |f| f.refused_pages = vec![("erc20".to_string(), key.to_string())]);
    let read = tap(&url, &store).await;
    let came = key - real;
    assert_eq!((read.stored, came < 6), (came, true));
    assert!(read.stopped.unwrap().contains("2026: erc20 to the wallet not listed (the RPC answered with error -32000: this page is not available)"));
    let y = year_2026(&store).await;
    // The last block listed may go on in the page that did not come.
    assert_eq!((&y["covered"]["to_block"], &y["swept"], &y["checked_to_block"]), (&json!(PINNED + came as i64 - 1), &json!(false), &json!(PINNED + 100)));
    // A refusal on the first page takes nothing back.
    faults(&chain, |f| (f.refused_pages, f.refused) = (vec![], vec!["erc20".to_string()]));
    tap(&url, &store).await;
    assert_eq!(year_2026(&store).await["covered"]["to_block"], PINNED + came as i64 - 1);
    faults(&chain, |f| f.refused.clear());
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 6 - came, stopped: None });
}

#[tokio::test]
async fn test_an_entry_that_never_parses_keeps_out_only_itself() {
    let (url, chain, store) = settled_with("abc".chars().zip(1i64..).map(|(d, i)| incoming(d, PINNED + i)).collect()).await;
    faults(&chain, |f| f.garbled = [hash_with('b')].into());
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 2);
    assert!(read.stopped.unwrap().contains("is not of the category asked for (erc20)"));
    let y = year_2026(&store).await;
    assert_eq!((&y["swept"], &y["covered"]["to_block"]), (&json!(false), &json!(PINNED)), "not past the entry before it");
    faults(&chain, |f| f.garbled.clear());
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 1, stopped: None });
}

#[tokio::test]
async fn test_a_query_the_node_never_answers_does_not_keep_the_others_out() {
    let (url, chain) = node(real_txs(), Faults { silent: vec!["internal".to_string()], ..Default::default() }).await;
    let store = store_after_1255().await;
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 16);
    assert!(read.stopped.unwrap().contains("2026: internal to the wallet, internal from the wallet not listed (the node answered HTTP 500 and no JSON)"));
    faults(&chain, |f| f.silent.clear());
    tap(&url, &store).await;
    assert_eq!(year_2026(&store).await["eth"]["unexplained_wei"], "0");
}

#[tokio::test]
async fn test_a_closed_year_listed_again_in_part_is_not_done() {
    // The second listing of 2025 finds one more, then a page is refused.
    let txs: Vec<_> = "abcdef".chars().zip(1i64..).map(|(d, i)| incoming(d, 45_000_000 + i)).collect();
    let (url, chain) = node([real_txs(), txs].concat(), Faults { unlisted: [hash_with('a')].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    assert_eq!(tap(&url, &store).await.stored, 21);
    chain.lock().unwrap().page = 2;
    faults(&chain, |f| (f.unlisted, f.refused_pages) = (HashSet::new(), vec![("erc20".to_string(), "2".to_string())]));
    assert_eq!(tap(&url, &store).await.stored, 1);
    let of_2025 = |s: Value| s["years"].as_array().unwrap().iter().find(|y| y["year"] == 2025).unwrap().clone();
    let y = of_2025(status(&store).await);
    assert_eq!((&y["swept"], &y["listed_again"]["done"]), (&json!(true), &json!(false)));
    faults(&chain, |f| f.refused_pages = vec![]);
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    assert_eq!(of_2025(status(&store).await)["listed_again"]["done"], true);
}

#[tokio::test]
async fn test_a_transaction_the_index_put_in_another_block_is_not_given_up() {
    // The index names the block before its own, and the receipt is missing for one read.
    let (hash, block) = (hash_with('a'), 63_640_000);
    let mut txs = real_txs();
    txs.push(incoming('a', block));
    let (url, chain) = node(txs, Faults { no_receipt: [hash.clone()].into(), index_block: [(hash.clone(), block - 1)].into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    tap(&url, &store).await;
    faults(&chain, |f| f.unlisted = [hash.clone()].into());
    let read = tap(&url, &store).await;
    assert!(read.stopped.expect("the same evidence is asked for once more").contains("2026: 1 listed transaction not stored"));
    assert_eq!(year_2026(&store).await["not_on_chain"], json!([]));
    // The evidence twice, and it is let go; but its receipt is still asked for.
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    assert_eq!(year_2026(&store).await["not_on_chain"][0]["tx_hash"], hash);
    faults(&chain, |f| f.no_receipt.clear());
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 1, stopped: None });
    let y = year_2026(&store).await;
    assert_eq!((&y["not_on_chain"], &y["not_sent_by_the_wallet"]), (&json!([]), &json!(1)));
}

#[tokio::test]
async fn test_hashes_let_go_hold_nothing_open() {
    // Four that do not exist; another table names them too.
    let digits = ['a', 'b', 'c', 'd'];
    let hashes = digits.map(hash_with);
    let mut txs = real_txs();
    txs.extend(digits.map(|d| incoming(d, 63_640_000)));
    let (url, chain) = node(txs, Faults { no_receipt: hashes.clone().into(), ..Default::default() }).await;
    let store = store_after_1255().await;
    know(&store, &hashes);
    tap(&url, &store).await;
    chain.lock().unwrap().txs.truncate(16);
    for _ in 0..2 {
        tap(&url, &store).await;
    }
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    let s = status(&store).await;
    assert_eq!((s["years"][0]["not_on_chain"].as_array().unwrap().len(), &s["known_hashes"]["not_stored"]), (4, &json!([])));
    // Nor when the node refuses to speak of them.
    faults(&chain, |f| (f.no_receipt, f.refused_receipts) = (HashSet::new(), hashes.clone().into()));
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
}

#[tokio::test]
async fn test_the_count_and_the_balance_are_read_apart() {
    let (url, chain) = node(real_txs(), Faults { no_method: vec!["eth_getBalance".to_string()], ..Default::default() }).await;
    let store = store_after_1255().await;
    let read = tap(&url, &store).await;
    assert_eq!(read.stored, 16, "the failed one is found by its nonce");
    assert!(read.stopped.unwrap().contains("the balance at block 63700000: the RPC answered with error -32600"));
    let y = year_2026(&store).await;
    assert_eq!((&y["nonces"]["none_missing"], &y["checked_to_block"]), (&json!(true), &json!(PINNED)));
    assert_eq!((&y["eth"]["read"], &y["eth"]["unexplained_wei"], &y["eth"]["checked_to_block"]), (&json!(false), &Value::Null, &Value::Null));
    faults(&chain, |f| f.no_method.clear());
    assert_eq!(tap(&url, &store).await, HistoryRead { stored: 0, stopped: None });
    assert_eq!(year_2026(&store).await["eth"]["unexplained_wei"], "0");
    // The other way round, at a later block: each proof reaches as far as it was read.
    faults(&chain, |f| f.no_method = vec!["eth_getTransactionCount".to_string()]);
    chain.lock().unwrap().pinned = PINNED + 10;
    assert!(tap(&url, &store).await.stopped.unwrap().contains("the transaction count at block 63700010: the RPC"));
    let y = year_2026(&store).await;
    assert_eq!((&y["nonces"]["none_missing"], &y["checked_to_block"]), (&Value::Null, &json!(PINNED)));
    assert_eq!((&y["eth"]["unexplained_wei"], &y["eth"]["checked_to_block"]), (&json!("0"), &json!(PINNED + 10)));
    faults(&chain, |f| f.no_method = vec!["eth_getBalance".to_string()]);
    chain.lock().unwrap().pinned = PINNED + 20;
    tap(&url, &store).await;
    let y = year_2026(&store).await;
    assert_eq!((&y["nonces"]["none_missing"], &y["eth"]["unexplained_wei"]), (&json!(true), &Value::Null));
    assert_eq!(y["eth"]["text"], "Up to block 63700010: The change in the wallet's ETH equals what the stored transactions moved, less their fees. Blocks 63700011 to 63700020 are not checked.");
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
    assert_eq!((code, &body["read"]), (200, &json!({ "state": "finished", "stored": 0, "stopped": null })), "the closed years were listed again");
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
    // One that is listed in the first round only and does not exist.
    txs.push(incoming('9', 63_642_000));
    let (node_url, chain) = node(txs, Faults { unlisted: [known_hash.clone()].into(), no_receipt: [hash_of(1262), hash_with('9')].into(), asset: Some("SPAM\0\0".to_string()), ..Default::default() }).await;
    let (pg, mem) = (HistoryStore::Pg(db.clone()), store_after_1255().await);
    pg.save_year(WALLET, &the_past()).await.unwrap();
    if let HistoryStore::Mem(m) = &mem {
        m.lock().unwrap().known = vec![known_hash.clone()];
    }
    sqlx::query("INSERT INTO accumulation_candidates (wallet, tx_hash, state) VALUES ($1, $2, 'not_a_purchase')").bind(WALLET).bind(&known_hash).execute(&db).await.unwrap();
    // The same hash spelt without its prefix is the same transaction.
    sqlx::query("INSERT INTO accumulation_candidates (wallet, tx_hash, state) VALUES ($1, $2, 'not_a_purchase')").bind(WALLET).bind(known_hash[2..].to_uppercase()).execute(&db).await.unwrap();
    assert_eq!(pg.known_hashes(WALLET).await.unwrap(), vec![known_hash.clone()]);

    let without_clock = |mut s: Value| {
        s["last_read_at"] = Value::Null;
        s
    };
    for round in 0..3 {
        // The first round is held by a null receipt; the second ends the sweep; the third
        // lists the closed years again. Every symbol carries U+0000, which JSONB refuses.
        for store in [&pg, &mem] {
            tap(&node_url, store).await;
        }
        assert_eq!(pg.rows(WALLET).await.unwrap(), mem.rows(WALLET).await.unwrap(), "round {round}");
        assert_eq!(without_clock(status(&pg).await), without_clock(status(&mem).await), "round {round}");
        faults(&chain, |f| f.no_receipt.clear());
        chain.lock().unwrap().txs.retain(|(t, _)| t["hash"] != hash_with('9').as_str());
    }
    let s = status(&pg).await;
    assert_eq!((&s["years"][0]["not_on_chain"][0]["tx_hash"], &s["years"][0]["backlog"]), (&json!(hash_with('9')), &json!(0)));
    assert_eq!((&s["transactions"], &s["years"][0]["nonces"]["none_missing"], &s["years"][0]["eth"]["unexplained_wei"]), (&json!(18), &json!(true), &json!("0")));
    assert_eq!(s["known_hashes_the_index_missed"], json!([known_hash]));
    assert_eq!((&s["last_error"], &s["years"][1]["listed_again"]["done"], &s["known_hashes"]["checked_to_block"]), (&Value::Null, &json!(true), &json!(PINNED)));
    // What the database itself refuses is told apart from a database that is not there.
    let (mut receipt, tx) = { let t = altered(&real_tx(1256), 'f', FIRST_BLOCK, WALLET); (t.1, t.0) };
    receipt["symbol"] = json!("SPAM\0");
    let why = pg.insert(WALLET, &row(&(tx.clone(), receipt.clone())), &receipt, &tx).await.unwrap_err();
    assert_eq!(why.to_string(), "the database refused its row (SQLSTATE 22P05)");
    assert!(why.is::<RowRefused>());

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
    let (read_at, mem2) = (pg.scan(WALLET).await.unwrap().unwrap().last_read_at, HistoryStore::mem());
    pg.save_scan(WALLET, &ScanRow { pinned_block: None, last_error: Some("x".into()), last_stored: 0, last_read_at: Utc::now(), known: None }).await.unwrap();
    let kept = pg.scan(WALLET).await.unwrap().unwrap();
    assert_eq!((kept.pinned_block, kept.last_read_at, kept.known.map(|k| k.checked_to_block)), (Some(PINNED), read_at, Some(PINNED)), "the block and its read's time stay together");
    // With no block to keep, the time is the last try's; a block brings its own time.
    sqlx::query("DELETE FROM wallet_scan_state WHERE wallet = $1").bind(WALLET).execute(&db).await.unwrap();
    let at = |s: i64| Utc.timestamp_opt(1_800_000_000 + s, 0).unwrap();
    for (n, pinned, want) in [(1, None, (None, at(1))), (2, None, (None, at(2))), (3, Some(5), (Some(5), at(3))), (4, None, (Some(5), at(3))), (5, Some(6), (Some(6), at(5)))] {
        let s = ScanRow { pinned_block: pinned, last_error: None, last_stored: 0, last_read_at: at(n), known: None };
        for store in [&pg, &mem2] {
            store.save_scan(WALLET, &s).await.unwrap();
            let kept = store.scan(WALLET).await.unwrap().unwrap();
            assert_eq!((kept.pinned_block, kept.last_read_at), want, "try {n}");
        }
    }
    cleanup(db).await;
}
