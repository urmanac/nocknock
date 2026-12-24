//! Fees paid inside a Uniswap v4 USDC/NOCK withdrawal (#222).
//!
//! A v4 withdrawal pays the wallet the liquidity's own tokens and the fees it had earned in
//! one transfer per token, and its `ModifyLiquidity` states no amounts. The principal can be
//! computed: it is what the pool returns for that liquidity on those ticks at the pool's
//! price, which is the price its last `Swap` before the withdrawal left it at. The pool
//! rounds a burn down (`mint_math::amounts_for_burn`), so the fees are what the wallet
//! received less that, exact in raw units.
//!
//! The arithmetic and the reading of the receipt are `records_range`'s (#188). This file holds
//! what the harvest ledger needs besides: which receipts qualify, the bounded read of the
//! `Swap`, and what the answer states.
//!
//! A receipt qualifies only when all of these hold; otherwise it is refused with the reason:
//! - the wallet sent the transaction;
//! - it holds one PoolManager `ModifyLiquidity`, made through the position manager, that
//!   removes liquidity, and no swap;
//! - the pool is a known USDC/NOCK pool (both have no hooks);
//! - every ERC-20 transfer in it is USDC or NOCK from the PoolManager to the wallet, and
//!   those are all the ledger would book.
//!
//! A wrong price moves one token's principal up and the other's down. More principal than the
//! wallet received, in either token, is refused.
use crate::mint_math::{raw_to_decimal, Big};
use crate::records::*;
use crate::records_range::*;
use crate::*;

/// Blocks per `eth_getLogs` request: what the public Base node serves (it refuses 50,000).
pub(crate) const PRICE_LOG_WINDOW_BLOCKS: i64 = 45_000;
/// Requests per withdrawal, newest first: about four days of blocks.
pub(crate) const PRICE_LOG_WINDOWS: i64 = 4;

/// A withdrawal whose transfers are its own and nothing else's.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct V4Withdrawal {
    pub(crate) modify: Modify,
    pub(crate) block: i64,
    /// Principal and fees together, as the PoolManager paid them to the wallet.
    pub(crate) received: Legs,
}

fn refused(why: String) -> PrincipalRefusal {
    PrincipalRefusal {
        code: "PRINCIPAL_NOT_SEPARABLE",
        detail: format!("the transaction removes Uniswap v4 liquidity, and its principal cannot be told apart from its fees: {why}"),
    }
}

/// The PoolManager's `ModifyLiquidity` with a negative delta; one that cannot be read counts,
/// so it is refused and never booked.
fn removes_liquidity(log: &serde_json::Value) -> bool {
    let words = words_of(log);
    is_modify(log) && (words.len() != 4 || words[2].as_bytes()[0] >= b'8')
}

/// The withdrawal in this receipt. `Ok(None)`: it removes no v4 liquidity. `Err`: it does,
/// and why its principal cannot be computed from it. Pure.
pub(crate) fn read_v4_withdrawal(receipt: &serde_json::Value, wallet: &str) -> std::result::Result<Option<V4Withdrawal>, PrincipalRefusal> {
    let logs = logs_of(receipt);
    let Some(removal) = logs.iter().find(|l| removes_liquidity(l)) else {
        return Ok(None);
    };
    let from = receipt.get("from").and_then(|f| f.as_str()).unwrap_or("");
    if !from.eq_ignore_ascii_case(wallet) {
        return Err(refused("the tracked wallet did not send this transaction".to_string()));
    }
    let received = position_transfers(receipt, wallet).map_err(refused)?;
    let modify = match read_modify(removal) {
        Some(m) => m.map_err(refused)?,
        None => return Err(refused("the liquidity was not removed through the Uniswap v4 position manager".to_string())),
    };
    if !V4_USDC_NOCK_POOLS.contains(&modify.pool.as_str()) {
        return Err(refused(format!("pool {} is not a USDC/NOCK pool NockNock knows", modify.pool)));
    }
    let (pool_manager, to_wallet) = (addr_word(V4_POOL_MANAGER_BASE), addr_word(wallet));
    for l in logs {
        let t = topics_of(l);
        // Four topics is an NFT moving (the position is burned), not an amount.
        if t.first().is_none_or(|t| t != TRANSFER_EVENT_TOPIC) || t.len() == 4 {
            continue;
        }
        let token = log_address(l);
        let own = t.len() == 3
            && [USDC_BASE_LC, NOCK_BASE_LC].contains(&token.as_str())
            && t[1].trim_start_matches("0x") == pool_manager
            && t[2].trim_start_matches("0x") == to_wallet;
        if !own {
            return Err(refused(format!("a transfer of token {token} in it is not the pool paying the wallet USDC or NOCK")));
        }
    }
    let block = hex_field(receipt, "blockNumber").unwrap_or(0);
    Ok(Some(V4Withdrawal { modify, block, received }))
}

/// The liquidity change whose price is asked for: a withdrawal, or a deposit (v4_deposit.rs).
pub(crate) struct PricedChange<'a> {
    pub(crate) pool: &'a str,
    /// (block, log index) of its own `ModifyLiquidity`.
    pub(crate) place: (i64, i64),
    /// "withdrawal" | "deposit", for the reasons.
    pub(crate) what: &'static str,
    /// The refusal when no swap is found.
    pub(crate) refused: fn(String) -> PrincipalRefusal,
}

impl V4Withdrawal {
    fn priced(&self) -> PricedChange<'_> {
        PricedChange { pool: &self.modify.pool, place: (self.block, self.modify.log_index), what: "withdrawal", refused }
    }

    /// Both tokens were paid out, so the split depends on the pool's price. When one came
    /// out as exactly zero the range was entirely in the other.
    pub(crate) fn needs_price(&self) -> bool {
        self.received.usdc != 0 && self.received.nock != 0
    }
}

/// `eth_getLogs` for one pool's price changes, and its liquidity changes: the change's
/// own event has to be in the answer, which shows that the node had read that far. Pure.
pub(crate) fn pool_logs_request(pool: &str, from_block: i64, to_block: i64) -> serde_json::Value {
    json!({
        "jsonrpc": "2.0", "id": 222, "method": "eth_getLogs",
        "params": [{
            "address": V4_POOL_MANAGER_BASE,
            "topics": [[V4_SWAP_TOPIC, V4_MODIFY_LIQUIDITY_TOPIC], pool],
            "fromBlock": format!("0x{from_block:x}"),
            "toBlock": format!("0x{to_block:x}"),
        }]
    })
}

/// The logs of one answer. Every log must be one that was asked for: anything else is an
/// error, never a shorter list ("no swap" must mean that the list was read). Pure.
pub(crate) fn parse_pool_logs(answer: &serde_json::Value, pool: &str, from_block: i64, to_block: i64) -> std::result::Result<Vec<serde_json::Value>, String> {
    let logs = answer.get("result").and_then(|r| r.as_array()).ok_or("the answer has no result list")?;
    for (i, l) in logs.iter().enumerate() {
        if l.get("removed").and_then(|r| r.as_bool()) == Some(true) {
            return Err(format!("log {i} was removed by a chain reorganisation"));
        }
        let of_pool = is_pool_swap(l, pool) || (is_modify(l) && topics_of(l).get(1).is_some_and(|t| t == pool));
        if !of_pool || !log_place(l).is_some_and(|(b, _)| (from_block..=to_block).contains(&b)) {
            return Err(format!("log {i} is not one that was asked for"));
        }
    }
    Ok(logs.clone())
}

/// The pool's last `Swap` before the change, read in at most `PRICE_LOG_WINDOWS` windows
/// that end at the change's block. A node that refuses or cannot show it had read that far
/// is 503 (`POOL_PRICE_UNREADABLE`): asking again later may work.
pub(crate) async fn fetch_last_swap(http: &Client, rpc_url: &str, at: &PricedChange<'_>) -> std::result::Result<serde_json::Value, (StatusCode, PrincipalRefusal)> {
    let PricedChange { pool, place, what, refused } = *at;
    let block = place.0;
    let mut to = block;
    for window in 0..PRICE_LOG_WINDOWS {
        let from = (to - PRICE_LOG_WINDOW_BLOCKS + 1).max(0);
        let unreadable = |why: String| {
            let detail = format!("the pool's price before the {what} in block {block} could not be read (eth_getLogs, blocks {from} to {to}): {why}");
            (StatusCode::SERVICE_UNAVAILABLE, PrincipalRefusal { code: "POOL_PRICE_UNREADABLE", detail })
        };
        let answer = match rpc_answer(http, rpc_url, &pool_logs_request(pool, from, to)).await {
            RpcAnswer::Result(v) => v,
            RpcAnswer::Refused(why) => return Err(unreadable(format!("the node refused: {why}"))),
            RpcAnswer::NoAnswer(why) => return Err(unreadable(why)),
        };
        let logs = parse_pool_logs(&answer, pool, from, to).map_err(unreadable)?;
        if window == 0 && !logs.iter().any(|l| is_modify(l) && log_place(l) == Some(place)) {
            return Err(unreadable(format!("the answer does not hold the {what} itself, so a swap just before it could be missing too")));
        }
        if let Some(swap) = last_swap_before(&logs, pool, place) {
            return Ok(swap.clone());
        }
        if from == 0 {
            break;
        }
        to = from - 1;
    }
    Err((
        StatusCode::UNPROCESSABLE_ENTITY,
        refused(format!("no swap of pool {pool} is found in blocks {} to {}, so its price at the {what} is not known", to + 1, block)),
    ))
}

/// The `Swap` a principal, or the cost of a deposit, was computed from.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct SwapEvidence {
    pub(crate) tx_hash: String,
    pub(crate) block_number: i64,
    pub(crate) log_index: i64,
    pub(crate) sqrt_price_x96: String,
    pub(crate) tick: i32,
    /// The same price as USDC per NOCK, cut to 10 places.
    pub(crate) usdc_per_nock: String,
}

/// How a v4 withdrawal's principal was computed.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct PrincipalEvidence {
    pub(crate) position_id: String,
    pub(crate) pool_id: String,
    pub(crate) tick_lower: i32,
    pub(crate) tick_upper: i32,
    pub(crate) liquidity_removed: String,
    /// Null when one token came out as exactly zero, where no price is needed.
    pub(crate) swap: Option<SwapEvidence>,
    pub(crate) statement: String,
}

/// USDC per NOCK of a pool's sqrt price (NOCK per USDC, raw, times 2^96), cut to 10 places.
fn usdc_per_nock(sqrt_price: &Big) -> String {
    if sqrt_price.is_zero() {
        return raw_to_decimal(&Big::zero(), 10);
    }
    // 16 - 6 decimals between the tokens' raw units, and 10 for the places.
    let ten20 = Big::from_u128(10u128.pow(20));
    raw_to_decimal(&ten20.shl(192).divmod(&sqrt_price.mul(sqrt_price)).0, 10)
}

pub(crate) fn swap_evidence(log: &serde_json::Value, pool: &str, place: (i64, i64)) -> std::result::Result<SwapEvidence, String> {
    let (tick, sqrt_price) = evidence_price(log, pool, place)?;
    let (block_number, log_index) = log_place(log).ok_or("the price log has no place in the chain")?;
    let tx_hash = log.get("transactionHash").and_then(|h| h.as_str()).filter(|h| is_valid_tx_hash(h)).ok_or("the price log has no transaction hash")?;
    Ok(SwapEvidence {
        tx_hash: canonical_tx_hash(tx_hash),
        block_number,
        log_index,
        sqrt_price_x96: sqrt_price.to_dec(),
        tick,
        usdc_per_nock: usdc_per_nock(&sqrt_price),
    })
}

/// Fees and principal of a withdrawal. `rows` are what the ledger would book of the receipt;
/// `swap` is the pool's last `Swap` before it, needed when both tokens were paid out. Pure.
pub(crate) fn split_v4_withdrawal(
    w: &V4Withdrawal,
    rows: Vec<ParsedHarvestTransfer>,
    swap: Option<&serde_json::Value>,
) -> std::result::Result<(FeeSplit, PrincipalEvidence), PrincipalRefusal> {
    let m = &w.modify;
    let booked = |token: &str| rows.iter().find(|r| r.token_address.eq_ignore_ascii_case(token)).map_or("0".to_string(), |r| r.amount_raw.clone());
    let others = rows.iter().any(|r| ![USDC_BASE_LC, NOCK_BASE_LC].iter().any(|t| r.token_address.eq_ignore_ascii_case(t)));
    if others || booked(USDC_BASE_LC) != w.received.usdc.to_string() || booked(NOCK_BASE_LC) != w.received.nock.to_string() {
        return Err(refused("what the wallet received is not exactly what the pool paid it".to_string()));
    }
    let priced = swap.filter(|_| w.needs_price()).map(|l| swap_evidence(l, &m.pool, w.priced().place)).transpose().map_err(refused)?;
    let held = swap.map(|l| Ok(l.clone()));
    let principal = withdrawn_principal(m, w.block, w.received, held.as_ref()).map_err(refused)?;
    let amounts: Vec<PrincipalAmount> = [(USDC_BASE_LC, principal.usdc), (NOCK_BASE_LC, principal.nock)]
        .into_iter()
        .filter(|(_, a)| *a > 0)
        .map(|(t, a)| PrincipalAmount { token_address: t.to_string(), amount_raw: a.unsigned_abs() })
        .collect();
    let split = subtract_principal(rows, &amounts, &[])?;
    let liquidity = m.delta.unsigned_abs();
    let price = match &priced {
        Some(s) => format!(
            "at {} USDC per NOCK (tick {}), the price the pool's last swap before the withdrawal left it at: transaction {}, block {}, log {}",
            s.usdc_per_nock, s.tick, s.tx_hash, s.block_number, s.log_index
        ),
        None => {
            let (none, all) = if w.received.usdc == 0 { ("USDC", "NOCK") } else { ("NOCK", "USDC") };
            format!("with no pool price, because no {none} came out and the range was therefore entirely in {all}")
        }
    };
    let statement = format!(
        "Principal is what the pool returns for the {liquidity} liquidity withdrawn from ticks {} to {} of NFT #{}, computed {price}, rounded down as the pool rounds it. The fees are what the wallet received less that.",
        m.lower, m.upper, m.nft_id
    );
    let evidence = PrincipalEvidence {
        position_id: format!("uniswap-v4:base:{}", m.nft_id),
        pool_id: m.pool.clone(),
        tick_lower: m.lower,
        tick_upper: m.upper,
        liquidity_removed: liquidity.to_string(),
        swap: priced,
        statement,
    };
    Ok((split, evidence))
}

/// `split_v4_withdrawal`, with the `Swap` read from the node when the split needs one.
pub(crate) async fn fetch_v4_split(
    http: &Client,
    rpc_url: &str,
    w: &V4Withdrawal,
    rows: Vec<ParsedHarvestTransfer>,
) -> std::result::Result<(FeeSplit, PrincipalEvidence), (StatusCode, PrincipalRefusal)> {
    let swap = match w.needs_price() {
        true => Some(fetch_last_swap(http, rpc_url, &w.priced()).await?),
        false => None,
    };
    split_v4_withdrawal(w, rows, swap.as_ref()).map_err(|r| (StatusCode::UNPROCESSABLE_ENTITY, r))
}
