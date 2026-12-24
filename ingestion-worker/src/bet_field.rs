//! The bet field's heavy side (#196; operator, 2026-12-06): `derived_metrics.bet_suggestion.heavy_side`.
//!
//! The bet field is every tracked WETH/NOCK bet together. Its split is the sum of the bets'
//! NOCK legs over the sum of both legs, in USD at the bet pool's price (`nock_usd` and
//! `weth_usd` of each `bets[]` line, snapshot 2.16.0); a bet with either leg unknown is left
//! out and counted, and an empty bet (its liquidity withdrawn, #216) is no part of the field.
//! The rule reads the whole field only, never one bet: a bet out of its
//! range holds one token only by construction, so on its own it is always 100% one side.
//!
//! `operator_profile.nock_bets.heavy_side_levels_pct` is a list of levels, each above 50 and
//! at most 100, ascending, with no default. The rule is tidal, not a standing alarm: an event
//! is stated, and pushed once, only when the field's NOCK or WETH share crosses a level,
//! either way, between the previous snapshot and this one. Inside a band there is no event,
//! only a quiet line with the next levels. The share compared is the one stated, to one
//! decimal, and at or above a level is past it.
//!
//! The previous share is read from the previous snapshot (the one in memory, or the latest
//! stored one after a restart): no RPC and no query of its own. A snapshot stored before
//! 2.16.0 has no legs, so they are worked out as the dashboard does: NOCK at its bet pool's
//! `usd_per_nock`, WETH at its cycle's ETH/USD. When the previous share is not known there
//! is no event, and the line says why.
//!
//! NockNock states the measurement, the level and the direction. It builds no transaction
//! and never says what to do. Pure.
use crate::*;
use serde_json::{json, Value};

pub(crate) const BET_KEY_HEAVY_LEVELS: &str = "operator_profile.nock_bets.heavy_side_levels_pct";
/// The bet field section on the dashboard and the phone (BetFieldSection, BetFieldLite).
pub(crate) const BET_FIELD_ANCHOR: &str = "#bet-field";
pub(crate) const HEAVY_FIELD_ONLY_NOTE: &str = "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.";
/// The same statement when the field counts a bet outside the bet pool (#211).
pub(crate) const HEAVY_STATEMENT_OWN_POOLS: &str = "A measurement of the bet field, each bet at its own pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.";
pub(crate) const HEAVY_STATEMENT: &str = "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.";

fn num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn fx(v: f64, dp: usize) -> String {
    let m = 10f64.powi(dp as i32);
    format!("{:.*}", dp, (v * m).round() / m + 0.0)
}

fn usd(c: i64) -> String {
    fx(c as f64 / 100.0, 2)
}

fn cents(v: f64) -> i64 {
    (v * 100.0).round() as i64
}

/// A level as the operator wrote it: 60, 62.5.
fn lvl(v: f64) -> String {
    format!("{v}")
}

/// A share to one decimal, the figure stated and compared. Pure.
fn share1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0 + 0.0
}

/// "aerodrome-cl:base:6556250" → "6556250".
fn nft_tail(pid: &str) -> &str {
    pid.rsplit(':').next().unwrap_or(pid)
}

/// The levels: `Ok(vec![])` is no rule (unset or empty). Pure.
pub(crate) fn heavy_side_levels(cfg: &NockBetsConfig) -> std::result::Result<Vec<f64>, String> {
    let Some(levels) = cfg.heavy_side_levels_pct.as_ref() else { return Ok(Vec::new()) };
    let list = format!("[{}]", levels.iter().map(|v| lvl(*v)).collect::<Vec<_>>().join(", "));
    if let Some(bad) = levels.iter().find(|v| !(v.is_finite() && **v > 50.0 && **v <= 100.0)) {
        return Err(format!("{BET_KEY_HEAVY_LEVELS} must list levels above 50 and at most 100; got {} in {list}", lvl(*bad)));
    }
    if levels.windows(2).any(|w| w[1] <= w[0]) {
        return Err(format!("{BET_KEY_HEAVY_LEVELS} must be in ascending order with no duplicates; got {list}"));
    }
    Ok(levels.clone())
}

/// One bet's two legs in cents at its pool's price (the bet pool's, or its own pool's for a
/// bet outside it, #211): the worker's `nock_usd` /
/// `weth_usd` from 2.16.0; before it, nock × pool.usd_per_nock and weth × the cycle's
/// ETH/USD, each to the cent. None when not known. Pure.
fn legs_cents(b: &Value, usd_per_nock: Option<f64>, eth_usd: Option<f64>) -> Option<(i64, i64)> {
    let o = b.as_object()?;
    let s = |k: &str| o.get(k).and_then(|v| v.as_str()).and_then(num);
    if o.contains_key("nock_usd") || o.contains_key("weth_usd") {
        return Some((cents(s("nock_usd")?), cents(s("weth_usd")?)));
    }
    if o.get("in_bet_pool").and_then(|v| v.as_bool()) == Some(false) {
        return None;
    }
    let (u, e) = (usd_per_nock?, eth_usd?);
    Some((cents(s("nock")? * u), cents(s("weth")? * e)))
}

/// A bet card's field: the counted bets with their legs in cents, and the ones left out.
pub(crate) struct FieldSplit<'a> {
    pub(crate) counted: Vec<(&'a Value, i64, i64)>,
    pub(crate) left_out: Vec<String>,
    /// Bets with no liquidity (#216): not in `bets`.
    pub(crate) empty: Vec<String>,
    pub(crate) bets: usize,
    pub(crate) block: Option<i64>,
}

impl FieldSplit<'_> {
    pub(crate) fn nock_c(&self) -> i64 {
        self.counted.iter().map(|c| c.1).sum()
    }
    pub(crate) fn weth_c(&self) -> i64 {
        self.counted.iter().map(|c| c.2).sum()
    }
    /// (NOCK %, WETH %) to one decimal, or None when the field is worth nothing.
    pub(crate) fn shares(&self) -> Option<(f64, f64)> {
        let (n, w) = (self.nock_c(), self.weth_c());
        (n + w > 0).then(|| {
            let np = n as f64 * 100.0 / (n + w) as f64;
            (share1(np), share1(100.0 - np))
        })
    }
}

/// The field of one bet card, with the ETH/USD of its own cycle. Pure.
pub(crate) fn field_split(card: &Value, eth_usd: Option<f64>) -> FieldSplit<'_> {
    let u = card.pointer("/pool/usd_per_nock").and_then(|v| v.as_str()).and_then(num);
    let bets: &[Value] = card.get("bets").and_then(|v| v.as_array()).map(Vec::as_slice).unwrap_or(&[]);
    let mut out = FieldSplit { counted: Vec::new(), left_out: Vec::new(), empty: Vec::new(), bets: 0, block: card.pointer("/pool/block").and_then(|v| v.as_i64()) };
    for b in bets {
        let id = || b.get("position_id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if b.get("status").and_then(|v| v.as_str()) == Some("empty") {
            out.empty.push(id());
            continue;
        }
        out.bets += 1;
        match legs_cents(b, u, eth_usd) {
            Some((n, w)) => out.counted.push((b, n, w)),
            None => out.left_out.push(id()),
        }
    }
    out
}

/// One level crossed between two snapshots.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LevelCrossing {
    pub(crate) side: &'static str,
    pub(crate) level: f64,
    pub(crate) rose: bool,
}

/// Every level crossed from `was` to `now` (each (NOCK %, WETH %)), on both sides. At or above
/// a level is past it. Pure.
pub(crate) fn crossings(was: (f64, f64), now: (f64, f64), levels: &[f64]) -> Vec<LevelCrossing> {
    let mut out = Vec::new();
    for (side, w, n) in [("NOCK", was.0, now.0), ("WETH", was.1, now.1)] {
        for &l in levels {
            match (w >= l, n >= l) {
                (false, true) => out.push(LevelCrossing { side, level: l, rose: true }),
                (true, false) => out.push(LevelCrossing { side, level: l, rose: false }),
                _ => {}
            }
        }
    }
    out
}

/// The crossing an event names. The highest level crossed (at a tie, the one risen past)
/// decides the side and the direction. A rise names that highest level; a fall names the
/// lowest level that side fell below, which is the level the share now sits under:
/// 100% to 69.9% NOCK "fell back below 70% NOCK", not 80%. Pure.
pub(crate) fn named_crossing(c: &[LevelCrossing]) -> Option<&LevelCrossing> {
    let by_level = |a: &&LevelCrossing, b: &&LevelCrossing| a.level.partial_cmp(&b.level).unwrap_or(std::cmp::Ordering::Equal);
    let top = c.iter().max_by(|a, b| by_level(a, b).then(a.rose.cmp(&b.rose)))?;
    if top.rose {
        return Some(top);
    }
    c.iter().filter(|x| x.side == top.side && !x.rose).min_by(by_level)
}

/// "60%, 65% and 70%".
fn and_list(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        n => format!("{} and {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

/// "3 levels crossed: 80%, 75% and 70% NOCK." with each side's levels in the order passed,
/// the named crossing's side first; the direction is said when both sides moved. Pure.
fn crossed_list(c: &[LevelCrossing], first: &LevelCrossing) -> String {
    let mut groups: Vec<(&'static str, bool)> = vec![(first.side, first.rose)];
    for x in c {
        if !groups.contains(&(x.side, x.rose)) {
            groups.push((x.side, x.rose));
        }
    }
    let both = groups.len() > 1;
    let parts: Vec<String> = groups
        .iter()
        .map(|(side, rose)| {
            let mut ls: Vec<f64> = c.iter().filter(|x| x.side == *side && x.rose == *rose).map(|x| x.level).collect();
            ls.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            if !rose {
                ls.reverse();
            }
            let names: Vec<String> = ls.iter().map(|l| format!("{}%", lvl(*l))).collect();
            let dir = if both { if *rose { " (rose)" } else { " (fell)" } } else { "" };
            format!("{} {side}{dir}", and_list(&names))
        })
        .collect();
    format!("{} levels crossed: {}.", c.len(), and_list(&parts))
}

/// The next levels from the shares now: up and down on the heavier side, or the other
/// side's first level when the heavier side is below every level. Pure.
pub(crate) fn next_levels_text(now: (f64, f64), levels: &[f64]) -> String {
    let Some(&first) = levels.first() else { return String::new() };
    let (np, wp) = now;
    if np == wp {
        return format!("next levels {}% NOCK and {}% WETH", lvl(first), lvl(first));
    }
    let (side, x, other) = if np > wp { ("NOCK", np, "WETH") } else { ("WETH", wp, "NOCK") };
    let up = levels.iter().find(|l| **l > x);
    let down = levels.iter().rev().find(|l| **l <= x);
    match (up, down) {
        (Some(u), Some(d)) => format!("next levels {}% {side} (up) and {}% {side} (down)", lvl(*u), lvl(*d)),
        (Some(u), None) => format!("next levels {}% {side} (up) and {}% {other} (the other side)", lvl(*u), lvl(first)),
        (None, Some(d)) => format!("past every level; the next is {}% {side} (down)", lvl(*d)),
        (None, None) => String::new(),
    }
}

/// The `heavy_side` block of a bet card. `card` and `eth_usd` are this snapshot's; `prev` is
/// the previous snapshot's bet card and ETH/USD, or why there is none. Statuses: `no_bets`,
/// `not_valued`, `no_setting`, `invalid`, `previous_unknown`, `in_band` and `crossed`.
/// Pure.
pub(crate) fn bet_field_block(card: &Value, eth_usd: Option<f64>, cfg: &NockBetsConfig, prev: std::result::Result<(&Value, Option<f64>), &str>) -> Value {
    let levels = heavy_side_levels(cfg);
    let now = field_split(card, eth_usd);
    let (nock_c, weth_c) = (now.nock_c(), now.weth_c());
    let shares = now.shares();
    let all_bets: &[Value] = card.get("bets").and_then(|v| v.as_array()).map(Vec::as_slice).unwrap_or(&[]);
    let outside = |id: &str| all_bets.iter().any(|b| b.get("position_id").and_then(|v| v.as_str()) == Some(id) && b.get("in_bet_pool").and_then(|v| v.as_bool()) == Some(false));
    let own_pools = now.counted.iter().any(|c| c.0.get("price_from").and_then(|v| v.as_str()) == Some("own_pool"));
    let left_out_text = if now.left_out.is_empty() {
        String::new()
    } else {
        let ids: Vec<String> = now.left_out.iter().map(|p| format!("#{}", nft_tail(p))).collect();
        format!(
            " {} bet{} left out ({}): {} NOCK and WETH were not valued at {} this cycle.",
            now.left_out.len(),
            if now.left_out.len() == 1 { "" } else { "s" },
            ids.join(", "),
            if now.left_out.len() == 1 { "its" } else { "their" },
            // A bet outside the bet pool is valued at its own pool's price (#211).
            match (now.left_out.iter().all(|id| outside(id)), now.left_out.len()) {
                (true, 1) => "its own pool's price",
                (true, _) => "their own pools' prices",
                _ if now.left_out.iter().any(|id| outside(id)) => "the price of the pool each is in",
                _ => "the bet pool's price",
            },
        )
    };
    // Why nothing is counted while bets are still tracked (#216).
    let empty_text = if now.empty.is_empty() {
        String::new()
    } else {
        let ids: Vec<String> = now.empty.iter().map(|p| format!("#{}", nft_tail(p))).collect();
        let one = ids.len() == 1;
        format!(" {} bet{} {} empty ({}): {} liquidity was withdrawn.", ids.len(), if one { "" } else { "s" }, if one { "is" } else { "are" }, ids.join(", "), if one { "its" } else { "their" })
    };
    // The previous share, or why it is not known.
    let previous: std::result::Result<((f64, f64), Option<i64>), String> = match prev {
        Err(why) => Err(why.to_string()),
        Ok((pc, pe)) => {
            let p = field_split(pc, pe);
            if p.bets == 0 {
                Err("the previous snapshot counted no bets".to_string())
            } else {
                match p.shares() {
                    Some(s) => Ok((s, p.block)),
                    None => Err("the previous snapshot's bets were not valued at its bet pool's price".to_string()),
                }
            }
        }
    };
    let at_block = |b: Option<i64>, fallback: &str| b.map(|b| format!(" at block {b}")).unwrap_or_else(|| fallback.to_string());
    let mut crossing = Value::Null;
    let mut heavy_bets: Vec<Value> = Vec::new();
    let split_text = |np: f64, wp: f64| format!("Bet field: {}% NOCK, {}% WETH", fx(np, 1), fx(wp, 1));
    let (status, text) = match (&levels, shares) {
        (Err(e), _) if now.bets == 0 => ("invalid", format!("Bet field: no bets counted this cycle; {e}, so no heavy-side rule applies.{empty_text}")),
        (_, _) if now.bets == 0 => ("no_bets", format!("Bet field: no bets counted this cycle.{empty_text}")),
        (Err(e), Some((np, wp))) => ("invalid", format!("{}; {e}, so no heavy-side rule applies.{left_out_text}", split_text(np, wp))),
        (Err(e), None) => ("invalid", format!("Bet field: no bet's NOCK and WETH were valued at the bet pool's price this cycle; {e}, so no heavy-side rule applies.{left_out_text}")),
        (Ok(_), None) => ("not_valued", format!("Bet field: no bet's NOCK and WETH were valued at the bet pool's price this cycle, so the split is not known.{left_out_text}")),
        (Ok(l), Some((np, wp))) if l.is_empty() => ("no_setting", format!("{}; no heavy-side levels are configured ({BET_KEY_HEAVY_LEVELS}).{left_out_text}", split_text(np, wp))),
        (Ok(l), Some((np, wp))) => {
            let next = next_levels_text((np, wp), l);
            match &previous {
                Err(why) => ("previous_unknown", format!("{}; {next}; no crossing is measured this cycle: {why}.{left_out_text}", split_text(np, wp))),
                Ok((was, prev_block)) => {
                    let cs = crossings(*was, (np, wp), l);
                    match named_crossing(&cs) {
                        None => ("in_band", format!("{}; {next}.{left_out_text}", split_text(np, wp))),
                        Some(c) => {
                            let (side, other, sc, oc) = if c.side == "NOCK" { ("NOCK", "WETH", nock_c, weth_c) } else { ("WETH", "NOCK", weth_c, nock_c) };
                            let (now_pct, was_pct) = if side == "NOCK" { (np, was.0) } else { (wp, was.1) };
                            let head = if c.rose { format!("rose past {}% {side}", lvl(c.level)) } else { format!("fell back below {}% {side}", lvl(c.level)) };
                            let mut push = format!(
                                "Bet field {head}: now {}% {side} (${} {side}, ${} {other}){}; it was {}%{}.",
                                fx(now_pct, 1),
                                usd(sc),
                                usd(oc),
                                at_block(now.block, " this cycle"),
                                fx(was_pct, 1),
                                at_block(*prev_block, " in the previous snapshot"),
                            );
                            if cs.len() > 1 {
                                push.push(' ');
                                push.push_str(&crossed_list(&cs, c));
                            }
                            let holders: Vec<&(&Value, i64, i64)> = now.counted.iter().filter(|x| if side == "NOCK" { x.1 > 0 } else { x.2 > 0 }).collect();
                            heavy_bets = holders
                                .iter()
                                .map(|x| {
                                    let pid = x.0.get("position_id").and_then(|v| v.as_str()).unwrap_or("");
                                    json!({
                                        "position_id": pid,
                                        "nft_id": nft_tail(pid),
                                        "status": x.0.get("status").cloned().unwrap_or(Value::Null),
                                        "side_usd": usd(if side == "NOCK" { x.1 } else { x.2 }),
                                        "nock_usd": usd(x.1),
                                        "weth_usd": usd(x.2),
                                        "total_usd": usd(x.1 + x.2),
                                    })
                                })
                                .collect();
                            let holders_text = if holders.is_empty() {
                                format!(" No bet holds {side}.")
                            } else {
                                format!(
                                    " Bets holding {side}: {}.",
                                    holders
                                        .iter()
                                        .map(|x| {
                                            let pid = x.0.get("position_id").and_then(|v| v.as_str()).unwrap_or("");
                                            format!("#{} ${} {side} of ${}", nft_tail(pid), usd(if side == "NOCK" { x.1 } else { x.2 }), usd(x.1 + x.2))
                                        })
                                        .collect::<Vec<_>>()
                                        .join("; ")
                                )
                            };
                            crossing = json!({
                                "side": side,
                                "level_pct": lvl(c.level),
                                "direction": if c.rose { "rose" } else { "fell" },
                                "now_pct": fx(now_pct, 1),
                                "was_pct": fx(was_pct, 1),
                                "count": cs.len(),
                                "levels_crossed": cs.iter().map(|x| json!({ "side": x.side, "level_pct": lvl(x.level), "direction": if x.rose { "rose" } else { "fell" } })).collect::<Vec<_>>(),
                                "push": push,
                            });
                            ("crossed", format!("{push}{holders_text}{left_out_text}"))
                        }
                    }
                }
            }
        }
    };
    let (prev_status, prev_reason, prev_pcts, prev_block) = match &previous {
        Ok((s, b)) => ("known", None, Some(*s), *b),
        Err(why) => ("unknown", Some(why.clone()), None, None),
    };
    json!({
        "setting_key": BET_KEY_HEAVY_LEVELS,
        "levels_pct": cfg.heavy_side_levels_pct.as_ref().map(|l| l.iter().map(|v| lvl(*v)).collect::<Vec<_>>()),
        "invalid": levels.as_ref().err(),
        "status": status,
        "block": now.block,
        "nock_usd": shares.map(|_| usd(nock_c)),
        "weth_usd": shares.map(|_| usd(weth_c)),
        "total_usd": shares.map(|_| usd(nock_c + weth_c)),
        "nock_pct": shares.map(|s| fx(s.0, 1)),
        "weth_pct": shares.map(|s| fx(s.1, 1)),
        "bets_counted": now.counted.len(),
        "bets_left_out": now.left_out.len(),
        "left_out": now.left_out,
        "previous": {
            "status": prev_status,
            "reason": prev_reason,
            "nock_pct": prev_pcts.map(|s| fx(s.0, 1)),
            "weth_pct": prev_pcts.map(|s| fx(s.1, 1)),
            "block": prev_block,
        },
        "crossing": crossing,
        "heavy_bets": heavy_bets,
        "anchor": BET_FIELD_ANCHOR,
        "text": text,
        "field_only_note": HEAVY_FIELD_ONLY_NOTE,
        "statement": if own_pools { HEAVY_STATEMENT_OWN_POOLS } else { HEAVY_STATEMENT },
    })
}

fn eth_of(data: &SnapshotData) -> Option<f64> {
    data.derived_metrics.global_status.eth_price_usd.as_deref().and_then(num).filter(|v| *v > 0.0)
}

/// Fill `derived_metrics.bet_suggestion.heavy_side` against the previous snapshot. Nothing
/// without a bet card. Pure.
pub(crate) fn attach_bet_field(data: &mut SnapshotData, profile: &OperatorProfile, prev: Option<&SnapshotData>) {
    let Some(cfg) = profile.nock_bets.as_ref() else { return };
    let eth = eth_of(data);
    let Some(card) = data.derived_metrics.bet_suggestion.as_ref() else { return };
    let prev_arg = match prev {
        None => Err("there is no previous snapshot to compare with"),
        Some(p) => match p.derived_metrics.bet_suggestion.as_ref() {
            None => Err("the previous snapshot has no bet card"),
            Some(c) => Ok((c, eth_of(p))),
        },
    };
    let block = bet_field_block(card, eth, cfg, prev_arg);
    if let Some(c) = data.derived_metrics.bet_suggestion.as_mut() {
        c["heavy_side"] = block;
    }
}

/// The one line a crossing pushes, or None. Decided against the previous snapshot, so a
/// crossing is pushed by the cycle that measures it and not by the next one. Pure.
pub(crate) fn bet_field_push(data: &SnapshotData) -> Option<String> {
    data.derived_metrics.bet_suggestion.as_ref()?.pointer("/heavy_side/crossing/push").and_then(|v| v.as_str()).map(str::to_string)
}
