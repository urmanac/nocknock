//! The wallet's transaction inventory (#56), the pure part: the transfer index's request
//! and answer, what makes a transaction storable, its fee, and what the stored rows prove.
//!
//! Its first reader is the cross-check of #186, which will say "Koinly has no row for X"
//! and "X has no row on-chain". A gap nobody is told about is therefore the worst failure
//! here: a page that does not parse is an error and never a shorter list, a hash that
//! could not be stored holds its cursor, and the status names what is missing.
//!
//! What proves completeness:
//!   - sent by the wallet: the account's nonce. eth_getTransactionCount at a block is the
//!     number of nonces used, so every nonce below it must be held (`missing_nonces`).
//!   - ETH: the balance. Its change over a year must equal what the stored transactions
//!     moved, less their fees (`eth_check`).
//!   - tokens and NFTs others sent to the wallet: nothing does. The status says so.
//!
//! No network, no database and no clock here.
use crate::records::{hex_field, logs_of, receipt_log_time};
use crate::*;
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) const HISTORY_NETWORK: &str = "base";
/// The index's categories, each its own query, so that a node that refuses one is still
/// read for the others.
pub(crate) const INDEX_CATEGORIES: [&str; 5] = ["external", "internal", "erc20", "erc721", "erc1155"];
/// `to`: what reached the wallet. `from`: what left it, and every call it sent.
pub(crate) const INDEX_DIRECTIONS: [&str; 2] = ["to", "from"];
/// The most the index returns in one page.
pub(crate) const INDEX_PAGE_SIZE: usize = 1000;
/// How many unstorable hashes a year names; `backlog` counts all of them.
pub(crate) const NOT_STORED_LISTED: usize = 50;
/// The OP Stack's deposit transaction (sent from L1): it pays no L2 or L1 fee.
const DEPOSIT_TX_TYPE: &str = "0x7e";

// ---------------- The transfer index ----------------

/// `alchemy_getAssetTransfers` for one direction and category, oldest first. Zero-value
/// transfers are asked for: an approval is a call that moves no ETH, and the index leaves
/// it out by default. No contract filter: every token counts, wanted or not. Pure.
pub(crate) fn index_params(wallet: &str, direction: &str, category: &str, from: i64, to: i64, page_key: Option<&str>) -> Value {
    let mut p = json!({
        "fromBlock": format!("0x{from:x}"),
        "toBlock": format!("0x{to:x}"),
        "category": [category],
        "withMetadata": false,
        "excludeZeroValue": false,
        "order": "asc",
        "maxCount": format!("0x{INDEX_PAGE_SIZE:x}"),
    });
    p[if direction == "to" { "toAddress" } else { "fromAddress" }] = json!(wallet);
    if let Some(key) = page_key {
        p["pageKey"] = json!(key);
    }
    json!([p])
}

/// One transfer as the index states it. The hash and block are hints until the receipt
/// is read; the entry is kept as answered.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IndexEntry {
    pub(crate) tx_hash: String,
    pub(crate) block: i64,
    pub(crate) entry: Value,
}

fn lc(s: &str) -> String {
    s.trim().to_lowercase()
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(lc)
}

/// What tells two entries of one transaction apart: the index's own id, or the whole
/// entry where it gives none. Pure.
pub(crate) fn entry_key(entry: &Value) -> String {
    text(entry, "uniqueId").filter(|s| !s.is_empty()).unwrap_or_else(|| entry.to_string())
}

/// Parse the `result` of one page: its entries and the next page's key. Every entry must
/// be of the category and wallet asked for, inside the blocks asked for, and in ascending
/// order, because the cursor rests on that order. Anything else is an error. Pure.
pub(crate) fn parse_index_page(
    result: &Value,
    wallet: &str,
    direction: &str,
    category: &str,
    blocks: (i64, i64),
) -> std::result::Result<(Vec<IndexEntry>, Option<String>), String> {
    let transfers = result.get("transfers").and_then(|t| t.as_array()).ok_or("the index's answer has no transfers array")?;
    let mut out: Vec<IndexEntry> = Vec::with_capacity(transfers.len());
    let mut last = blocks.0;
    for (i, t) in transfers.iter().enumerate() {
        let tx_hash = text(t, "hash").filter(|h| is_valid_tx_hash(h)).ok_or_else(|| format!("transfer {i} has no transaction hash"))?;
        let block = hex_field(t, "blockNum").ok_or_else(|| format!("transfer {i} has no block number"))?;
        if text(t, "category").as_deref() != Some(category) {
            return Err(format!("transfer {i} is not of the category asked for ({category})"));
        }
        if text(t, direction).as_deref() != Some(lc(wallet).as_str()) {
            return Err(format!("transfer {i} is not {direction} the wallet"));
        }
        if block < last || block > blocks.1 {
            return Err(format!("transfer {i} is out of order or outside the blocks asked for"));
        }
        last = block;
        out.push(IndexEntry { tx_hash, block, entry: t.clone() });
    }
    let page_key = result.get("pageKey").and_then(|k| k.as_str()).filter(|k| !k.is_empty()).map(str::to_string);
    Ok((out, page_key))
}

// ---------------- One transaction ----------------

/// A row of `wallet_transactions` without the two stored answers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TxRow {
    pub(crate) tx_hash: String,
    pub(crate) block: i64,
    pub(crate) block_hash: String,
    pub(crate) tx_index: i32,
    pub(crate) at: DateTime<Utc>,
    pub(crate) time_source: String,
    pub(crate) succeeded: bool,
    pub(crate) from: String,
    pub(crate) to: Option<String>,
    pub(crate) nonce: i64,
    pub(crate) value_wei: u128,
    pub(crate) gas_used: u128,
    pub(crate) gas_price_wei: u128,
    pub(crate) l1_fee_wei: Option<u128>,
    pub(crate) operator_fee_stated: bool,
    pub(crate) found_by: String,
    pub(crate) index_transfers: Vec<Value>,
}

/// Why a transaction was not stored.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NotStorable {
    /// Neither the logs nor the transaction states the block's time: read the header.
    NeedsHeader { block: i64, block_hash: String },
    /// In words. The hash stays in the backlog and is asked for again on the next read.
    Because(String),
}

fn hex_u128(v: &Value, key: &str) -> Option<u128> {
    let h = v.get(key)?.as_str()?.strip_prefix("0x")?;
    u128::from_str_radix(h, 16).ok()
}

/// Read a row out of a receipt and a transaction, or say why it is not stored. The two
/// answers must be of the hash asked for and of one block, at or below the block the read
/// is pinned to, and that block must be the one the index named: a reorganised chain, or
/// a node that has not caught up, shows as a disagreement here. Pure.
pub(crate) fn read_row(
    hash: &str,
    index_block: Option<i64>,
    pinned: i64,
    receipt: &Value,
    tx: &Value,
    header_time: Option<DateTime<Utc>>,
) -> std::result::Result<TxRow, NotStorable> {
    let because = |s: String| NotStorable::Because(s);
    if receipt.is_null() {
        return Err(because("the node has no receipt for it".to_string()));
    }
    if tx.is_null() {
        return Err(because("the node has the receipt and not the transaction".to_string()));
    }
    let want = |v: Option<String>, what: &str| v.ok_or_else(|| because(format!("{what} cannot be read")));
    let hash = lc(hash);
    if text(receipt, "transactionHash").as_deref() != Some(hash.as_str()) || text(tx, "hash").as_deref() != Some(hash.as_str()) {
        return Err(because("the node answered with another transaction".to_string()));
    }
    let block = hex_field(receipt, "blockNumber").ok_or_else(|| because("the receipt's block number cannot be read".to_string()))?;
    let block_hash = want(text(receipt, "blockHash"), "the receipt's block hash")?;
    if text(tx, "blockHash").as_deref() != Some(block_hash.as_str()) {
        return Err(because("the receipt and the transaction name different blocks".to_string()));
    }
    if logs_of(receipt).iter().any(|l| l.get("removed").and_then(|r| r.as_bool()) == Some(true)) {
        return Err(because("the receipt's logs were removed by a chain reorganisation".to_string()));
    }
    if let Some(listed) = index_block.filter(|b| *b != block) {
        return Err(because(format!("the index lists it in block {listed} and its receipt names block {block}")));
    }
    if block > pinned {
        return Err(because(format!("its receipt names block {block}, above the finalized block {pinned} this read is pinned to")));
    }
    let succeeded = match text(receipt, "status").as_deref() {
        Some("0x1") => true,
        Some("0x0") => false,
        _ => return Err(because("the receipt's status cannot be read".to_string())),
    };
    let number = |v: &Value, key: &str| hex_u128(v, key).ok_or_else(|| because(format!("{key} cannot be read")));
    let tx_time = hex_field(tx, "blockTimestamp").and_then(|t| Utc.timestamp_opt(t, 0).single());
    let (at, time_source) = match (receipt_log_time(receipt), tx_time, header_time) {
        (Some(a), Some(b), _) if a != b => return Err(because("the receipt's logs and the transaction state different times".to_string())),
        (Some(t), _, _) => (t, "receipt_logs"),
        (None, Some(t), _) => (t, "transaction"),
        (None, None, Some(t)) => (t, "header"),
        (None, None, None) => return Err(NotStorable::NeedsHeader { block, block_hash }),
    };
    let deposit = text(receipt, "type").as_deref() == Some(DEPOSIT_TX_TYPE);
    let l1_fee_wei = match receipt.get("l1Fee") {
        None | Some(Value::Null) => deposit.then_some(0),
        Some(_) => Some(number(receipt, "l1Fee")?),
    };
    let operator_fee_stated =
        ["operatorFeeScalar", "operatorFeeConstant"].iter().any(|k| receipt.get(*k).is_some_and(|v| !v.is_null()) && hex_u128(receipt, k) != Some(0));
    Ok(TxRow {
        tx_index: hex_field(receipt, "transactionIndex")
            .and_then(|i| i32::try_from(i).ok())
            .ok_or_else(|| because("transactionIndex cannot be read".to_string()))?,
        from: want(text(receipt, "from"), "the sender")?,
        to: text(receipt, "to"),
        nonce: hex_field(tx, "nonce").ok_or_else(|| because("nonce cannot be read".to_string()))?,
        value_wei: number(tx, "value")?,
        gas_used: number(receipt, "gasUsed")?,
        gas_price_wei: number(receipt, "effectiveGasPrice")?,
        tx_hash: hash,
        block,
        block_hash,
        at,
        time_source: time_source.to_string(),
        succeeded,
        l1_fee_wei,
        operator_fee_stated,
        found_by: "index".to_string(),
        index_transfers: Vec::new(),
    })
}

/// True when the wallet sent or received the transaction, or a log of it names the wallet.
/// For a hash this database held and the index did not list. Pure.
pub(crate) fn names_wallet(receipt: &Value, wallet: &str) -> bool {
    let w = lc(wallet);
    let bare = w.trim_start_matches("0x");
    ["from", "to"].iter().any(|k| text(receipt, k).as_deref() == Some(w.as_str()))
        || logs_of(receipt).iter().any(|l| {
            let in_topics = l.get("topics").and_then(|t| t.as_array()).is_some_and(|t| t.iter().any(|x| x.as_str().is_some_and(|s| lc(s).ends_with(bare))));
            in_topics || text(l, "data").is_some_and(|d| d.contains(bare))
        })
}

impl TxRow {
    pub(crate) fn sent_by(&self, wallet: &str) -> bool {
        self.from == lc(wallet)
    }

    /// What the sender paid: gasUsed × effectiveGasPrice + l1Fee. None when the receipt
    /// states no L1 fee, or states an operator fee, whose formula has changed between
    /// upgrades: an unknown fee is said to be unknown.
    pub(crate) fn fee_wei(&self) -> Option<u128> {
        if self.operator_fee_stated {
            return None;
        }
        self.gas_used.checked_mul(self.gas_price_wei)?.checked_add(self.l1_fee_wei?)
    }

    /// Add the entries not held yet. True when there was one.
    pub(crate) fn absorb(&mut self, entries: &[Value]) -> bool {
        let mut held: BTreeSet<String> = self.index_transfers.iter().map(entry_key).collect();
        let before = self.index_transfers.len();
        for e in entries {
            if held.insert(entry_key(e)) {
                self.index_transfers.push(e.clone());
            }
        }
        self.index_transfers.len() > before
    }

    /// What a transaction the wallet did not send did to it. It is a statement of who
    /// sent it and never a judgement of what it is worth: nothing is hidden for it.
    pub(crate) fn mark(&self, wallet: &str) -> Option<&'static str> {
        if self.sent_by(wallet) {
            return None;
        }
        let w = lc(wallet);
        let side = |k: &str| self.index_transfers.iter().any(|e| text(e, k).as_deref() == Some(w.as_str()));
        Some(match (side("to"), side("from")) {
            (true, false) => "incoming_not_sent_by_the_wallet",
            (false, true) => "outgoing_not_sent_by_the_wallet",
            _ => "not_sent_by_the_wallet",
        })
    }

    /// What this transaction did to the wallet's ETH, in wei: the value sent or received,
    /// ETH moved inside contract calls as the index lists it, and the fee when the wallet
    /// sent it. A failed transaction moves nothing and pays its fee. None when a part
    /// cannot be read.
    pub(crate) fn eth_change_wei(&self, wallet: &str) -> Option<i128> {
        let w = lc(wallet);
        let mut change = 0i128;
        if self.succeeded {
            let value = i128::try_from(self.value_wei).ok()?;
            change += i128::from(self.to.as_deref() == Some(w.as_str())) * value - i128::from(self.from == w) * value;
            for e in self.index_transfers.iter().filter(|e| text(e, "category").as_deref() == Some("internal")) {
                let v = e.pointer("/rawContract/value").and_then(|v| v.as_str())?.strip_prefix("0x")?;
                let v = i128::from_str_radix(v, 16).ok()?;
                change += i128::from(text(e, "to").as_deref() == Some(w.as_str())) * v - i128::from(text(e, "from").as_deref() == Some(w.as_str())) * v;
            }
        }
        if self.from == w {
            change = change.checked_sub(i128::try_from(self.fee_wei()?).ok()?)?;
        }
        Some(change)
    }
}

// ---------------- The scan's own rows ----------------

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CursorRow {
    pub(crate) year: i32,
    pub(crate) direction: String,
    pub(crate) category: String,
    pub(crate) through: i64,
    pub(crate) listed_late: i32,
    pub(crate) last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct YearRow {
    pub(crate) year: i32,
    pub(crate) first_block: i64,
    /// None while the year is open.
    pub(crate) last_block: Option<i64>,
    pub(crate) checked_block: Option<i64>,
    pub(crate) nonce_start: Option<i64>,
    pub(crate) nonce_end: Option<i64>,
    pub(crate) balance_start_wei: Option<u128>,
    pub(crate) balance_end_wei: Option<u128>,
    /// (nonce, block): used there by no transaction the wallet sent.
    pub(crate) nonces_without_transaction: Vec<(i64, i64)>,
    pub(crate) backlog: i32,
    pub(crate) not_stored: Vec<Value>,
    pub(crate) check_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScanRow {
    pub(crate) pinned_block: Option<i64>,
    pub(crate) last_error: Option<String>,
    pub(crate) last_stored: i32,
    pub(crate) last_read_at: DateTime<Utc>,
}

// ---------------- What the rows prove ----------------

/// The nonces in `start..end` that are neither held nor known to be used by no
/// transaction. Pure.
pub(crate) fn missing_nonces(start: i64, end: i64, held: &BTreeSet<i64>, without_tx: &[(i64, i64)]) -> Vec<i64> {
    (start..end).filter(|n| !held.contains(n) && !without_tx.iter().any(|(m, _)| m == n)).collect()
}

/// Consecutive numbers as ranges, so that a year barely begun is one line. Pure.
pub(crate) fn as_ranges(ns: &[i64]) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for n in ns {
        match out.last_mut() {
            Some((_, to)) if *to + 1 == *n => *to = *n,
            _ => out.push((*n, *n)),
        }
    }
    out
}

fn ranges_text(r: &[(i64, i64)]) -> String {
    let shown: Vec<String> = r.iter().take(20).map(|(a, b)| if a == b { a.to_string() } else { format!("{a} to {b}") }).collect();
    let more = r.len().saturating_sub(20);
    if more > 0 { format!("{} and {more} more ranges", shown.join(", ")) } else { shown.join(", ") }
}

/// The balance's change over a year less what the stored transactions explain, in wei.
/// Zero when every movement of ETH is accounted for. None when a part is not read. Pure.
pub(crate) fn eth_check(year: &YearRow, rows: &[&TxRow], wallet: &str) -> Option<i128> {
    let change = i128::try_from(year.balance_end_wei?).ok()? - i128::try_from(year.balance_start_wei?).ok()?;
    rows.iter().try_fold(change, |left, r| left.checked_sub(r.eth_change_wei(wallet)?))
}

/// What no check on the chain can prove, said with every status.
pub(crate) const NOT_PROVED: [&str; 3] = [
    "Tokens and NFTs that other addresses sent to the wallet are found only through the node's transfer index. Nothing on the chain counts them, so none missing cannot be proved. listed_late says how often the index listed one after its block had been read.",
    "ETH paid to the wallet inside a contract call is not in a receipt. It is taken from the index (category internal). The balance check would show a missing one as unexplained ETH; it cannot say which transaction it was in, and two errors of equal size would cancel.",
    "A transaction that others sent and that moved no token, NFT or ETH of the wallet is not looked for.",
];

fn year_status(y: &YearRow, rows: &[TxRow], cursors: &[CursorRow], wallet: &str, pinned: Option<i64>) -> Value {
    let end = y.last_block.or(pinned).unwrap_or(y.first_block - 1);
    let inside: Vec<&TxRow> = rows.iter().filter(|r| r.block >= y.first_block && r.block <= y.last_block.unwrap_or(i64::MAX)).collect();
    let mut by = Vec::new();
    let mut covered_to = i64::MAX;
    for d in INDEX_DIRECTIONS {
        for c in INDEX_CATEGORIES {
            let cur = cursors.iter().find(|k| k.year == y.year && k.direction == d && k.category == c);
            let through = cur.map_or(y.first_block - 1, |k| k.through);
            covered_to = covered_to.min(through);
            by.push(json!({
                "direction": d, "category": c, "through_block": through, "finished": through >= end,
                "listed_late": cur.map_or(0, |k| k.listed_late), "last_error": cur.and_then(|k| k.last_error.clone()),
            }));
        }
    }
    let swept = covered_to >= end && y.backlog == 0;
    let sent: Vec<&&TxRow> = inside.iter().filter(|r| r.sent_by(wallet)).collect();
    let failed = sent.iter().filter(|r| !r.succeeded).count();

    let checked: Vec<&TxRow> = inside.iter().filter(|r| y.checked_block.is_some_and(|b| r.block <= b)).copied().collect();
    let held: BTreeSet<i64> = checked.iter().filter(|r| r.sent_by(wallet)).map(|r| r.nonce).collect();
    let nonces = match (y.nonce_start, y.nonce_end) {
        (Some(a), Some(b)) => {
            let missing = missing_nonces(a, b, &held, &y.nonces_without_transaction);
            let ranges = as_ranges(&missing);
            let outside: Vec<i64> = held.iter().copied().filter(|n| *n < a || *n >= b).collect();
            let text = if a == b && outside.is_empty() {
                "The wallet sent nothing in these blocks.".to_string()
            } else if missing.is_empty() && outside.is_empty() {
                format!("Every nonce from {a} to {} is accounted for: no transaction the wallet sent is missing.", b - 1)
            } else if !missing.is_empty() {
                format!("{} transactions the wallet sent are missing: nonces {}.", missing.len(), ranges_text(&ranges))
            } else {
                "Stored transactions carry nonces outside this year's count: the year's edges and the rows disagree.".to_string()
            };
            json!({
                "read": true, "from": a, "to": b - 1, "expected": b - a, "held": held.len(),
                "missing_count": missing.len(),
                "missing": ranges.iter().map(|(f, t)| json!({ "from": f, "to": t })).collect::<Vec<_>>(),
                "used_by_no_transaction": y.nonces_without_transaction.iter().map(|(n, b)| json!({ "nonce": n, "block": b })).collect::<Vec<_>>(),
                "outside": outside,
                "none_missing": missing.is_empty() && outside.is_empty(),
                "text": text,
            })
        }
        _ => json!({ "read": false, "none_missing": null, "text": "The wallet's transaction count was not read for this year, so nothing proves that none is missing." }),
    };
    let unexplained = eth_check(y, &checked, wallet);
    let eth = json!({
        "read": y.balance_start_wei.is_some() && y.balance_end_wei.is_some(),
        "balance_start_wei": y.balance_start_wei.map(|v| v.to_string()),
        "balance_end_wei": y.balance_end_wei.map(|v| v.to_string()),
        "unexplained_wei": unexplained.map(|v| v.to_string()),
        "text": match unexplained {
            Some(0) => "The change in the wallet's ETH equals what the stored transactions moved, less their fees.".to_string(),
            Some(u) => format!("{u} wei of the change in the wallet's ETH is not explained by the stored transactions."),
            None => "Not computed: a balance or a fee was not read.".to_string(),
        },
    });
    json!({
        "year": y.year,
        "first_block": y.first_block,
        "last_block": y.last_block,
        "open": y.last_block.is_none(),
        "transactions": inside.len(),
        "sent_by_the_wallet": sent.len(),
        "failed": failed,
        "not_sent_by_the_wallet": inside.len() - sent.len(),
        "not_listed_by_the_index": inside.iter().filter(|r| r.found_by != "index").count(),
        "covered": if covered_to >= y.first_block { json!({ "from_block": y.first_block, "to_block": covered_to }) } else { Value::Null },
        "swept": swept,
        "cursors": by,
        "checked_to_block": y.checked_block,
        "nonces": nonces,
        "eth": eth,
        "backlog": y.backlog,
        "not_stored": y.not_stored,
        "last_error": y.check_error,
    })
}

/// The body of GET /v1/history/status: per year, what is stored, which blocks were read,
/// what is missing and what cannot be proved. There is no single "complete" flag, because
/// its three parts are proved by different means or not at all. Pure.
pub(crate) fn history_status(wallet: &str, first_year: i32, rows: &[TxRow], years: &[YearRow], cursors: &[CursorRow], scan: Option<&ScanRow>) -> Value {
    let pinned = scan.and_then(|s| s.pinned_block);
    let reaches_the_first_block = years.iter().any(|y| y.first_block == 0);
    // In the order they are read: the configured year first, later ones, then back.
    let mut ordered: Vec<&YearRow> = years.iter().collect();
    ordered.sort_by_key(|y| if y.year >= first_year { (0, y.year) } else { (1, -y.year) });
    let first = rows.iter().min_by_key(|r| (r.block, r.tx_index));
    json!({
        "network": HISTORY_NETWORK,
        "wallet": lc(wallet),
        "status": if scan.is_none() { "not_read" } else { "read" },
        "first_year": first_year,
        "transactions": rows.len(),
        "pinned_block": pinned,
        "last_read_at": scan.map(|s| s.last_read_at.to_rfc3339()),
        "last_stored": scan.map(|s| s.last_stored),
        "last_error": scan.and_then(|s| s.last_error.clone()),
        "reaches_the_first_block": reaches_the_first_block,
        "earliest_transaction": first.map(|r| json!({ "tx_hash": r.tx_hash, "block": r.block, "at": r.at.to_rfc3339() })),
        "known_hashes_the_index_missed": rows.iter().filter(|r| r.found_by == "known_hash").map(|r| r.tx_hash.clone()).collect::<Vec<_>>(),
        "years": ordered.iter().map(|y| year_status(y, rows, cursors, wallet, pinned)).collect::<Vec<_>>(),
        "years_are": "UTC, by block time",
        "not_proved": NOT_PROVED,
    })
}

/// One transaction as GET /v1/history/transactions lists it. `raw` adds the two stored
/// answers. Pure.
pub(crate) fn listed_row(r: &TxRow, wallet: &str, raw: Option<&(Value, Value)>) -> Value {
    let w = lc(wallet);
    let transfers: Vec<Value> = r
        .index_transfers
        .iter()
        .map(|e| {
            let side = |k: &str| text(e, k).as_deref() == Some(w.as_str());
            json!({ "direction": match (side("to"), side("from")) { (true, true) => "self", (true, false) => "in", _ => "out" }, "entry": e })
        })
        .collect();
    let fee = r.fee_wei();
    let mut out = json!({
        "tx_hash": r.tx_hash,
        "block": r.block,
        "tx_index": r.tx_index,
        "at": r.at.to_rfc3339(),
        "time_source": r.time_source,
        "status": if r.succeeded { "succeeded" } else { "failed" },
        "from": r.from,
        "to": r.to,
        "nonce": r.nonce,
        "sent_by_the_wallet": r.sent_by(wallet),
        "mark": r.mark(wallet),
        "value_wei": r.value_wei.to_string(),
        "fee": {
            "gas_used": r.gas_used.to_string(),
            "effective_gas_price_wei": r.gas_price_wei.to_string(),
            "l1_fee_wei": r.l1_fee_wei.map(|v| v.to_string()),
            "total_wei": fee.map(|v| v.to_string()),
            "paid_by_the_wallet": r.sent_by(wallet),
            "note": if fee.is_some() { Value::Null } else if r.operator_fee_stated {
                json!("the receipt states an operator fee, which is not computed here")
            } else {
                json!("the receipt states no L1 fee")
            },
        },
        "index_transfers": transfers,
        "found_by": r.found_by,
    });
    if let Some((receipt, tx)) = raw {
        out["receipt"] = receipt.clone();
        out["transaction"] = tx.clone();
    }
    out
}
