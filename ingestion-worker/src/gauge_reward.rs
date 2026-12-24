//! AERO proven by the gauge's own event (#222).
//!
//! The Aero app claims a staked position's AERO inside the transaction that withdraws or
//! tops up the position. `record-harvest` refuses such a transaction, because what else it
//! moves is principal it cannot split (PRINCIPAL_NOT_SEPARABLE) or a deposit (NOT_A_CLAIM, or
//! DEPOSIT_NOT_SEPARABLE and NO_FEES_NETTED for a Uniswap v4 one).
//! The AERO in it is still separable: the gauge states it in its own `EmissionsClaimed`
//! event, and AERO is minted to the wallet for the same amount. Only that AERO is booked;
//! every other leg is left out and named in the answer.
//!
//! The proof needs all of:
//! - the wallet sent the transaction;
//! - a claim event emitted by a gauge NockNock knows (`known_gauges`), of that gauge's own
//!   kind, naming the wallet as both the claimer and the recipient. An event proves
//!   nothing by its topic: any contract can emit it;
//! - AERO `Transfer` logs from the zero address to the wallet whose sum is exactly the sum
//!   of those events. Any difference is refused, never booked in part.
//!
//! AERO that reaches the wallet any other way (bought, or returned by a pool) is not a
//! reward and is one of the legs left out.
use crate::*;

/// CL gauge `EmissionsClaimed(address indexed, uint256 indexed tokenId, address indexed,
/// uint256 amount)`; ONCHAIN_INTEGRATION.md §9. On every receipt read, both addresses are
/// the wallet, so which of them is the recipient is not relied on.
pub(crate) const CL_EMISSIONS_CLAIMED_TOPIC: &str =
    "0x7b6bd720815adbeaaaed4fc759e1a535705901f33709fbb33e62ee9a89427bb1";
/// Basic gauge `EmissionsClaimed(address indexed, address indexed, uint256 amount)`: the
/// same event without a token id.
pub(crate) const BASIC_EMISSIONS_CLAIMED_TOPIC: &str =
    "0x41a8f9b73fc5b26eed668484bc6e1ca460c33a1be2aaf9cc8d6ae0f6dd67a968";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum GaugeKind {
    Basic,
    Cl,
}

/// The gauges the operator's positions have been staked in, lower case. They are listed
/// here so that a claim stays provable after its position is closed, untracked or removed
/// from config.yaml. Never add one from a receipt alone. How each was checked:
/// - 0xc82782ee…3526: the USDC/NOCK basic pool's gauge (rewards.rs, claim call proven).
/// - 0x3bf70c88…60fd: the WETH/NOCK CL200 pool's gauge (rewards.rs, claim call proven).
/// - 0x46a9dca7…89fb: the WETH/USDC CL50 pool 0x4a7af46b…366c answers `gauge()` with it, and
///   that pool's `factory()` is the Aero CL factory (read 2026-12-23).
pub(crate) const RECORDED_GAUGES: [(&str, GaugeKind); 3] = [
    ("0xc82782ee66d82c4d19db0429652091a085083526", GaugeKind::Basic),
    ("0x3bf70c880adc8370917994ab0df68e763b7a60fd", GaugeKind::Cl),
    ("0x46a9dca72d78366571be583aa69c1dc16e6889fb", GaugeKind::Cl),
];

fn gauge_kind_of(protocol: &str) -> Option<GaugeKind> {
    match Protocol::parse(protocol)? {
        Protocol::AeroBasic => Some(GaugeKind::Basic),
        Protocol::AeroCl => Some(GaugeKind::Cl),
        _ => None,
    }
}

/// Every gauge a claim event is believed from: the recorded ones, each `gauge_address` in
/// config.yaml, and each gauge the latest cycle read for a position (a CL position's gauge
/// comes from its own pool; this covers positions tracked from the database). Pure.
pub(crate) fn known_gauges(positions: &[PositionConfig], snapshot: Option<&SnapshotData>) -> Vec<(String, GaugeKind)> {
    let mut out: Vec<(String, GaugeKind)> = RECORDED_GAUGES.iter().map(|(a, k)| (a.to_string(), *k)).collect();
    let configured = positions.iter().filter_map(|p| Some((p.gauge_address.clone()?, gauge_kind_of(&p.protocol)?)));
    let read = snapshot
        .into_iter()
        .flat_map(|s| s.positions.iter())
        .filter_map(|p| Some((p.collectible_reward.as_ref()?.gauge.clone()?, gauge_kind_of(&p.protocol)?)));
    for (address, kind) in configured.chain(read) {
        let address = address.trim().to_lowercase();
        if !address.is_empty() && !out.iter().any(|(a, _)| *a == address) {
            out.push((address, kind));
        }
    }
    out
}

/// AERO a receipt proves the wallet was paid as a gauge reward.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ProvenAero {
    /// The ledger row: the AERO minted to the wallet, equal to what the gauges state.
    pub(crate) row: ParsedHarvestTransfer,
    pub(crate) amount_raw: u128,
    /// The gauges whose events prove it, lower case.
    pub(crate) gauges: Vec<String>,
}

fn is_zero_address(a: &str) -> bool {
    a.trim_start_matches("0x").chars().all(|c| c == '0')
}

/// The AERO reward this receipt proves. `Ok(None)`: it holds no trace of one (no AERO
/// minted to the wallet and no claim event naming it from a known gauge). `Err`: there is
/// one, and why it is not proven. Pure.
pub(crate) fn prove_aero_reward(
    receipt: &serde_json::Value,
    wallet: &str,
    gauges: &[(String, GaugeKind)],
) -> std::result::Result<Option<ProvenAero>, String> {
    let wallet_word = format!("000000000000000000000000{}", wallet.trim_start_matches("0x").to_lowercase());
    let mut stated: u128 = 0;
    let mut proving: Vec<String> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut events = 0usize;
    for log in receipt.get("logs").and_then(|l| l.as_array()).into_iter().flatten() {
        let topics: Vec<String> = log
            .get("topics")
            .and_then(|t| t.as_array())
            .into_iter()
            .flatten()
            .map(|t| t.as_str().unwrap_or("").to_lowercase())
            .collect();
        let kind = match topics.first().map(String::as_str) {
            Some(CL_EMISSIONS_CLAIMED_TOPIC) => GaugeKind::Cl,
            Some(BASIC_EMISSIONS_CLAIMED_TOPIC) => GaugeKind::Basic,
            _ => continue,
        };
        let address = log.get("address").and_then(|a| a.as_str()).unwrap_or("").to_lowercase();
        let names_wallet = |i: usize| topics.get(i).is_some_and(|t| t.trim_start_matches("0x") == wallet_word);
        if !gauges.iter().any(|(a, k)| *a == address && *k == kind) {
            if (1..topics.len()).any(names_wallet) && !unknown.contains(&address) {
                unknown.push(address);
            }
            continue;
        }
        let (expected_topics, recipient) = match kind {
            GaugeKind::Cl => (4, 3),
            GaugeKind::Basic => (3, 2),
        };
        if !names_wallet(1) && !names_wallet(recipient) {
            continue;
        }
        let words = data_words(log);
        let amount = (words.len() == 1).then(|| word_u128(&words[0])).flatten();
        let (true, Some(amount)) = (topics.len() == expected_topics, amount) else {
            return Err(format!("the claim event of gauge {address} could not be read"));
        };
        if !(names_wallet(1) && names_wallet(recipient)) {
            return Err(format!("the claim event of gauge {address} names the wallet and another account"));
        }
        events += 1;
        stated = stated.checked_add(amount).ok_or("the gauges' claim events overflow 128 bits")?;
        if !proving.contains(&address) {
            proving.push(address);
        }
    }
    let mints: Vec<ParsedHarvestTransfer> = parse_harvest_transfers(receipt, wallet)
        .into_iter()
        .filter(|t| t.token_symbol == "AERO" && is_zero_address(&t.from_address))
        .collect();
    let minted = merge_harvest_transfers(mints).map_err(|e| e.to_string())?.into_iter().next();
    let minted_raw: u128 = minted.as_ref().and_then(|t| t.amount_raw.parse().ok()).unwrap_or(0);
    if events == 0 {
        if minted_raw == 0 {
            return Ok(None);
        }
        let seen = if unknown.is_empty() {
            String::new()
        } else {
            format!("; the claim event naming it comes from {}, which is not a gauge NockNock knows", unknown.join(", "))
        };
        return Err(format!(
            "{} AERO is minted to the wallet, but no claim event of a gauge NockNock knows states it{seen}",
            format_units(minted_raw, AERO_DECIMALS)
        ));
    }
    if stated != minted_raw {
        return Err(format!(
            "the gauge's claim event states {} AERO and {} AERO is minted to the wallet; they must be equal",
            format_units(stated, AERO_DECIMALS),
            format_units(minted_raw, AERO_DECIMALS)
        ));
    }
    let sent_by_wallet = receipt.get("from").and_then(|f| f.as_str()).is_some_and(|f| f.eq_ignore_ascii_case(wallet));
    if !sent_by_wallet {
        return Err("the tracked wallet did not send this transaction".to_string());
    }
    // A claim of nothing: the event states zero and nothing was minted.
    let Some(row) = minted.filter(|_| minted_raw > 0) else {
        return Ok(None);
    };
    Ok(Some(ProvenAero { row, amount_raw: minted_raw, gauges: proving }))
}

/// One movement of the transaction that was not recorded.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct LeftOutLeg {
    /// "received" | "paid", from the wallet's side.
    pub(crate) direction: &'static str,
    /// Null for a token NockNock does not book: its amount is given raw only.
    pub(crate) token_symbol: Option<String>,
    pub(crate) token_address: String,
    pub(crate) amount_raw: String,
    pub(crate) amount_human: Option<String>,
}

/// What a recording of only the proven AERO left out, and why.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(crate) struct LeftOut {
    /// The refusal the rest of the transaction got: PRINCIPAL_NOT_SEPARABLE | NOT_A_CLAIM |
    /// DEPOSIT_NOT_SEPARABLE | NO_FEES_NETTED.
    pub(crate) code: String,
    pub(crate) reason: String,
    /// The gauges whose own claim events prove the AERO.
    pub(crate) proven_by: Vec<String>,
    pub(crate) legs: Vec<LeftOutLeg>,
    pub(crate) statement: String,
}

/// Every ERC-20 transfer to or from the wallet, per token and direction, except the proven
/// AERO; ETH a Uniswap position manager unwrapped for it; and the ETH the transaction sent.
/// ETH a contract pays the wallet leaves no log and cannot be listed. Pure.
fn left_out_legs(receipt: &serde_json::Value, wallet: &str, tx_value_wei: u128, proven: &ProvenAero) -> std::result::Result<Vec<LeftOutLeg>, String> {
    let wallet_word = format!("000000000000000000000000{}", wallet.trim_start_matches("0x").to_lowercase());
    let mut sums: Vec<(&'static str, String, u128)> = Vec::new();
    let mut add = |direction: &'static str, token: String, amount: u128| -> std::result::Result<(), String> {
        match sums.iter_mut().find(|(d, t, _)| *d == direction && *t == token) {
            Some((_, _, sum)) => *sum = sum.checked_add(amount).ok_or(format!("the transfers of {token} overflow 128 bits"))?,
            None => sums.push((direction, token, amount)),
        }
        Ok(())
    };
    for log in receipt.get("logs").and_then(|l| l.as_array()).into_iter().flatten() {
        let topics: Vec<&str> = log.get("topics").and_then(|t| t.as_array()).into_iter().flatten().filter_map(|t| t.as_str()).collect();
        if topics.len() != 3 || !topics[0].eq_ignore_ascii_case(TRANSFER_EVENT_TOPIC) {
            continue;
        }
        let is_wallet = |t: &str| t.trim_start_matches("0x").eq_ignore_ascii_case(&wallet_word);
        let (paid, received) = (is_wallet(topics[1]), is_wallet(topics[2]));
        if !paid && !received {
            continue;
        }
        let token = log.get("address").and_then(|a| a.as_str()).unwrap_or("?").to_lowercase();
        let amount = data_words(log).first().and_then(|w| word_u128(w)).ok_or(format!("a transfer of {token} could not be read"))?;
        if paid {
            add("paid", token.clone(), amount)?;
        }
        if received {
            add("received", token, amount)?;
        }
    }
    for t in parse_harvest_transfers(receipt, wallet).iter().filter(|t| t.token_symbol == "ETH") {
        add("received", NATIVE_ETH_LEDGER_ADDRESS.to_lowercase(), t.amount_raw.parse().map_err(|_| "an ETH amount could not be read")?)?;
    }
    add("paid", NATIVE_ETH_LEDGER_ADDRESS.to_lowercase(), tx_value_wei)?;
    let mut legs = Vec::new();
    for (direction, token, sum) in sums {
        let is_aero_in = direction == "received" && token.eq_ignore_ascii_case(AERO_BASE);
        let amount = if is_aero_in { sum.saturating_sub(proven.amount_raw) } else { sum };
        if amount == 0 {
            continue;
        }
        let known = if token.eq_ignore_ascii_case(AERO_BASE) {
            Some(("AERO".to_string(), AERO_DECIMALS))
        } else if token.eq_ignore_ascii_case(NATIVE_ETH_LEDGER_ADDRESS) {
            Some(("ETH".to_string(), 18))
        } else {
            token_info(&token).ok().map(|t| (t.symbol, t.decimals))
        };
        legs.push(LeftOutLeg {
            direction,
            token_symbol: known.as_ref().map(|(s, _)| s.clone()),
            token_address: token,
            amount_raw: amount.to_string(),
            amount_human: known.map(|(_, d)| format_units(amount, d)),
        });
    }
    Ok(legs)
}

/// What is left out when only the proven AERO of a refused transaction is recorded. Pure.
pub(crate) fn left_out_of(
    receipt: &serde_json::Value,
    wallet: &str,
    tx_value_wei: u128,
    refusal: &PrincipalRefusal,
    proven: &ProvenAero,
) -> std::result::Result<LeftOut, String> {
    let legs = left_out_legs(receipt, wallet, tx_value_wei, proven)?;
    let listed = if legs.is_empty() {
        "no other token transfer to or from the wallet".to_string()
    } else {
        legs.iter()
            .map(|l| match (&l.token_symbol, &l.amount_human) {
                (Some(s), Some(a)) => format!("{} {a} {s}", l.direction),
                _ => format!("{} {} raw units of token {}", l.direction, l.amount_raw, l.token_address),
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let statement = format!(
        "Only the {} AERO that gauge {} states in its own claim event is in the ledger. Every other leg of this transaction was left out and is not in the tax export: {listed}. Why: {}. ETH a contract pays the wallet leaves no log and is not listed here.",
        proven.row.amount_human,
        proven.gauges.join(", "),
        refusal.detail
    );
    Ok(LeftOut { code: refusal.code.to_string(), reason: refusal.detail.clone(), proven_by: proven.gauges.clone(), legs, statement })
}
