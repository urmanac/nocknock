//! Fees netted into a Uniswap v4 USDC/NOCK deposit (#229).
//!
//! Adding liquidity to an open v4 range settles the fees the range had earned: the pool takes
//! them off what the wallet pays, and no token is sent to the wallet. By the operator's
//! decision of 2026-12-23 they are income like fees that were paid out, unless their CPA says
//! otherwise. The deposit's cost is then what the wallet paid plus the fees netted.
//!
//! They are computed as what the added liquidity costs, less what the wallet paid, in raw
//! units. The cost is the pool's own mint formula at the price its last `Swap` before the
//! deposit left it at (the read and its rule are `v4_withdrawal`'s), rounded up as the pool
//! rounds it. A wrong price moves one token's cost up and the other's down, which can hide
//! inside large fees, so the pool's own bookkeeping must give the same amounts: the range's
//! liquidity times the growth of the pool's fees inside its ticks, from the StateView at the
//! block before. That needs neither the log nor the payment. Any difference is refused: a swap
//! missing from the node's logs, a swap or a donation earlier in the deposit's own block, and
//! credit left with the pool all show as one.
//!
//! A receipt qualifies only when all of these hold; otherwise it is refused with the reason:
//! - the wallet sent the transaction, and it sends no ETH;
//! - it holds one PoolManager `ModifyLiquidity`, made through the position manager, that adds
//!   liquidity to a range that was already there, in a known USDC/NOCK pool (no hooks);
//! - every other event in it is a USDC or NOCK transfer between the wallet and the
//!   PoolManager, or an approval.
//!
//! Per token, fees up to the cost are netted. When the range holds none of a token at that
//! price the deposit costs none of it, and its fees were paid to the wallet as an ordinary
//! transfer: that row is booked like any other. When the fees of one token exceed what it cost,
//! part was netted and part paid out; one ledger row cannot state both, so it is refused.
use crate::mint_math::{amounts_for_liquidity, Big};
use crate::records::*;
use crate::records_range::*;
use crate::*;

/// What a ledger row's `from_address` holds, before the position's id, when its fees were
/// netted into a deposit. Nothing was sent, so there is no sender to name; every reader of the
/// ledger tells such a row by this.
pub(crate) const NETTED_INTO_DEPOSIT: &str = "netted-into-deposit:";
/// Canonical Permit2. Its events are approvals and move no token.
const PERMIT2: &str = "0x000000000022d473030f116ddee9f6b43ac78ba3";
/// ERC-20 `Approval(address,address,uint256)`.
const APPROVAL_TOPIC: &str = "0x8c5be1e5ebec7d5bd14f71427d1e84f3dd0314c0f7b2291e5b200ac8c7c3b925";

/// The position a ledger row's fees were netted into, or None for a row that was paid out.
pub(crate) fn netted_into(from_address: &str) -> Option<&str> {
    from_address.strip_prefix(NETTED_INTO_DEPOSIT)
}

/// The export's words for such a row. No comma and no quote: the CSV has a space before the
/// quoted field, and some readers then split inside it. Pure.
pub(crate) fn netted_row_description(position_id: &str) -> String {
    format!(
        "NockNock fee income netted into a deposit to {position_id}: it never arrived in the wallet as a transfer. The deposit cost what the wallet paid plus these fees"
    )
}

/// A deposit whose transfers are its own and nothing else's.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct V4Deposit {
    pub(crate) modify: Modify,
    pub(crate) block: i64,
    /// What the wallet paid the PoolManager less what it received; negative when it received.
    pub(crate) paid: Legs,
}

fn refused(why: String) -> PrincipalRefusal {
    PrincipalRefusal {
        code: "DEPOSIT_NOT_SEPARABLE",
        detail: format!("the transaction adds liquidity to a Uniswap v4 range, and the fees netted into it cannot be proved: {why}"),
    }
}

/// The PoolManager's `ModifyLiquidity` with a positive delta, made through the position
/// manager. Anyone else's (a hook's inside a swap) is not a deposit of the wallet's.
fn adds_liquidity(log: &serde_json::Value) -> bool {
    let words = words_of(log);
    is_modify(log)
        && topics_of(log).get(2).is_some_and(|t| t.trim_start_matches("0x") == addr_word(UNISWAP_V4_POSM_BASE))
        && words.len() == 4
        && words[2].as_bytes()[0] < b'8'
        && words[2].bytes().any(|b| b != b'0')
}

/// The receipt mints NFT `id`, to anyone: the range is new.
fn mints_nft(receipt: &serde_json::Value, id: u64) -> bool {
    logs_of(receipt).iter().filter(|l| log_address(l) == UNISWAP_V4_POSM_BASE).any(|l| {
        let t = topics_of(l);
        let word = |i: usize| t[i].trim_start_matches("0x").to_string();
        t.len() == 4 && t[0] == TRANSFER_EVENT_TOPIC && word(1) == addr_word(ZERO_ADDRESS) && word(3) == format!("{id:064x}")
    })
}

/// The deposit in this receipt. `Ok(None)`: it adds no v4 liquidity through the position
/// manager. `Err`: it does, and why no netted fees can be computed from it. The caller has
/// ruled out a receipt that removes liquidity. Pure.
pub(crate) fn read_v4_deposit(receipt: &serde_json::Value, wallet: &str) -> std::result::Result<Option<V4Deposit>, PrincipalRefusal> {
    let logs = logs_of(receipt);
    let Some(addition) = logs.iter().find(|l| adds_liquidity(l)) else {
        return Ok(None);
    };
    let from = receipt.get("from").and_then(|f| f.as_str()).unwrap_or("");
    if !from.eq_ignore_ascii_case(wallet) {
        return Err(refused("the tracked wallet did not send this transaction".to_string()));
    }
    let received = position_transfers(receipt, wallet).map_err(refused)?;
    let modify = read_modify(addition).unwrap_or_else(|| Err("its ModifyLiquidity event could not be read".to_string())).map_err(refused)?;
    if mints_nft(receipt, modify.nft_id) {
        return Err(PrincipalRefusal {
            code: "NO_FEES_NETTED",
            detail: format!("the transaction opens a new Uniswap v4 range, NFT #{}, which had earned no fees: it is a deposit only", modify.nft_id),
        });
    }
    if !V4_USDC_NOCK_POOLS.contains(&modify.pool.as_str()) {
        return Err(refused(format!("pool {} is not a USDC/NOCK pool NockNock knows", modify.pool)));
    }
    let (pool_manager, wallet_word) = (addr_word(V4_POOL_MANAGER_BASE), addr_word(wallet));
    for l in logs.iter().filter(|l| !is_modify(l)) {
        let (t, address) = (topics_of(l), log_address(l));
        let of_pair = [USDC_BASE_LC, NOCK_BASE_LC].contains(&address.as_str());
        let word = |i: usize| t[i].trim_start_matches("0x");
        let first = t.first().map(String::as_str).unwrap_or("none");
        let settles = of_pair
            && first == TRANSFER_EVENT_TOPIC
            && t.len() == 3
            && ((word(1) == wallet_word && word(2) == pool_manager) || (word(1) == pool_manager && word(2) == wallet_word));
        if !(settles || address == PERMIT2 || (of_pair && first == APPROVAL_TOPIC)) {
            return Err(refused(format!(
                "it holds another event (contract {address}, topic {first}) that is not a USDC or NOCK transfer between the wallet and the pool"
            )));
        }
    }
    let block = hex_field(receipt, "blockNumber").unwrap_or(0);
    Ok(Some(V4Deposit { modify, block, paid: Legs { usdc: -received.usdc, nock: -received.nock } }))
}

/// ETH sent along may have paid for part of it. Pure.
pub(crate) fn check_no_eth(tx_value_wei: u128) -> std::result::Result<(), PrincipalRefusal> {
    match tx_value_wei {
        0 => Ok(()),
        _ => Err(refused("the transaction also sends ETH".to_string())),
    }
}

/// The range just before the deposit, as the pool keeps it: liquidity, and the fee growth
/// inside its ticks at its last change and now, USDC then NOCK.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RangeBefore {
    pub(crate) liquidity: Big,
    pub(crate) growth_last: [Big; 2],
    pub(crate) growth_now: [Big; 2],
}

impl RangeBefore {
    /// liquidity × (growth now − at the last change, modulo 2^256) / 2^128, rounded down.
    fn earned(&self) -> Option<Legs> {
        let two256 = Big::from_u128(1).shl(256);
        let of = |i: usize| {
            let grown = self.growth_now[i].add(&two256).sub(&self.growth_last[i]).divmod(&two256).1;
            raw(&self.liquidity.mul(&grown).shr(128))
        };
        Some(Legs { usdc: of(0)?, nock: of(1)? })
    }
}

fn raw(b: &Big) -> Option<i128> {
    b.to_u128().and_then(|v| i128::try_from(v).ok())
}

/// The StateView calls `RangeBefore` is read with: getPositionInfo and getFeeGrowthInside at
/// the block before the deposit. Pure.
pub(crate) fn range_before_requests(d: &V4Deposit) -> [serde_json::Value; 2] {
    let m = &d.modify;
    let (pool, ticks) = (m.pool.trim_start_matches("0x"), format!("{}{}", int24_calldata_word(m.lower), int24_calldata_word(m.upper)));
    let call = |id: u64, data: String| {
        json!({
            "jsonrpc": "2.0", "id": id, "method": "eth_call",
            "params": [{ "to": UNISWAP_V4_STATE_VIEW_BASE, "data": data }, format!("0x{:x}", d.block - 1)],
        })
    };
    [
        call(229, format!("{V4_STATE_VIEW_GET_POSITION_INFO}{pool}{}{ticks}{:064x}", addr_word(UNISWAP_V4_POSM_BASE), m.nft_id)),
        call(230, format!("{V4_STATE_VIEW_GET_FEE_GROWTH_INSIDE}{pool}{ticks}")),
    ]
}

/// Exactly `n` words, or None. Pure.
fn answer_words(answer: &serde_json::Value, n: usize) -> Option<Vec<Big>> {
    let hex = answer.get("result")?.as_str()?.trim_start_matches("0x");
    if hex.len() != n * 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..n).map(|i| Big::from_hex(&hex[i * 64..(i + 1) * 64])).collect()
}

async fn fetch_range_before(http: &Client, rpc_url: &str, d: &V4Deposit) -> std::result::Result<RangeBefore, (StatusCode, PrincipalRefusal)> {
    let unreadable = |why: String| {
        let detail = format!("the range's fee growth before the deposit in block {} could not be read (eth_call at block {}): {why}", d.block, d.block - 1);
        (StatusCode::SERVICE_UNAVAILABLE, PrincipalRefusal { code: "POOL_STATE_UNREADABLE", detail })
    };
    let mut read = Vec::new();
    for (request, words) in range_before_requests(d).iter().zip([3, 2]) {
        let answer = match rpc_answer(http, rpc_url, request).await {
            RpcAnswer::Result(v) => v,
            RpcAnswer::Refused(why) => return Err(unreadable(format!("the node refused: {why}"))),
            RpcAnswer::NoAnswer(why) => return Err(unreadable(why)),
        };
        read.extend(answer_words(&answer, words).ok_or_else(|| unreadable("the answer has the wrong length".to_string()))?);
    }
    let [liquidity, last0, last1, now0, now1]: [Big; 5] = read.try_into().map_err(|_| unreadable("the answers are incomplete".to_string()))?;
    Ok(RangeBefore { liquidity, growth_last: [last0, last1], growth_now: [now0, now1] })
}

/// What a deposit cost, what the wallet paid, and the fees that make up the difference. For
/// each token `cost` is `paid` plus `fees_netted`.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct DepositEvidence {
    pub(crate) position_id: String,
    pub(crate) pool_id: String,
    pub(crate) tick_lower: i32,
    pub(crate) tick_upper: i32,
    pub(crate) liquidity_added: String,
    pub(crate) liquidity_before: String,
    pub(crate) cost: Legs,
    pub(crate) paid: Legs,
    /// Never arrived in the wallet.
    pub(crate) fees_netted: Legs,
    /// Arrived in the wallet as a transfer: a token the deposit cost none of.
    pub(crate) fees_paid_out: Legs,
    pub(crate) swap: SwapEvidence,
    /// The block whose fee growth gives the same fees.
    pub(crate) growth_block: i64,
    pub(crate) statement: String,
}

fn amounts(l: Legs) -> String {
    let of = |raw: i128, decimals: i32| format!("{}{}", if raw < 0 { "-" } else { "" }, format_units(raw.unsigned_abs(), decimals));
    format!("{} USDC and {} NOCK", of(l.usdc, 6), of(l.nock, 16))
}

/// The ledger rows and the evidence of a deposit. No rows: it netted nothing and paid nothing
/// out. `swap` is the pool's last `Swap` before it. Pure.
pub(crate) fn split_v4_deposit(
    d: &V4Deposit,
    wallet: &str,
    swap: &serde_json::Value,
    before: &RangeBefore,
) -> std::result::Result<(Vec<ParsedHarvestTransfer>, DepositEvidence), PrincipalRefusal> {
    let m = &d.modify;
    let place = (d.block, m.log_index);
    let evidence = swap_evidence(swap, &m.pool, place).map_err(refused)?;
    let (tick, sqrt_price) = evidence_price(swap, &m.pool, place).map_err(refused)?;
    let cost = amounts_for_liquidity(tick, &sqrt_price, m.lower, m.upper, &Big::from_u128(m.delta.unsigned_abs()))
        .and_then(|(a0, a1)| Some(Legs { usdc: raw(&a0)?, nock: raw(&a1)? }))
        .ok_or_else(|| refused("what the added liquidity costs could not be computed".to_string()))?;
    let fees = Legs { usdc: cost.usdc - d.paid.usdc, nock: cost.nock - d.paid.nock };
    if fees.usdc < 0 || fees.nock < 0 {
        return Err(refused(format!(
            "the wallet paid more than the liquidity cost at that price (cost {}; paid {})",
            amounts(cost),
            amounts(d.paid)
        )));
    }
    let earned = before.earned().ok_or_else(|| refused("the range's fee growth does not fit 128 bits".to_string()))?;
    if earned != fees {
        return Err(refused(format!(
            "two ways to compute them disagree. The liquidity's cost less the payment gives {}; the pool's fee growth up to block {} gives {}. A swap missing from the node's logs does this, and so does one in the deposit's own block before it",
            amounts(fees),
            d.block - 1,
            amounts(earned)
        )));
    }
    let position_id = format!("uniswap-v4:base:{}", m.nft_id);
    let (mut paid, mut netted, mut paid_out) = (Legs::default(), Legs::default(), Legs::default());
    let mut rows = Vec::new();
    for (symbol, token, decimals, cost, fee, of) in [
        ("USDC", USDC_BASE_LC, 6, cost.usdc, fees.usdc, (|l| &mut l.usdc) as fn(&mut Legs) -> &mut i128),
        ("NOCK", NOCK_BASE_LC, 16, cost.nock, fees.nock, |l| &mut l.nock),
    ] {
        let from_address = if cost == 0 {
            *of(&mut paid_out) = fee;
            V4_POOL_MANAGER_BASE.to_string()
        } else if fee <= cost {
            *of(&mut netted) = fee;
            *of(&mut paid) = cost - fee;
            format!("{NETTED_INTO_DEPOSIT}{position_id}")
        } else {
            return Err(refused(format!(
                "the range had earned more {symbol} than the deposit cost, so part of those fees was netted and part was paid out, and one ledger row cannot state both"
            )));
        };
        if fee > 0 {
            let amount = fee.unsigned_abs();
            rows.push(ParsedHarvestTransfer {
                token_address: token.to_string(),
                token_symbol: symbol.to_string(),
                from_address,
                recipient: wallet.to_string(),
                amount_raw: amount.to_string(),
                amount_human: format_units(amount, decimals),
                decimals,
            });
        }
    }
    let (block, growth_block) = (d.block, d.block - 1);
    let mut statement = format!(
        "The {} liquidity added in block {block} to ticks {} to {} of NFT #{} cost {}, computed at {} USDC per NOCK (tick {}), the price the pool's last swap before the deposit left it at: transaction {}, block {}, log {}, rounded up as the pool rounds it. The wallet paid {}. ",
        m.delta, m.lower, m.upper, m.nft_id, amounts(cost), evidence.usdc_per_nock, evidence.tick, evidence.tx_hash, evidence.block_number, evidence.log_index, amounts(paid)
    );
    statement += &if netted == Legs::default() {
        "No fees were netted into the deposit.".to_string()
    } else {
        format!(
            "The difference, {}, is fees the range had earned. The pool netted them into the deposit: they never arrived in the wallet as a transfer, and the deposit's cost is what the wallet paid plus these fees.",
            amounts(netted)
        )
    };
    if paid_out != Legs::default() {
        statement += &format!(" The deposit cost none of the other token, and the pool paid {} of fees to the wallet as a transfer.", amounts(paid_out));
    }
    statement += &format!(" The pool's own fee growth inside the ticks, read at block {growth_block}, gives the same fees.");
    let evidence = DepositEvidence {
        position_id,
        pool_id: m.pool.clone(),
        tick_lower: m.lower,
        tick_upper: m.upper,
        liquidity_added: m.delta.to_string(),
        liquidity_before: before.liquidity.to_dec(),
        cost,
        paid,
        fees_netted: netted,
        fees_paid_out: paid_out,
        swap: evidence,
        growth_block,
        statement,
    };
    Ok((rows, evidence))
}

/// `split_v4_deposit` with the `Swap` and the range's state read from the node.
pub(crate) async fn fetch_v4_deposit(
    http: &Client,
    rpc_url: &str,
    wallet: &str,
    d: &V4Deposit,
) -> std::result::Result<(Vec<ParsedHarvestTransfer>, DepositEvidence), (StatusCode, PrincipalRefusal)> {
    let at = PricedChange { pool: &d.modify.pool, place: (d.block, d.modify.log_index), what: "deposit", refused };
    let swap = fetch_last_swap(http, rpc_url, &at).await?;
    let before = fetch_range_before(http, rpc_url, d).await?;
    split_v4_deposit(d, wallet, &swap, &before).map_err(|r| (StatusCode::UNPROCESSABLE_ENTITY, r))
}

/// The 200 or 409 answer of a deposit: what it cost, what was paid and the fees netted. Pure.
pub(crate) fn with_deposit(mut answer: serde_json::Value, deposit: Option<&DepositEvidence>) -> serde_json::Value {
    let Some(e) = deposit else { return answer };
    if answer.get("error").is_some() {
        answer["detail"] = json!(format!("The fees of this deposit are already in the ledger; nothing changed. {}", e.statement));
    }
    answer["deposit"] = json!(e);
    answer
}
