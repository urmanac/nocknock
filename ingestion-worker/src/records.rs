//! Records of what the wallet's own transactions did, read from their receipts (#188).
//!
//! The record is the chain: a receipt never changes, so a record is a pure function of the
//! receipts and nothing derived is stored. This file holds what every record shares: the
//! receipt with its place and time, the one class each transaction gets, and `build`. The
//! Uniswap v4 USDC/NOCK range record is `records_range`.
//!
//! No network, no database and no clock here. Nothing in the worker calls it yet.
use crate::records_range::{PriceEvidence, RangeRecord, RangeTotals};
use crate::*;
use std::collections::{BTreeMap, HashSet};

/// The Aero CL position manager's `IncreaseLiquidity`: five words (liquidity, amount0,
/// amount1, and the two ticks), topic 1 the NFT id. The Uniswap v3 manager emits
/// `INCREASE_LIQUIDITY_TOPIC` with three.
pub(crate) const AERO_CL_INCREASE_LIQUIDITY_TOPIC: &str =
    "0x0f8712c47eb813e705bf827a60bdd551e6f2e055b4a1c2004304d52208a5a513";
/// The CL gauge's `EmissionsClaimed` (topics: wallet, NFT id, wallet; data: AERO).
pub(crate) const CL_GAUGE_EMISSIONS_CLAIMED_TOPIC: &str =
    "0x7b6bd720815adbeaaaed4fc759e1a535705901f33709fbb33e62ee9a89427bb1";

/// One receipt (the `result` of eth_getTransactionReceipt) with its place in the chain.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RecordReceipt {
    /// Lowercase, 0x and 64 hex characters.
    pub(crate) tx_hash: String,
    pub(crate) block: i64,
    pub(crate) tx_index: i64,
    /// The block's time: `receipt_log_time`, or a header's when the logs carry none. None
    /// when neither was read; such a receipt is listed and never counted.
    pub(crate) at: Option<DateTime<Utc>>,
    pub(crate) receipt: serde_json::Value,
}

impl RecordReceipt {
    /// Place a receipt by its own fields. An error names what could not be read.
    pub(crate) fn read(receipt: serde_json::Value) -> std::result::Result<RecordReceipt, String> {
        let tx_hash = receipt
            .get("transactionHash")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_lowercase())
            .filter(|s| s.len() == 66 && s.starts_with("0x"))
            .ok_or_else(|| "the receipt has no transaction hash".to_string())?;
        let block = hex_field(&receipt, "blockNumber").ok_or_else(|| format!("{tx_hash}: the receipt has no block number"))?;
        let tx_index = hex_field(&receipt, "transactionIndex").ok_or_else(|| format!("{tx_hash}: the receipt has no transaction index"))?;
        Ok(RecordReceipt { at: receipt_log_time(&receipt), tx_hash, block, tx_index, receipt })
    }
}

/// A `0x` quantity of a receipt or a log.
pub(crate) fn hex_field(v: &serde_json::Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_str()).and_then(|h| i64::from_str_radix(h.trim_start_matches("0x"), 16).ok())
}

/// The logs of a receipt.
pub(crate) fn logs_of(receipt: &serde_json::Value) -> &[serde_json::Value] {
    receipt.get("logs").and_then(|l| l.as_array()).map(Vec::as_slice).unwrap_or_default()
}

/// The block's time as the receipt's own logs state it (`blockTimestamp`): Some only when
/// every log carries it and all agree.
pub(crate) fn receipt_log_time(receipt: &serde_json::Value) -> Option<DateTime<Utc>> {
    let mut times = logs_of(receipt).iter().map(|l| hex_field(l, "blockTimestamp"));
    let first = times.next()??;
    if !times.all(|t| t == Some(first)) {
        return None;
    }
    Utc.timestamp_opt(first, 0).single()
}

fn first_topic_is(log: &serde_json::Value, topic: &str) -> bool {
    topics_of(log).first().is_some_and(|t| t == topic)
}

pub(crate) fn has_swap(receipt: &serde_json::Value) -> bool {
    logs_of(receipt).iter().any(|l| SWAP_TOPICS.iter().any(|t| first_topic_is(l, t)))
}

/// What went from `from` to `to` in `token`'s ERC-20 `Transfer` logs, less what came back,
/// in raw units. None when a matching log's amount cannot be read.
pub(crate) fn net_transferred(receipt: &serde_json::Value, token: &str, from: &str, to: &str) -> Option<i128> {
    net_of(receipt, token, |f, t| {
        let (a, b) = (addr_word(from), addr_word(to));
        i128::from(f == a && t == b) - i128::from(f == b && t == a)
    })
}

/// What `wallet` received in `token` less what it sent, whoever the other side was.
pub(crate) fn wallet_net(receipt: &serde_json::Value, token: &str, wallet: &str) -> Option<i128> {
    let w = addr_word(wallet);
    net_of(receipt, token, |f, t| i128::from(t == w) - i128::from(f == w))
}

/// Σ sign(from word, to word) × amount over one token's ERC-20 `Transfer` logs.
fn net_of(receipt: &serde_json::Value, token: &str, sign: impl Fn(&str, &str) -> i128) -> Option<i128> {
    let token = token.to_lowercase();
    let mut net = 0i128;
    for l in logs_of(receipt).iter().filter(|l| log_address(l) == token) {
        let t = topics_of(l);
        if t.len() != 3 || t[0] != TRANSFER_EVENT_TOPIC {
            continue;
        }
        let s = sign(t[1].trim_start_matches("0x"), t[2].trim_start_matches("0x"));
        if s != 0 {
            let amount = words_of(l).first().and_then(|w| word_u128(w)).and_then(|a| i128::try_from(a).ok())?;
            net = net.checked_add(s * amount)?;
        }
    }
    Some(net)
}

/// The one class of a transaction the wallet sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecordClass {
    /// Liquidity moved, or a position's fees or emissions were claimed.
    Position,
    /// The wallet swapped NOCK away.
    Sale,
    /// The accumulation ledger holds this buy.
    PlanBuy,
    /// None of these, with the kind it is counted under.
    Other(&'static str),
}

fn is_position_event(log: &serde_json::Value) -> bool {
    let topics = topics_of(log);
    let Some(t0) = topics.first().map(String::as_str) else { return false };
    let addr = log_address(log);
    if addr == V4_POOL_MANAGER_BASE && t0 == V4_MODIFY_LIQUIDITY_TOPIC {
        return topics.get(2).is_some_and(|t| t.trim_start_matches("0x") == addr_word(UNISWAP_V4_POSM_BASE));
    }
    if addr == AERO_CL_POSITION_MANAGER_BASE || addr == UNISWAP_V3_NPM_BASE {
        return [AERO_CL_INCREASE_LIQUIDITY_TOPIC, INCREASE_LIQUIDITY_TOPIC, DECREASE_LIQUIDITY_TOPIC, COLLECT_TOPIC].contains(&t0);
    }
    t0 == CL_GAUGE_EMISSIONS_CLAIMED_TOPIC
}

/// The class of one receipt, first match in the order position, sale, plan buy, other.
/// None when the wallet did not send it or it failed: it makes no record. `plan_hashes`
/// are the accumulation ledger's transaction hashes, lowercase. Pure.
pub(crate) fn classify(receipt: &serde_json::Value, wallet: &str, plan_hashes: &HashSet<String>) -> Option<RecordClass> {
    let field = |k: &str| receipt.get(k).and_then(|v| v.as_str()).map(|s| s.trim().to_lowercase()).unwrap_or_default();
    if field("from") != wallet.trim().to_lowercase() || field("status") != "0x1" {
        return None;
    }
    if logs_of(receipt).iter().any(is_position_event) {
        return Some(RecordClass::Position);
    }
    let nock = wallet_net(receipt, NOCK_BASE_LC, wallet);
    let swaps = has_swap(receipt);
    if swaps && nock.is_some_and(|n| n < 0) {
        return Some(RecordClass::Sale);
    }
    if plan_hashes.contains(&field("transactionHash")) {
        return Some(RecordClass::PlanBuy);
    }
    let w = addr_word(wallet);
    let touches_wallet = |l: &serde_json::Value| {
        let t = topics_of(l);
        t.first().is_some_and(|t| t == TRANSFER_EVENT_TOPIC) && t.iter().skip(1).take(2).any(|t| t.trim_start_matches("0x") == w)
    };
    Some(RecordClass::Other(if nock.is_none() {
        "nock_amount_unreadable"
    } else if swaps {
        "swap"
    } else if logs_of(receipt).iter().any(touches_wallet) {
        "token_transfer"
    } else {
        "no_token_transfer"
    }))
}

/// What the records are read against, besides the receipts.
pub(crate) struct RecordInputs<'a> {
    pub(crate) wallet: &'a str,
    /// `cost_basis.opening.as_of`. A range whose first receipt is not after it is already
    /// inside the opening figures. None when no opening is configured: nothing to be inside of.
    pub(crate) opening_as_of: Option<DateTime<Utc>>,
    /// The accumulation ledger's transaction hashes, lowercase.
    pub(crate) plan_hashes: &'a HashSet<String>,
    pub(crate) evidence: &'a PriceEvidence,
}

/// How many receipts fell in each class.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub(crate) struct RecordCounts {
    pub(crate) position: usize,
    pub(crate) sale: usize,
    pub(crate) plan_buy: usize,
    pub(crate) other: BTreeMap<String, usize>,
    /// Sent by another address, or failed: no record.
    pub(crate) no_record: usize,
}

/// Every record the receipts prove, and what could not be read.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub(crate) struct Records {
    pub(crate) counts: RecordCounts,
    /// Hashes the accumulation ledger holds as buys whose receipt moves a position. They
    /// are counted in no record.
    pub(crate) conflicts: Vec<String>,
    pub(crate) ranges: Vec<RangeRecord>,
    pub(crate) range_totals: RangeTotals,
    /// Positions and receipts seen and not turned into a record, each with the reason.
    pub(crate) not_read: Vec<String>,
}

/// Build every record from the receipts, in chain order whatever order they come in; a
/// receipt given twice is read once. Pure.
pub(crate) fn build(receipts: &[RecordReceipt], inputs: &RecordInputs) -> Records {
    let mut seen = HashSet::new();
    let mut ordered: Vec<&RecordReceipt> = receipts.iter().filter(|r| seen.insert(r.tx_hash.as_str())).collect();
    ordered.sort_by_key(|r| (r.block, r.tx_index));
    let mut out = Records::default();
    let mut positions: Vec<&RecordReceipt> = Vec::new();
    for r in ordered {
        match classify(&r.receipt, inputs.wallet, inputs.plan_hashes) {
            None => out.counts.no_record += 1,
            Some(RecordClass::Position) => {
                out.counts.position += 1;
                if inputs.plan_hashes.contains(&r.tx_hash) {
                    out.conflicts.push(r.tx_hash.clone());
                }
                positions.push(r);
            }
            Some(RecordClass::Sale) => out.counts.sale += 1,
            Some(RecordClass::PlanBuy) => out.counts.plan_buy += 1,
            Some(RecordClass::Other(kind)) => *out.counts.other.entry(kind.to_string()).or_default() += 1,
        }
    }
    let (ranges, not_read) = records_range::range_records(&positions, inputs);
    out.range_totals = records_range::range_totals(&ranges);
    out.ranges = ranges;
    out.not_read = not_read;
    out
}
