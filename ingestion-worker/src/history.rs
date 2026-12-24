//! The wallet's transaction inventory (#56), the pure part: the transfer index's request
//! and answer, what makes a transaction storable, its fee, and what the stored rows prove.
//!
//! Its first reader is the cross-check of #186, which will say "Koinly has no row for X"
//! and "X has no row on-chain". A gap nobody is told about is therefore the worst failure
//! here: a page that does not parse is an error and never a shorter list, a hash the index
//! named once is stored or named, and one that is not stored holds its cursor.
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
use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};
use serde_json::Value;
use sha3::Keccak256;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const HISTORY_NETWORK: &str = "base";
/// The index's categories, each its own query, so that a node that refuses one is still
/// read for the others.
pub(crate) const INDEX_CATEGORIES: [&str; 5] = ["external", "internal", "erc20", "erc721", "erc1155"];
/// `to`: what reached the wallet. `from`: what left it, and every call it sent.
pub(crate) const INDEX_DIRECTIONS: [&str; 2] = ["to", "from"];
/// The most the index returns in one page.
pub(crate) const INDEX_PAGE_SIZE: usize = 1000;
/// How many hashes not stored a year names; `backlog` counts all of them.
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

/// `v` as PostgreSQL's JSONB can hold it: U+0000 becomes U+2400 (its visible symbol). True
/// when there was one. A token's symbol is a stranger's text, and one such character would
/// otherwise have the database refuse the row. Pure.
fn without_nul(v: &Value) -> (Value, bool) {
    let clean = |s: &str| (s.replace('\0', "\u{2400}"), s.contains('\0'));
    let mut had = false;
    let out = match v {
        Value::String(s) => {
            let (s, h) = clean(s);
            had = h;
            Value::String(s)
        }
        Value::Array(a) => a.iter().map(|x| { let (x, h) = without_nul(x); had |= h; x }).collect(),
        Value::Object(o) => o
            .iter()
            .map(|(k, x)| {
                let ((k, hk), (x, hx)) = (clean(k), without_nul(x));
                had |= hk || hx;
                (k, x)
            })
            .collect::<serde_json::Map<_, _>>()
            .into(),
        other => other.clone(),
    };
    (out, had)
}

/// One page of the index.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IndexPage {
    /// Every entry that can be read, those after a fault included: the index named them, and
    /// it may leave them out the next time.
    pub(crate) entries: Vec<IndexEntry>,
    /// The block of the last entry before the first fault. The cursor may rest on nothing
    /// after it.
    pub(crate) in_order_to: i64,
    /// The next page's key, or the first fault: then the page is not a whole one.
    pub(crate) next: std::result::Result<Option<String>, String>,
}

/// Parse the `result` of one page. Every entry must be of the category and wallet asked for,
/// inside the blocks asked for, and not below the one before it (`last` of the page before),
/// because the cursor rests on that order. A key that is not text is a fault too: read as
/// "no key" it would end the list early. An entry whose text held U+0000 is kept with
/// `nul_replaced`. Pure.
pub(crate) fn parse_index_page(result: &Value, wallet: &str, direction: &str, category: &str, blocks: (i64, i64), last: i64) -> IndexPage {
    let mut page = IndexPage { entries: Vec::new(), in_order_to: last, next: Ok(None) };
    let Some(transfers) = result.get("transfers").and_then(|t| t.as_array()) else {
        page.next = Err("the index's answer has no transfers array".to_string());
        return page;
    };
    page.next = match result.get("pageKey") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(k)) => Ok(Some(k.clone()).filter(|k| !k.is_empty())),
        Some(_) => Err("the index's key for the next page cannot be read".to_string()),
    };
    let mut fault = None;
    for (i, t) in transfers.iter().enumerate() {
        let why = match index_entry(t, wallet, direction, category, blocks) {
            Ok(e) => {
                let in_order = e.block >= page.in_order_to;
                if in_order && fault.is_none() {
                    page.in_order_to = e.block;
                }
                page.entries.push(e);
                if in_order { continue } else { "is out of order".to_string() }
            }
            Err(why) => why,
        };
        fault.get_or_insert(format!("transfer {i} {why}"));
    }
    if let Some(why) = fault {
        page.next = Err(why);
    }
    page
}

fn index_entry(t: &Value, wallet: &str, direction: &str, category: &str, blocks: (i64, i64)) -> std::result::Result<IndexEntry, String> {
    let tx_hash = text(t, "hash").filter(|h| is_valid_tx_hash(h)).ok_or("has no transaction hash")?;
    let block = hex_field(t, "blockNum").ok_or("has no block number")?;
    if text(t, "category").as_deref() != Some(category) {
        return Err(format!("is not of the category asked for ({category})"));
    }
    if text(t, direction).as_deref() != Some(lc(wallet).as_str()) {
        return Err(format!("is not {direction} the wallet"));
    }
    if block < blocks.0 || block > blocks.1 {
        return Err("is outside the blocks asked for".to_string());
    }
    let (mut entry, replaced) = without_nul(t);
    if replaced {
        entry["nul_replaced"] = json!(true);
    }
    Ok(IndexEntry { tx_hash, block, entry })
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

// ---------------- One block, for a nonce nobody holds ----------------

/// (nonce, hash) of what the wallet sent in a block asked for with its transactions. None
/// when it is another block or any entry cannot be read: "not there" may only be said of a
/// block read whole. Pure.
pub(crate) fn sent_in_block(block: &Value, number: i64, wallet: &str) -> Option<Vec<(i64, String)>> {
    if hex_field(block, "number") != Some(number) {
        return None;
    }
    let mut mine = Vec::new();
    for t in block.get("transactions")?.as_array()? {
        let (from, hash) = (text(t, "from")?, text(t, "hash").filter(|h| is_valid_tx_hash(h))?);
        if from == lc(wallet) {
            mine.push((hex_field(t, "nonce")?, hash));
        }
    }
    Some(mine)
}

/// True when a block asked for with its transactions' hashes does not hold this one. False
/// when it is another block, an entry is not a hash, or the list is empty: each block of
/// Base begins with a deposit from L1, so an empty one was not read whole. Pure.
pub(crate) fn block_lacks(block: &Value, number: i64, hash: &str) -> bool {
    let Some(all) = block.get("transactions").and_then(|t| t.as_array()) else { return false };
    let is_another = |t: &Value| t.as_str().map(lc).is_some_and(|h| is_valid_tx_hash(&h) && h != lc(hash));
    hex_field(block, "number") == Some(number) && !all.is_empty() && all.iter().all(is_another)
}

/// Who signed an EIP-7702 authorization: the key recovered from
/// keccak256(0x05 ‖ rlp([chain_id, address, nonce])). Pure.
pub(crate) fn authorization_signer(a: &Value) -> Option<String> {
    let int = |v: u128| -> Vec<u8> {
        let bytes: Vec<u8> = v.to_be_bytes().into_iter().skip_while(|b| *b == 0).collect();
        match bytes[..] {
            [b] if b < 0x80 => bytes,
            _ => [vec![0x80 + bytes.len() as u8], bytes].concat(),
        }
    };
    let word = |k: &str| -> Option<Vec<u8>> { hex::decode(format!("{:0>64}", a.get(k)?.as_str()?.strip_prefix("0x")?)).ok() };
    let address = hex::decode(text(a, "address")?.strip_prefix("0x")?).ok().filter(|b| b.len() == 20)?;
    let items = [int(hex_u128(a, "chainId")?), vec![0x94], address, int(hex_u128(a, "nonce")?)].concat();
    let digest = Keccak256::digest([vec![0x05, 0xc0 + items.len() as u8], items].concat());
    let signature = Signature::from_slice(&[word("r")?, word("s")?].concat()).ok()?;
    let recovery = RecoveryId::from_byte(u8::try_from(hex_u128(a, "yParity")?).ok()?)?;
    let key = VerifyingKey::recover_from_prehash(&digest, &signature, recovery).ok()?;
    Some(format!("0x{}", hex::encode(&Keccak256::digest(&key.to_encoded_point(false).as_bytes()[1..])[12..])))
}

/// True when the block holds an authorization the wallet signed for this nonce: the one
/// proof taken here that no transaction of its own used it. It is not the only way: under
/// EIP-7702, code the wallet delegated to that runs CREATE or CREATE2 in the account raises
/// its count too. Such a nonce stays missing, for no block shows it. Pure.
pub(crate) fn authorized_in_block(block: &Value, wallet: &str, nonce: i64) -> bool {
    let lists = block.get("transactions").and_then(|t| t.as_array()).into_iter().flatten().filter_map(|t| t.get("authorizationList")?.as_array());
    lists.flatten().any(|a| hex_field(a, "nonce") == Some(nonce) && authorization_signer(a).as_deref() == Some(lc(wallet).as_str()))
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

/// A hash the index listed that is not stored. Kept until it is stored or let go.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Unstored {
    pub(crate) tx_hash: String,
    pub(crate) block: i64,
    /// None: the read ended before it was asked for.
    pub(crate) reason: Option<String>,
    /// The last listing of its blocks left it out.
    #[serde(default)]
    pub(crate) unlisted: bool,
    /// A read found no receipt for it, and its block, read whole, without it. The next one
    /// that finds the same lets it go.
    #[serde(default)]
    pub(crate) absent: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct CursorRow {
    pub(crate) year: i32,
    pub(crate) direction: String,
    pub(crate) category: String,
    pub(crate) through: i64,
    /// The furthest block a listing has reached. Beyond `through` while a hash holds that.
    pub(crate) listed_to: i64,
    pub(crate) listed_late: i32,
    pub(crate) last_error: Option<String>,
    /// How often it was listed up to the end of its blocks, and the time of the finalized
    /// block the last such listing was read at.
    pub(crate) listings: i32,
    pub(crate) listed_at: Option<DateTime<Utc>>,
    /// The year is closed, and a whole listing made after `listed_again_from` brought
    /// nothing new. Until then a read lists it again.
    pub(crate) settled: bool,
    pub(crate) unstored: Vec<Unstored>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct YearRow {
    pub(crate) year: i32,
    pub(crate) first_block: i64,
    /// None while the year is open.
    pub(crate) last_block: Option<i64>,
    /// Where `nonce_end` was read, and `balance_end_wei`: a node can give one and not the other.
    pub(crate) checked_block: Option<i64>,
    pub(crate) balance_block: Option<i64>,
    pub(crate) nonce_start: Option<i64>,
    pub(crate) nonce_end: Option<i64>,
    pub(crate) balance_start_wei: Option<u128>,
    pub(crate) balance_end_wei: Option<u128>,
    /// (nonce, block): used there by an EIP-7702 authorization the wallet signed, and by no
    /// transaction it sent.
    pub(crate) nonces_without_transaction: Vec<(i64, i64)>,
    /// (hash, block): the index listed it there once and then no longer, and two reads found
    /// no receipt for it and the block, read whole, without it. Nothing waits for it, but
    /// every read asks for its receipt again. One that is stored after all counts no more.
    pub(crate) not_on_chain: Vec<(String, i64)>,
    pub(crate) check_error: Option<String>,
}

/// How `ScanRow.last_error` begins when the last try did not get as far as the finalized
/// block. Only `read_history` writes it, and `history_status` reads it back.
pub(crate) const NOT_REACHED: &str = "The try of ";

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScanRow {
    pub(crate) pinned_block: Option<i64>,
    /// What the last read left undone, in words.
    pub(crate) last_error: Option<String>,
    pub(crate) last_stored: i32,
    /// When the read of `pinned_block` ended: a later try that reached no block leaves both
    /// as they were, so that together they say how far the wallet was checked, and when.
    pub(crate) last_read_at: DateTime<Utc>,
    /// The last time the hashes other tables hold were gone through. None: not in this read.
    pub(crate) known: Option<KnownHashes>,
}

/// The hashes this database holds from elsewhere: up to which block they were asked for,
/// and those that are not stored.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub(crate) struct KnownHashes {
    pub(crate) checked_to_block: i64,
    pub(crate) not_stored: Vec<KnownMissing>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct KnownMissing {
    pub(crate) tx_hash: String,
    /// None: the read ended before it was asked for.
    pub(crate) reason: Option<String>,
}

const NOT_ASKED_FOR: &str = "not asked for yet";

pub(crate) fn new_year(year: i32) -> Option<DateTime<Utc>> {
    Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).single()
}

/// From when a closed year's second whole listing counts: a day after the year ended, so
/// that an index some hours behind the chain has caught up.
pub(crate) fn listed_again_from(year: i32) -> Option<DateTime<Utc>> {
    Some(new_year(year + 1)? + chrono::Duration::days(1))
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
    "Tokens and NFTs that other addresses sent to the wallet are found only through the node's transfer index. Nothing on the chain counts them, so none missing cannot be proved. listed_late says how often the index listed one after its block had been read; it is null while a query was listed only once, because one listing cannot measure it. A closed year is listed whole a second time, a day or more after it ended.",
    "ETH paid to the wallet inside a contract call is not in a receipt. It is taken from the index (category internal). The balance check would show a missing one as unexplained ETH; it cannot say which transaction it was in, and two errors of equal size would cancel.",
    "A transaction that others sent and that moved no token, NFT or ETH of the wallet is not looked for.",
];

/// One year's stored rows held against what the chain said. The status shows it and
/// `left_to_read` puts what is open into words.
struct YearView<'a> {
    y: &'a YearRow,
    end: i64,
    inside: Vec<&'a TxRow>,
    /// The ten queries, in order; None where one was never begun.
    cursors: Vec<(&'static str, &'static str, Option<&'a CursorRow>)>,
    /// Every one of the ten has read up to here.
    covered_to: i64,
    /// (block, hash) -> why, and whether every query that waits for it now leaves it out.
    unstored: BTreeMap<(i64, &'a str), (Option<&'a str>, bool)>,
    /// The wallet's nonces up to the block its count was read at.
    held: BTreeSet<i64>,
    missing: Vec<i64>,
    /// Nonces held that the year's edges do not span.
    outside: Vec<i64>,
}

impl<'a> YearView<'a> {
    fn of(y: &'a YearRow, rows: &'a [TxRow], cursors: &'a [CursorRow], wallet: &str, pinned: Option<i64>) -> YearView<'a> {
        let inside: Vec<&TxRow> = rows.iter().filter(|r| r.block >= y.first_block && r.block <= y.last_block.unwrap_or(i64::MAX)).collect();
        let mut ten = Vec::new();
        for d in INDEX_DIRECTIONS {
            for c in INDEX_CATEGORIES {
                ten.push((d, c, cursors.iter().find(|k| k.year == y.year && k.direction == d && k.category == c)));
            }
        }
        let mut unstored: BTreeMap<(i64, &str), (Option<&str>, bool)> = BTreeMap::new();
        for u in ten.iter().filter_map(|t| t.2).flat_map(|c| &c.unstored) {
            let (why, unlisted) = unstored.entry((u.block, u.tx_hash.as_str())).or_insert((None, true));
            *why = why.or(u.reason.as_deref());
            *unlisted &= u.unlisted;
        }
        let held: BTreeSet<i64> = inside.iter().filter(|r| r.sent_by(wallet) && y.checked_block.is_some_and(|b| r.block <= b)).map(|r| r.nonce).collect();
        let (missing, outside) = match (y.nonce_start, y.nonce_end) {
            (Some(a), Some(b)) => (missing_nonces(a, b, &held, &y.nonces_without_transaction), held.iter().copied().filter(|n| *n < a || *n >= b).collect()),
            _ => Default::default(),
        };
        YearView {
            y,
            end: y.last_block.or(pinned).unwrap_or(y.first_block - 1),
            covered_to: ten.iter().map(|(_, _, c)| c.map_or(y.first_block - 1, |k| k.through)).min().unwrap_or(y.first_block - 1),
            inside,
            cursors: ten,
            unstored,
            held,
            missing,
            outside,
        }
    }

    fn swept(&self) -> bool {
        self.covered_to >= self.end && self.unstored.is_empty()
    }

    /// The account was read at the year's end, or at the finalized block of an open year:
    /// its count (`checked_block`) or its balance (`balance_block`). An older reading proves
    /// nothing about the blocks after it.
    fn at_the_end(&self, read_at: Option<i64>) -> bool {
        read_at.is_some_and(|b| b >= self.end)
    }

    /// Closed, and not yet listed whole a second time.
    fn to_list_again(&self) -> bool {
        self.y.last_block.is_some() && !self.cursors.iter().all(|(_, _, c)| c.is_some_and(|k| k.settled))
    }

    /// `text` as far as the account was read, and no further.
    fn as_far_as(&self, read_at: Option<i64>, text: String) -> String {
        match read_at {
            Some(b) if b < self.end => format!("Up to block {b}: {text} Blocks {} to {} are not checked.", b + 1, self.end),
            _ => text,
        }
    }

    fn nonces_text(&self) -> String {
        let (Some(a), Some(b)) = (self.y.nonce_start, self.y.nonce_end) else {
            return "The wallet's transaction count was not read for this year, so nothing proves that none is missing.".to_string();
        };
        self.as_far_as(self.y.checked_block, if a == b && self.outside.is_empty() {
            "The wallet sent nothing in these blocks.".to_string()
        } else if self.missing.is_empty() && self.outside.is_empty() {
            format!("Every nonce from {a} to {} is accounted for: no transaction the wallet sent is missing.", b - 1)
        } else if !self.missing.is_empty() {
            format!("{} transactions the wallet sent are missing: nonces {}.", self.missing.len(), ranges_text(&as_ranges(&self.missing)))
        } else {
            "Stored transactions carry nonces outside this year's count: the year's edges and the rows disagree.".to_string()
        })
    }
}

fn year_status(v: &YearView, wallet: &str, stored: &BTreeSet<&str>) -> Value {
    let y = v.y;
    let sent: Vec<&&TxRow> = v.inside.iter().filter(|r| r.sent_by(wallet)).collect();
    let cursors: Vec<Value> = v
        .cursors
        .iter()
        .map(|(d, c, cur)| {
            let through = cur.map_or(y.first_block - 1, |k| k.through);
            json!({
                "direction": d, "category": c, "through_block": through, "finished": through >= v.end,
                "listed_to_block": cur.map_or(through, |k| k.listed_to),
                "listings": cur.map_or(0, |k| k.listings),
                "listed_at": cur.and_then(|k| k.listed_at).map(|t| t.to_rfc3339()),
                // One listing cannot tell whether the index was late.
                "listed_late": cur.filter(|k| k.listed_late > 0 || k.listings > 1).map(|k| k.listed_late),
                "last_error": cur.and_then(|k| k.last_error.clone()),
            })
        })
        .collect();
    let listed_again = json!({
        "done": y.last_block.map(|_| !v.to_list_again()),
        "from": y.last_block.and_then(|_| listed_again_from(y.year)).map(|t| t.to_rfc3339()),
        "text": if y.last_block.is_none() {
            "The year is open. After it ends it is listed whole a second time."
        } else if v.to_list_again() {
            "The index was not yet listed whole a second time, a day or more after the year ended, with nothing new in it. A transfer it lists late could still be missing."
        } else {
            "The index was listed whole a second time, a day or more after the year ended, and listed nothing new."
        },
    });
    let nonces = match (y.nonce_start, y.nonce_end) {
        (Some(a), Some(b)) => json!({
            "read": true, "from": a, "to": b - 1, "expected": b - a, "held": v.held.len(),
            "missing_count": v.missing.len(),
            "missing": as_ranges(&v.missing).iter().map(|(f, t)| json!({ "from": f, "to": t })).collect::<Vec<_>>(),
            "used_by_no_transaction": y.nonces_without_transaction.iter().map(|(n, b)| json!({ "nonce": n, "block": b })).collect::<Vec<_>>(),
            "outside": v.outside,
            "none_missing": if !v.missing.is_empty() || !v.outside.is_empty() { Some(false) } else { v.at_the_end(y.checked_block).then_some(true) },
            "text": v.nonces_text(),
        }),
        _ => json!({ "read": false, "none_missing": null, "text": v.nonces_text() }),
    };
    let to_the_balance: Vec<&TxRow> = v.inside.iter().filter(|r| y.balance_block.is_some_and(|b| r.block <= b)).copied().collect();
    let unexplained = eth_check(y, &to_the_balance, wallet);
    let eth = json!({
        "read": y.balance_start_wei.is_some() && y.balance_end_wei.is_some(),
        "checked_to_block": y.balance_block,
        "balance_start_wei": y.balance_start_wei.map(|v| v.to_string()),
        "balance_end_wei": y.balance_end_wei.map(|v| v.to_string()),
        "unexplained_wei": unexplained.filter(|_| v.at_the_end(y.balance_block)).map(|v| v.to_string()),
        "text": match unexplained {
            Some(0) => v.as_far_as(y.balance_block, "The change in the wallet's ETH equals what the stored transactions moved, less their fees.".to_string()),
            Some(u) => v.as_far_as(y.balance_block, format!("{u} wei of the change in the wallet's ETH is not explained by the stored transactions.")),
            None => "Not computed: a balance or a fee was not read.".to_string(),
        },
    });
    // Those that were asked for first: they have a reason.
    let mut not_stored: Vec<_> = v.unstored.iter().collect();
    not_stored.sort_by_key(|(_, (why, _))| why.is_none());
    let said = |why: Option<&str>, unlisted: bool| format!("{}{}", if unlisted { "the index no longer lists it; " } else { "" }, why.unwrap_or(NOT_ASKED_FOR));
    json!({
        "year": y.year,
        "first_block": y.first_block,
        "last_block": y.last_block,
        "open": y.last_block.is_none(),
        "transactions": v.inside.len(),
        "sent_by_the_wallet": sent.len(),
        "failed": sent.iter().filter(|r| !r.succeeded).count(),
        "not_sent_by_the_wallet": v.inside.len() - sent.len(),
        "not_listed_by_the_index": v.inside.iter().filter(|r| r.index_transfers.is_empty()).count(),
        "covered": if v.covered_to >= y.first_block { json!({ "from_block": y.first_block, "to_block": v.covered_to }) } else { Value::Null },
        "swept": v.swept(),
        "listed_again": listed_again,
        "cursors": cursors,
        "checked_to_block": y.checked_block,
        "nonces": nonces,
        "eth": eth,
        "backlog": v.unstored.len(),
        "not_stored": not_stored.iter().take(NOT_STORED_LISTED)
            .map(|((block, hash), (why, unlisted))| json!({ "tx_hash": hash, "block": block, "reason": said(*why, *unlisted) })).collect::<Vec<_>>(),
        "not_on_chain": y.not_on_chain.iter().filter(|(hash, _)| !stored.contains(hash.as_str())).map(|(hash, block)| json!({
            "tx_hash": hash, "block": block,
            "reason": "the index listed it once and then no longer; two reads found no receipt for it, and its block, read whole, does not hold it",
        })).collect::<Vec<_>>(),
        "last_error": y.check_error,
    })
}

/// The years in the order they are read: the configured one first, later ones, then back.
fn in_reading_order(years: &[YearRow], first_year: i32) -> Vec<&YearRow> {
    let mut ordered: Vec<&YearRow> = years.iter().collect();
    ordered.sort_by_key(|y| if y.year >= first_year { (0, y.year) } else { (1, -y.year) });
    ordered
}

fn how_many(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// What a read that went through every year still left open, in sentences. Empty only when
/// another tap has nothing to ask for at this block. `pinned_at` is that block's time. Pure.
pub(crate) fn left_to_read(wallet: &str, first_year: i32, rows: &[TxRow], years: &[YearRow], cursors: &[CursorRow], scan: &ScanRow, pinned_at: DateTime<Utc>) -> Vec<String> {
    let mut out = Vec::new();
    let (mut again_now, mut again_later) = (Vec::new(), Vec::new());
    for y in in_reading_order(years, first_year) {
        let v = YearView::of(y, rows, cursors, wallet, scan.pinned_block);
        let year = y.year;
        let mut refused: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (d, c, cur) in &v.cursors {
            if let Some(why) = cur.and_then(|k| k.last_error.as_deref()) {
                refused.entry(why).or_default().push(format!("{c} {d} the wallet"));
            }
        }
        for (why, which) in &refused {
            out.push(format!("{year}: {} not listed ({why}).", which.join(", ")));
        }
        if !v.unstored.is_empty() {
            out.push(format!("{year}: {} not stored; not_stored says why, and another tap asks again.", how_many(v.unstored.len(), "listed transaction")));
        } else if v.covered_to < v.end && refused.is_empty() {
            out.push(format!("{year}: the index is not listed to block {}; another tap goes on.", v.end));
        }
        if !v.missing.is_empty() || !v.outside.is_empty() {
            out.push(format!("{year}: {} Another tap looks again.", v.nonces_text()));
        } else if !(v.at_the_end(y.checked_block) && v.at_the_end(y.balance_block)) && y.check_error.is_none() {
            out.push(format!("{year}: the wallet's transaction count or balance is not read at block {}.", v.end));
        }
        if let Some(why) = &y.check_error {
            out.push(format!("{year}: {why}."));
        }
        if v.covered_to >= v.end && v.to_list_again() {
            match listed_again_from(year).filter(|from| pinned_at < *from) {
                Some(from) => again_later.push(format!("The transfers of {year} are listed again by a tap after {}, in case the index was behind the chain.", from.format("%Y-%m-%d %H:%M UTC"))),
                None => again_now.push(year.to_string()),
            }
        }
    }
    if !again_now.is_empty() {
        out.push(format!("The transfers of {} are listed again by another tap, in case the index left one out.", again_now.join(", ")));
    }
    out.extend(again_later);
    if let Some(n) = scan.known.as_ref().map(|k| k.not_stored.len()).filter(|n| *n > 0) {
        out.push(format!("{} that other tables name could not be read; known_hashes says why.", how_many(n, "transaction")));
    }
    out
}

/// The body of GET /v1/history/status: per year, what is stored, which blocks were read,
/// what is missing and what cannot be proved. There is no single "complete" flag, because
/// its three parts are proved by different means or not at all. Pure.
pub(crate) fn history_status(wallet: &str, first_year: i32, rows: &[TxRow], years: &[YearRow], cursors: &[CursorRow], scan: Option<&ScanRow>) -> Value {
    let pinned = scan.and_then(|s| s.pinned_block);
    let views: Vec<YearView> = in_reading_order(years, first_year).into_iter().map(|y| YearView::of(y, rows, cursors, wallet, pinned)).collect();
    // Every year from the chain's first to the open one, each swept.
    let chain_began = views.iter().find(|v| v.y.first_block == 0).map(|v| v.y.year);
    let open = views.iter().find(|v| v.y.last_block.is_none()).map(|v| v.y.year);
    let reaches_the_first_block =
        chain_began.zip(open).is_some_and(|(from, to)| (from..=to).all(|n| views.iter().any(|v| v.y.year == n && v.swept())));
    // A hash from another table that the index passed over: all ten queries are past its block.
    let missed = |r: &&TxRow| {
        r.found_by == "known_hash" && r.index_transfers.is_empty() && views.iter().any(|v| v.covered_to >= r.block && v.inside.iter().any(|i| i.tx_hash == r.tx_hash))
    };
    let stored: BTreeSet<&str> = rows.iter().map(|r| r.tx_hash.as_str()).collect();
    let known = scan.and_then(|s| s.known.as_ref());
    let unread: Vec<Value> = known.map_or(Vec::new(), |k| {
        let missing = k.not_stored.iter().filter(|n| !stored.contains(n.tx_hash.as_str()));
        missing.map(|n| json!({ "tx_hash": n.tx_hash, "reason": n.reason.as_deref().unwrap_or(NOT_ASKED_FOR) })).collect()
    });
    let first = rows.iter().min_by_key(|r| (r.block, r.tx_index));
    json!({
        "network": HISTORY_NETWORK,
        "wallet": lc(wallet),
        "status": if scan.is_none() { "not_read" } else { "read" },
        "first_year": first_year,
        "transactions": rows.len(),
        "pinned_block": pinned,
        // Null while no read has reached the chain: the date would be a failed try's.
        "last_read_at": scan.filter(|_| pinned.is_some()).map(|s| s.last_read_at.to_rfc3339()),
        "last_try_reached_the_chain": scan.map(|s| !s.last_error.as_deref().is_some_and(|w| w.starts_with(NOT_REACHED))),
        "last_stored": scan.map(|s| s.last_stored),
        "last_error": scan.and_then(|s| s.last_error.clone()),
        "reaches_the_first_block": reaches_the_first_block,
        "earliest_transaction": first.map(|r| json!({ "tx_hash": r.tx_hash, "block": r.block, "at": r.at.to_rfc3339() })),
        "known_hashes_the_index_missed": rows.iter().filter(missed).map(|r| r.tx_hash.clone()).collect::<Vec<_>>(),
        "known_hashes": {
            "checked_to_block": known.map(|k| k.checked_to_block),
            "not_stored": unread,
            "text": match known {
                None => "The transactions that other tables of this database name have not been compared with the stored ones yet.".to_string(),
                Some(k) => format!("The transactions that other tables of this database name were last compared with the stored ones at block {}.", k.checked_to_block),
            },
        },
        "years": views.iter().map(|v| year_status(v, wallet, &stored)).collect::<Vec<_>>(),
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
