//! The record of one Uniswap v4 USDC/NOCK range, from the wallet's receipts (#188).
//!
//! Every receipt that changed the NFT's liquidity or collected its fees emits one
//! PoolManager `ModifyLiquidity` whose salt is the NFT id. What the wallet paid or received
//! is its token transfers with the PoolManager in that receipt. A range whose liquidity
//! changes sum to zero is closed, and two readings of it are stated side by side:
//!
//! - with fees: everything paid in, less everything that came out, claims included. It
//!   needs the receipts alone.
//! - principal only: what the withdrawn liquidity itself was worth, without fees. A
//!   withdrawal pays principal and fees in one transfer, so the split needs the pool's price
//!   at the withdrawal: its last `Swap` log before it. When one token came out as exactly
//!   zero the range was entirely in the other, and no price is needed.
//!
//! A range is counted when it is closed, complete (its first receipt mints the NFT), first
//! touched after the opening basis, separable, and spent USDC to buy NOCK. Anything else is
//! listed with the reason and enters no sum.
use crate::mint_math::{amounts_for_burn, Big};
use crate::records::*;
use crate::*;
use std::collections::BTreeMap;

/// The PoolManager's `Swap(id, sender, amount0, amount1, sqrtPriceX96, liquidity, tick, fee)`.
pub(crate) const V4_SWAP_TOPIC: &str = SWAP_TOPICS[0];
/// Pools known to be USDC/NOCK. A pool id is a hash that names no token, so any other pool
/// is taken as USDC/NOCK only when a receipt proves it: one position event and both tokens
/// moved between the wallet and the PoolManager. By address USDC is token0 and NOCK token1.
pub(crate) const V4_USDC_NOCK_POOLS: [&str; 2] = [UNISWAP_V4_USDC_NOCK_3PCT_ID, UNISWAP_V4_USDC_NOCK_15PCT_ID];

/// By withdrawal hash (lowercase): the pool's last `Swap` log before it, or the node's words
/// when it was asked and refused. A hash that is absent was not asked for yet.
pub(crate) type PriceEvidence = HashMap<String, std::result::Result<serde_json::Value, String>>;

fn units(raw: i128, decimals: i32) -> String {
    format!("{}{}", if raw < 0 { "-" } else { "" }, format_units(raw.unsigned_abs(), decimals))
}
fn ser_usdc<S: serde::Serializer>(raw: &i128, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&units(*raw, 6))
}
fn ser_nock<S: serde::Serializer>(raw: &i128, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&units(*raw, 16))
}
fn ser_raw<S: serde::Serializer>(raw: &i128, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&raw.to_string())
}

/// An amount of each token in raw units (6 and 16 decimals), printed exactly.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Legs {
    #[serde(serialize_with = "ser_usdc")]
    pub(crate) usdc: i128,
    #[serde(serialize_with = "ser_nock")]
    pub(crate) nock: i128,
}

impl Legs {
    fn plus(self, o: Legs) -> Legs {
        Legs { usdc: self.usdc + o.usdc, nock: self.nock + o.nock }
    }
    fn minus(self, o: Legs) -> Legs {
        Legs { usdc: self.usdc - o.usdc, nock: self.nock - o.nock }
    }
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RangeAction {
    /// Liquidity was added.
    Deposit,
    /// Liquidity was removed.
    Withdrawal,
    /// Fees were collected; liquidity did not change.
    Claim,
}

/// One receipt of the range.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub(crate) struct RangeReceipt {
    pub(crate) tx_hash: String,
    pub(crate) block: i64,
    pub(crate) at: Option<String>,
    pub(crate) action: RangeAction,
    #[serde(serialize_with = "ser_raw")]
    pub(crate) liquidity_delta: i128,
    /// What the wallet received from the PoolManager less what it paid. Null when the
    /// receipt is not separable.
    pub(crate) received: Option<Legs>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) not_separable: Option<String>,
}

/// One reading of a closed range.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub(crate) struct RangeReading {
    /// USDC spent and NOCK bought; negative when the range sold. Null when blank.
    pub(crate) net: Option<Legs>,
    /// USDC per NOCK, when both are above zero.
    pub(crate) avg_usd: Option<String>,
    pub(crate) counted: bool,
    /// Why the reading is blank, or why its figures are not a buy.
    pub(crate) reason: Option<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub(crate) struct RangeRecord {
    pub(crate) position_id: String,
    pub(crate) nft_id: u64,
    pub(crate) pool_id: String,
    pub(crate) tick_lower: i32,
    pub(crate) tick_upper: i32,
    pub(crate) receipts: Vec<RangeReceipt>,
    /// The liquidity changes on record sum to zero.
    pub(crate) closed: bool,
    /// The first receipt on record mints the NFT to the wallet.
    pub(crate) complete: bool,
    #[serde(serialize_with = "ser_raw")]
    pub(crate) liquidity_left: i128,
    pub(crate) paid_in: Legs,
    pub(crate) withdrawn: Legs,
    pub(crate) claimed: Legs,
    pub(crate) with_fees: RangeReading,
    pub(crate) principal_only: RangeReading,
    /// Why neither reading is counted. Empty when only the readings decide.
    pub(crate) not_counted: Vec<String>,
}

/// The counted ranges of one reading.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub(crate) struct RangeTotal {
    /// USDC spent and NOCK bought. Null when a range that qualifies has a blank reading:
    /// a sum without it would read as the whole.
    pub(crate) net: Option<Legs>,
    pub(crate) avg_usd: Option<String>,
    pub(crate) counted: Vec<u64>,
    pub(crate) blank_reason: Option<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub(crate) struct RangeTotals {
    pub(crate) with_fees: RangeTotal,
    pub(crate) principal_only: RangeTotal,
}

/// USDC per NOCK to 8 places, rounded half up from the raw integers. None unless both are
/// above zero.
pub(crate) fn avg_usd(net: Legs) -> Option<String> {
    if net.usdc <= 0 || net.nock <= 0 {
        return None;
    }
    // USDC has 6 decimals and NOCK 16, so raw/raw carries 10^-10; 8 more for the places.
    let scaled = net.usdc.checked_mul(10i128.pow(18))?.checked_add(net.nock / 2)? / net.nock;
    Some(format!("{}.{:08}", scaled / 10i128.pow(8), scaled % 10i128.pow(8)))
}

/// A signed 256-bit word that fits an i128 (its high half is the sign extension).
fn word_i128(w: &str) -> Option<i128> {
    if w.len() != 64 {
        return None;
    }
    let v = u128::from_str_radix(&w[32..], 16).ok()? as i128;
    let fill = if v < 0 { b'f' } else { b'0' };
    w.bytes().take(32).all(|b| b == fill).then_some(v)
}

/// One `ModifyLiquidity` made through the v4 position manager.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Modify {
    pub(crate) pool: String,
    pub(crate) lower: i32,
    pub(crate) upper: i32,
    pub(crate) delta: i128,
    pub(crate) nft_id: u64,
    pub(crate) log_index: i64,
}

pub(crate) fn is_modify(log: &serde_json::Value) -> bool {
    log_address(log) == V4_POOL_MANAGER_BASE && topics_of(log).first().is_some_and(|t| t == V4_MODIFY_LIQUIDITY_TOPIC)
}

/// None when the event was not made through the position manager; an error when it was and
/// cannot be read.
pub(crate) fn read_modify(log: &serde_json::Value) -> Option<std::result::Result<Modify, String>> {
    let t = topics_of(log);
    if t.get(2)?.trim_start_matches("0x") != addr_word(UNISWAP_V4_POSM_BASE) {
        return None;
    }
    let read = || {
        let w = words_of(log);
        if w.len() != 4 {
            return None;
        }
        Some(Modify {
            pool: t[1].clone(),
            lower: parse_hex_word_i32(&w[0]).ok()?,
            upper: parse_hex_word_i32(&w[1]).ok()?,
            delta: word_i128(&w[2])?,
            nft_id: u64::try_from(word_u128(&w[3])?).ok()?,
            log_index: hex_field(log, "logIndex")?,
        })
    };
    Some(read().ok_or_else(|| "its ModifyLiquidity event could not be read".to_string()))
}

/// The receipt mints NFT `id` of the v4 position manager to the wallet.
fn mints(receipt: &serde_json::Value, wallet: &str, id: u64) -> bool {
    let want = [TRANSFER_EVENT_TOPIC.to_string(), addr_word(ZERO_ADDRESS), addr_word(wallet), format!("{id:064x}")];
    logs_of(receipt).iter().filter(|l| log_address(l) == UNISWAP_V4_POSM_BASE).any(|l| {
        let t = topics_of(l);
        t.len() == 4 && t[0] == want[0] && t[1..].iter().zip(&want[1..]).all(|(a, b)| a.trim_start_matches("0x") == b)
    })
}

/// USDC or NOCK moved between the PoolManager and an address other than the wallet, so the
/// wallet's transfers with it are not all the position paid or received.
fn pool_pays_another(receipt: &serde_json::Value, wallet: &str) -> bool {
    let (pool, wallet) = (addr_word(V4_POOL_MANAGER_BASE), addr_word(wallet));
    logs_of(receipt).iter().filter(|l| [USDC_BASE_LC, NOCK_BASE_LC].contains(&log_address(l).as_str())).any(|l| {
        let t = topics_of(l);
        if t.len() != 3 || t[0] != TRANSFER_EVENT_TOPIC {
            return false;
        }
        let (from, to) = (t[1].trim_start_matches("0x"), t[2].trim_start_matches("0x"));
        (from == pool && to != wallet) || (to == pool && from != wallet)
    })
}

/// What the position's one liquidity change moved to the wallet, less what the wallet paid,
/// or why the transaction's transfers are not that change alone. Pure.
pub(crate) fn position_transfers(receipt: &serde_json::Value, wallet: &str) -> std::result::Result<Legs, String> {
    // Any second ModifyLiquidity, whoever made it, may share the wallet's transfers.
    let events = logs_of(receipt).iter().filter(|l| is_modify(l)).count();
    if events != 1 {
        return Err(format!("the transaction has {events} ModifyLiquidity events, so its transfers cannot be split between them"));
    }
    if has_swap(receipt) {
        return Err("the transaction also swaps, so its transfers are not the position's alone".to_string());
    }
    if pool_pays_another(receipt, wallet) {
        return Err("USDC or NOCK moved between the pool and an address other than the wallet, so the wallet's transfers are not all of the position's".to_string());
    }
    let net = |token: &str| net_transferred(receipt, token, V4_POOL_MANAGER_BASE, wallet);
    match (net(USDC_BASE_LC), net(NOCK_BASE_LC)) {
        (Some(usdc), Some(nock)) => Ok(Legs { usdc, nock }),
        _ => Err("a token transfer in the transaction could not be read".to_string()),
    }
}

/// (block, log index) of a log: its place in the chain.
pub(crate) fn log_place(log: &serde_json::Value) -> Option<(i64, i64)> {
    Some((hex_field(log, "blockNumber")?, hex_field(log, "logIndex")?))
}

pub(crate) fn is_pool_swap(log: &serde_json::Value, pool: &str) -> bool {
    let t = topics_of(log);
    log_address(log) == V4_POOL_MANAGER_BASE && t.first().is_some_and(|x| x == V4_SWAP_TOPIC) && t.get(1).is_some_and(|x| x == pool)
}

/// The pool's last `Swap` log strictly before (block, log index), in any order of `logs`.
/// It is the pool's price there only when `logs` holds every swap between the two. Pure.
pub(crate) fn last_swap_before<'a>(logs: &'a [serde_json::Value], pool: &str, before: (i64, i64)) -> Option<&'a serde_json::Value> {
    logs.iter()
        .filter(|l| is_pool_swap(l, pool))
        .filter_map(|l| log_place(l).filter(|p| *p < before).map(|p| (p, l)))
        .max_by_key(|(p, _)| *p)
        .map(|(_, l)| l)
}

/// The tick and sqrt price an evidence log leaves the pool at, checked: a swap of this pool,
/// before the withdrawal's own event.
pub(crate) fn evidence_price(log: &serde_json::Value, pool: &str, before: (i64, i64)) -> std::result::Result<(i32, Big), String> {
    if !is_pool_swap(log, pool) {
        return Err("evidence_inconsistent: the price log is not a swap of this range's pool".to_string());
    }
    if !log_place(log).is_some_and(|p| p < before) {
        return Err("evidence_inconsistent: the price log is not before the withdrawal".to_string());
    }
    let w = words_of(log);
    let read = || {
        let tick = parse_hex_word_i32(w.get(4)?).ok()?;
        Some((tick, Big::from_hex(w.get(2)?)?))
    };
    read().ok_or_else(|| "evidence_inconsistent: the price log could not be read".to_string())
}

/// What the liquidity a withdrawal removed was worth without fees, rounded down as the pool
/// rounds it, or why that is not known. `received` is what the withdrawal paid the wallet.
/// A withdrawal that paid exactly zero of one token is read as entirely in the other. If the
/// price was in fact inside the range by less than one raw unit of the missing token, that
/// overstates the principal by at most one raw unit's worth (0.000001 USDC, or what
/// 0.000001 USDC buys in NOCK), so fees are never overstated. Pure.
pub(crate) fn withdrawn_principal(m: &Modify, block: i64, received: Legs, evidence: Option<&std::result::Result<serde_json::Value, String>>) -> std::result::Result<Legs, String> {
    let l = Big::from_u128(m.delta.unsigned_abs());
    let (tick, sqrt_p) = match (received.usdc, received.nock) {
        (0, 0) => return Err(format!("the withdrawal in block {block} paid the wallet nothing")),
        // Entirely in the other token: the side of the range, not the price, decides.
        (0, _) => (m.upper, Big::zero()),
        (_, 0) => (m.lower - 1, Big::zero()),
        _ => match evidence {
            None => return Err(format!("pool price before block {block} not read yet")),
            Some(Err(words)) => return Err(format!("pool price before block {block} not read: {words}")),
            Some(Ok(log)) => evidence_price(log, &m.pool, (block, m.log_index))?,
        },
    };
    let raw = |b: Big| b.to_u128().and_then(|v| i128::try_from(v).ok());
    let principal = amounts_for_burn(tick, &sqrt_p, m.lower, m.upper, &l)
        .and_then(|(a0, a1)| Some(Legs { usdc: raw(a0)?, nock: raw(a1)? }))
        .ok_or_else(|| format!("the principal of the withdrawal in block {block} could not be computed"))?;
    if principal.usdc > received.usdc || principal.nock > received.nock {
        return Err(format!(
            "evidence_inconsistent: the liquidity withdrawn in block {block} was worth {} USDC and {} NOCK there, more than the {} USDC and {} NOCK it paid",
            units(principal.usdc, 6),
            units(principal.nock, 16),
            units(received.usdc, 6),
            units(received.nock, 16)
        ));
    }
    Ok(principal)
}

fn reading(net: std::result::Result<Legs, String>, qualifies: bool) -> RangeReading {
    match net {
        Err(reason) => RangeReading { reason: Some(reason), ..Default::default() },
        Ok(net) => {
            let avg = avg_usd(net);
            RangeReading {
                counted: qualifies && avg.is_some(),
                reason: avg.is_none().then(|| "it did not spend USDC to buy NOCK".to_string()),
                net: Some(net),
                avg_usd: avg,
            }
        }
    }
}

/// One receipt of one NFT, before the record is put together.
struct Step<'a> {
    r: &'a RecordReceipt,
    m: Modify,
    received: std::result::Result<Legs, String>,
}

/// Every range record of the wallet's position receipts, oldest first, and what was not
/// made a record. `receipts` are in chain order. Pure.
pub(crate) fn range_records(receipts: &[&RecordReceipt], inputs: &RecordInputs) -> (Vec<RangeRecord>, Vec<String>) {
    let mut by_nft: BTreeMap<u64, Vec<Step>> = BTreeMap::new();
    let mut not_read: Vec<String> = Vec::new();
    for r in receipts {
        for m in logs_of(&r.receipt).iter().filter(|l| is_modify(l)).filter_map(read_modify) {
            match m {
                Err(why) => not_read.push(format!("{}: {why}", r.tx_hash)),
                Ok(m) => by_nft.entry(m.nft_id).or_default().push(Step { r, m, received: position_transfers(&r.receipt, inputs.wallet) }),
            }
        }
    }
    let mut usdc_nock: std::collections::HashSet<String> = V4_USDC_NOCK_POOLS.iter().map(|p| p.to_string()).collect();
    for s in by_nft.values().flatten() {
        if s.received.as_ref().is_ok_and(|r| r.usdc != 0 && r.nock != 0) {
            usdc_nock.insert(s.m.pool.clone());
        }
    }
    let mut records: Vec<RangeRecord> = Vec::new();
    for (id, steps) in by_nft {
        let pool = &steps[0].m.pool;
        if usdc_nock.contains(pool) {
            records.push(range_record(id, &steps, inputs));
        } else {
            not_read.push(format!("uniswap-v4:base:{id}: no receipt shows that its pool {pool} is USDC/NOCK, so no range record is made"));
        }
    }
    records.sort_by_key(|r| (r.receipts.first().map(|x| x.block), r.nft_id));
    (records, not_read)
}

/// One NFT's record from its receipts in chain order (at least one). Pure.
fn range_record(id: u64, steps: &[Step], inputs: &RecordInputs) -> RangeRecord {
    let first = &steps[0];
    let (mut paid_in, mut withdrawn, mut claimed, mut principal) = (Legs::default(), Legs::default(), Legs::default(), Legs::default());
    let mut liquidity = 0i128;
    let mut unpriced: Option<String> = None;
    let mut overdrawn: Option<i64> = None;
    let mut receipts = Vec::new();
    for s in steps {
        let action = match s.m.delta {
            d if d > 0 => RangeAction::Deposit,
            0 => RangeAction::Claim,
            _ => RangeAction::Withdrawal,
        };
        if let Ok(got) = s.received {
            match action {
                RangeAction::Deposit => {
                    paid_in = paid_in.minus(got);
                    // The pool pays a live range's fees into the deposit, so the wallet pays
                    // less than the liquidity costs (block 62,215,393: 12.368536 USDC for
                    // 12.806146). The receipt does not say how much less.
                    if liquidity > 0 {
                        unpriced.get_or_insert(format!(
                            "liquidity was added to the open range in block {}, where the pool nets its fees into the payment; the receipt does not split them",
                            s.r.block
                        ));
                    }
                }
                RangeAction::Claim => claimed = claimed.plus(got),
                RangeAction::Withdrawal => {
                    withdrawn = withdrawn.plus(got);
                    match withdrawn_principal(&s.m, s.r.block, got, inputs.evidence.get(&s.r.tx_hash)) {
                        Ok(p) => principal = principal.plus(p),
                        Err(why) => {
                            unpriced.get_or_insert(why);
                        }
                    }
                }
            }
        }
        liquidity += s.m.delta;
        if liquidity < 0 {
            overdrawn.get_or_insert(s.r.block);
        }
        receipts.push(RangeReceipt {
            tx_hash: s.r.tx_hash.clone(),
            block: s.r.block,
            at: s.r.at.map(|t| t.to_rfc3339()),
            action,
            liquidity_delta: s.m.delta,
            received: s.received.as_ref().ok().copied(),
            not_separable: s.received.as_ref().err().cloned(),
        });
    }
    let closed = liquidity == 0;
    let complete = mints(&first.r.receipt, inputs.wallet, id);

    // Without these there are no figures to state.
    let mut no_figures: Vec<String> = Vec::new();
    if !complete {
        no_figures.push("the receipt that mints the NFT is not on record".to_string());
    }
    if !closed {
        no_figures.push(format!("the receipts on record leave {liquidity} liquidity in the range"));
    }
    if let Some(block) = overdrawn {
        no_figures.push(format!("block {block} withdraws more liquidity than the receipts on record had deposited, so one is missing"));
    }
    no_figures.extend(steps.iter().filter_map(|s| s.received.as_ref().err().map(|why| format!("not_separable: {}: {why}", s.r.tx_hash))));
    // With these there are figures, and they are counted elsewhere or cannot be placed.
    let mut not_counted = no_figures.clone();
    if let Some(as_of) = inputs.opening_as_of {
        match first.r.at {
            None => not_counted.push("the time of its first receipt is not known, so it cannot be placed against the opening basis".to_string()),
            Some(at) if at <= as_of => {
                not_counted.push(format!("its first receipt ({}) is not after the opening basis ({})", at.to_rfc3339(), as_of.to_rfc3339()))
            }
            Some(_) => {}
        }
    }
    not_counted.extend(
        steps.iter().filter(|s| inputs.plan_hashes.contains(&s.r.tx_hash)).map(|s| format!("{} is also in the accumulation ledger as a buy", s.r.tx_hash)),
    );

    let figures = |net: std::result::Result<Legs, String>| if no_figures.is_empty() { net } else { Err(no_figures.join("; ")) };
    // (USDC spent, NOCK bought) from what went in and what came back.
    let bought = |back: Legs| Legs { usdc: paid_in.usdc - back.usdc, nock: back.nock - paid_in.nock };
    let qualifies = not_counted.is_empty();
    RangeRecord {
        position_id: format!("uniswap-v4:base:{id}"),
        nft_id: id,
        pool_id: first.m.pool.clone(),
        tick_lower: first.m.lower,
        tick_upper: first.m.upper,
        closed,
        complete,
        liquidity_left: liquidity,
        paid_in,
        withdrawn,
        claimed,
        with_fees: reading(figures(Ok(bought(withdrawn.plus(claimed)))), qualifies),
        principal_only: reading(figures(unpriced.map_or(Ok(bought(principal)), Err)), qualifies),
        receipts,
        not_counted,
    }
}

/// The counted ranges summed, one total for each reading. Pure.
pub(crate) fn range_totals(ranges: &[RangeRecord]) -> RangeTotals {
    let total = |of: fn(&RangeRecord) -> &RangeReading| -> RangeTotal {
        let blank: Vec<String> = ranges
            .iter()
            .filter(|r| r.not_counted.is_empty() && of(r).net.is_none())
            .map(|r| format!("#{}: {}", r.nft_id, of(r).reason.clone().unwrap_or_default()))
            .collect();
        if !blank.is_empty() {
            return RangeTotal { blank_reason: Some(blank.join("; ")), ..Default::default() };
        }
        let counted: Vec<&RangeRecord> = ranges.iter().filter(|r| of(r).counted).collect();
        let net = counted.iter().filter_map(|r| of(r).net).fold(Legs::default(), Legs::plus);
        RangeTotal { net: Some(net), avg_usd: avg_usd(net), counted: counted.iter().map(|r| r.nft_id).collect(), blank_reason: None }
    };
    RangeTotals { with_fees: total(|r| &r.with_fees), principal_only: total(|r| &r.principal_only) }
}
