//! The reserve below the ladder bottom (#204): a note beside the reserve event.
//!
//! The reserve event (`reserve_below`, events.rs) is top of page whenever wallet USDC alone
//! is under the standing reserve. The ladder's reserve gate allows that, because the NOCK
//! ranges still hold USDC at the ladder bottom: the stable balance there is the reserve.
//! Below the bottom those ranges keep buying NOCK with that USDC, so the stable balance
//! keeps falling. This module states where, by how much, and its limit, and what a tracked
//! cap would hand back in USDC if NOCK rose through its top.
//!
//! - The stable balance at a price is wallet USDC plus the USDC every NOCK range holds when
//!   every pool has moved by the same ratio from its own price (`ladder::existing_at_ratio`,
//!   the model the reserve gate and the ladder simulator use). Wallet USDC is spent by no
//!   range, so as NOCK goes toward zero the shortfall approaches the reserve less wallet
//!   USDC and never exceeds it.
//! - The prices are the ladder bottom, the steps `RESERVE_PATH_STEPS` of it (display
//!   constants, not settings), and the price under the bottom where each concentrated range
//!   runs out of USDC.
//! - Only above the ladder bottom: below it the below-bottom block (#198) speaks.
//! - A measurement: it never changes the event's tier, the directive, a push or an amount.
//!   No RPC; read from the assembled snapshot. Pure.
use crate::ladder::{existing_at_ratio, stored_book};
use crate::*;
use serde_json::{json, Value};

/// The steps under the ladder bottom at which the path is stated, as fractions of it.
/// Display constants, not settings.
pub(crate) const RESERVE_PATH_STEPS: [f64; 3] = [0.9, 0.75, 0.5];

/// Two prices closer than this (relative) are one point; a range's edge wins.
const SAME_POINT: f64 = 0.005;

/// What the reserve event carries from here: the note, its flat numbers and the path.
pub(crate) struct ReservePath {
    pub(crate) note: String,
    pub(crate) numbers: serde_json::Map<String, Value>,
    pub(crate) path: Vec<Value>,
}

fn m2(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0 + 0.0;
    format!("{:.2}", r)
}

fn usd5(v: f64) -> String {
    format!("{:.5}", v)
}

fn usd8(v: f64) -> String {
    format!("{:.8}", v)
}

fn f(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// The ratio to its own price now at which a concentrated USDC/NOCK range holds no USDC
/// (it is all NOCK below it). None for full range, an empty range, a range that is not a
/// USDC/NOCK pair, or one that holds no USDC now. Pure.
pub(crate) fn usdc_out_ratio(p: &RawPosition) -> Option<f64> {
    if is_full_range(p.tick_lower, p.tick_upper) || p.liquidity == 0 {
        return None;
    }
    let nock_is_1 = is_nock_token(&p.token1);
    let usdc_side = if nock_is_1 { is_usdc_token(&p.token0) } else { is_usdc_token(&p.token1) && is_nock_token(&p.token0) };
    if !usdc_side {
        return None;
    }
    let s0 = sqrt_price_x96_to_raw(p.sqrt_price_x96).sqrt();
    // NOCK as token1: s = s0 / sqrt(r) and USDC (token0) is gone once s >= sb.
    // NOCK as token0: s = s0 * sqrt(r) and USDC (token1) is gone once s <= sa.
    let r = if nock_is_1 { (s0 / tick_sqrt_price(p.tick_upper)).powi(2) } else { (tick_sqrt_price(p.tick_lower) / s0).powi(2) };
    (r.is_finite() && r > 0.0 && r < 1.0).then_some(r)
}

/// Wallet USDC plus the USDC every NOCK range holds when NOCK is at `price`, every pool
/// having moved by `price / spot` from its own price. Pure.
pub(crate) fn stable_at_price(positions: &[RawPosition], spot: f64, wallet: f64, price: f64) -> f64 {
    let r = price / spot;
    wallet + positions.iter().map(|p| existing_at_ratio(p, r).0).sum::<f64>()
}

/// "#3163450", or the position id when it has no NFT.
fn short_name(p: &RawPosition) -> String {
    if p.nft_id > 0 { format!("#{}", p.nft_id) } else { p.position_id.clone() }
}

/// The note and its figures, or None when it does not apply: no ladder bottom set, wallet
/// USDC at or above the reserve, or NOCK at or under the bottom. `reserve` and `wallet` are
/// the event's own figures. Pure.
pub(crate) fn reserve_path(data: &SnapshotData, reserve: f64, wallet: f64) -> Option<ReservePath> {
    let bottom = data.derived_metrics.global_status.ladder_bottom_usd.as_deref().and_then(f).filter(|v| *v > 0.0)?;
    if wallet >= reserve {
        return None;
    }
    let book = stored_book(data);
    let spot = book.raw.spot_price_nock_usd;
    if !(spot.is_finite() && spot > bottom) {
        return None;
    }
    let max_short = reserve - wallet;
    let mut numbers = serde_json::Map::new();
    numbers.insert("ladder_bottom_usd".into(), json!(usd8(bottom)));
    numbers.insert("max_shortfall_usdc".into(), json!(m2(max_short)));
    if !book.problems.is_empty() {
        let note = format!(
            "Below your ${} ladder bottom: not measured, because a NOCK range could not be rebuilt from the snapshot ({}). Wallet USDC (${}) is spent by no range, so the shortfall is at most ${}.",
            usd5(bottom),
            book.problems.join("; "),
            m2(wallet),
            m2(max_short)
        );
        numbers.insert("stable_at_bottom_usdc".into(), Value::Null);
        return Some(ReservePath { note, numbers, path: Vec::new() });
    }
    let stable_at = |price: f64| stable_at_price(&book.raw.positions, spot, wallet, price);

    // The points under the bottom: the steps, and each range's USDC-out price (which wins
    // over a step within SAME_POINT).
    let mut points: Vec<(f64, Option<(String, String)>)> = Vec::new();
    for p in &book.raw.positions {
        if let Some(r) = usdc_out_ratio(p) {
            let price = spot * r;
            if price < bottom * (1.0 - SAME_POINT) {
                points.push((price, Some((short_name(p), p.position_id.clone()))));
            }
        }
    }
    for s in RESERVE_PATH_STEPS {
        let price = bottom * s;
        if !points.iter().any(|(q, _)| (q / price - 1.0).abs() < SAME_POINT) {
            points.push((price, None));
        }
    }
    points.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let at_bottom = stable_at(bottom);
    let head = at_bottom - reserve;
    numbers.insert("stable_at_bottom_usdc".into(), json!(m2(at_bottom)));
    numbers.insert("ranges_usdc_at_bottom".into(), json!(m2(at_bottom - wallet)));
    let mut path = vec![json!({
        "price_usd": usd8(bottom),
        "stable_usdc": m2(at_bottom),
        "vs_reserve_usdc": m2(head),
        "mark": "ladder_bottom",
        "position_id": Value::Null,
    })];
    let mut steps: Vec<String> = Vec::new();
    for (price, edge) in &points {
        let st = stable_at(*price);
        let d = st - reserve;
        path.push(json!({
            "price_usd": usd8(*price),
            "stable_usdc": m2(st),
            "vs_reserve_usdc": m2(d),
            "mark": if edge.is_some() { "range_bottom" } else { "step" },
            "position_id": edge.as_ref().map(|e| e.1.clone()),
        }));
        let what = if d < 0.0 { format!("${} short", m2(-d)) } else { format!("${} over", m2(d)) };
        steps.push(match edge.as_ref().map(|e| &e.0) {
            Some(n) => format!("{what} at ${} (the bottom of {n}: all NOCK under it)", usd5(*price)),
            None => format!("{what} at ${}", usd5(*price)),
        });
    }

    let mut note = if head >= -0.005 {
        format!(
            "At your ${} ladder bottom the reserve holds: wallet USDC ${} + ${} your NOCK ranges still hold there = ${} (${} over). Below it those ranges keep buying NOCK with that USDC: {}. Wallet USDC is spent by no range, so the most it can be short is ${}.",
            usd5(bottom),
            m2(wallet),
            m2(at_bottom - wallet),
            m2(at_bottom),
            m2(head.max(0.0)),
            steps.join(", "),
            m2(max_short)
        )
    } else {
        format!(
            "At your ${} ladder bottom the stable balance is ${} (wallet USDC ${} + ${} your NOCK ranges still hold there): ${} short of the reserve there already. Below it those ranges keep buying NOCK with that USDC: {}. Wallet USDC is spent by no range, so the most it can be short is ${}.",
            usd5(bottom),
            m2(at_bottom),
            m2(wallet),
            m2(at_bottom - wallet),
            m2(-head),
            steps.join(", "),
            m2(max_short)
        )
    };

    // The cap's way back (#204): a tracked cap that holds NOCK is all USDC above its top.
    let caps: Vec<&LadderReading> = data
        .ladders
        .iter()
        .filter(|l| l.rung.as_deref() == Some("cap"))
        .filter(|l| f(&l.nock_now).map_or(false, |n| n > 0.0))
        .collect();
    let cap_top = caps.iter().filter_map(|l| l.high_price_usd.as_deref().and_then(f)).fold(None::<f64>, |a, v| Some(a.map_or(v, |a| a.max(v))));
    let cap_usdc: Option<f64> = caps.iter().map(|l| l.vs_top.usdc_at_top.as_deref().and_then(f)).sum();
    if let (false, Some(top), Some(usdc)) = (caps.is_empty(), cap_top, cap_usdc) {
        let names: Vec<String> = caps.iter().map(|l| format!("#{}", l.position_id.rsplit(':').next().unwrap_or(&l.position_id))).collect();
        let after = wallet + usdc;
        let rest = reserve - after;
        let whose = if caps.len() == 1 { format!("cap {}", names[0]) } else { format!("caps {}", names.join(", ")) };
        let tail = if rest <= 0.005 {
            format!("which covers the ${} shortfall", m2(max_short))
        } else {
            format!("${} short of ${}", m2(rest), m2(reserve))
        };
        note.push_str(&format!(
            " Above ${}, {whose} {} all USDC, ${}; withdrawn there, wallet USDC would be ${}, {tail}.",
            usd5(top),
            if caps.len() == 1 { "is" } else { "are" },
            m2(usdc),
            m2(after)
        ));
        numbers.insert("cap_top_usd".into(), json!(usd8(top)));
        numbers.insert("cap_usdc_at_top".into(), json!(m2(usdc)));
        numbers.insert("wallet_usdc_if_cap_withdrawn_at_top".into(), json!(m2(after)));
    }
    Some(ReservePath { note, numbers, path })
}
