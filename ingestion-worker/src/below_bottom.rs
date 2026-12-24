//! Below the ladder bottom (issue #198, operator decisions 2026-12-06):
//! `derived_metrics.below_bottom`.
//!
//! NOCK fell below the $0.01 ladder bottom from 2026-12-05 18:07Z to 2026-12-06 15:22Z and
//! nothing said so. Four rules, every setting under `operator_profile.below_bottom`, none
//! with a default (a rule is off until all its settings are set, and the block names what
//! is missing):
//!
//! 1. **The alert** (`rearm_hours_above`, with `ladder_bottom_usd`): active while spot
//!    NOCK/USD is below the bottom. A top event while active; one push per crossing,
//!    decided against the previous stored snapshot (its clocks are carried in the block,
//!    never in memory), re-armed only after spot stayed at or above the bottom for
//!    `rearm_hours_above` hours. It never changes the directive title.
//! 2. **The double** (`lp_multiplier`, `reserve_funds_below_bottom`): while the alert is
//!    active and NOCK LP holds nothing, `lp_rebuild_suggestions` is called with
//!    `lp_multiplier × lp_target_usd`; its own pass 2 keeps it within the funds. NOCK only
//!    from NOCK strictly above `treasury_floor_nock` (no tolerance band); USDC from wallet
//!    USDC above the liquid floor, the standing reserve included only below the bottom and
//!    only when `reserve_funds_below_bottom` is true.
//! 3. **The buy**: the USDC the same deposits (same ranges, same NOCK) would need at the
//!    bottom's price, less what they need at spot, by `mint_math`'s exact amounts; capped by
//!    the USDC left after the deposits. A statement of the rule, never a transaction.
//! 4. **The signals** (`lookback_hours` and five thresholds): falling knife and "a bottom may
//!    be in", on hourly closes of stored snapshots (the last reading of each completed UTC
//!    hour), read at most once an hour. Raw single readings never set a low: single-read
//!    ETH wicks of 6-12% exist. Descriptive only: they never change an amount or the
//!    directive.
//!
//! The block is left out of the state hash; the doubled suggestions themselves are in
//! `lp_rebuild`, which is hashed. Pure except `price_history_for_cycle` (one bounded query an
//! hour, shared with the structural channels, #200).
use crate::mint_math::{exact_mint, Big};
use crate::*;
use std::collections::BTreeMap;

pub(crate) const BB_KEY: &str = "operator_profile.below_bottom";
pub(crate) const BOTTOM_KEY: &str = "operator_profile.ladder_bottom_usd";

pub(crate) const ALERT_NEEDS: [&str; 2] = ["ladder_bottom_usd", "rearm_hours_above"];
pub(crate) const DOUBLE_NEEDS: [&str; 4] = ["ladder_bottom_usd", "rearm_hours_above", "lp_multiplier", "reserve_funds_below_bottom"];
/// The re-anchor (2.16.0): the double's settings and `min_room_below_pct`.
pub(crate) const REANCHOR_NEEDS: [&str; 5] = ["ladder_bottom_usd", "rearm_hours_above", "lp_multiplier", "reserve_funds_below_bottom", "min_room_below_pct"];
pub(crate) const SIGNAL_NEEDS: [&str; 6] = [
    "lookback_hours",
    "knife_new_low_hours",
    "bottom_no_new_low_hours",
    "bottom_market_min_rebound_pct",
    "bottom_market_max_fade_pct",
    "bottom_nock_max_above_low_pct",
];

/// NOCK LP worth less than this holds nothing (an emptied range reads exactly 0).
pub(crate) const LP_EMPTY_USD: f64 = 0.005;

pub(crate) const SIGNALS_NOTE: &str = "Descriptive only, on hourly closes (the last stored reading of each completed UTC hour): these signals never change an amount or the directive, and they are not a forecast.";

pub(crate) const LP_SELLS_USDC_NOTE: &str = "In-range USDC/NOCK LP sells its USDC for NOCK as the price keeps falling: USDC the reserve counts inside a range is spent that way automatically, without a further directive.";

fn full_key(name: &str) -> String {
    if name == "ladder_bottom_usd" {
        BOTTOM_KEY.to_string()
    } else {
        format!("{BB_KEY}.{name}")
    }
}

fn num_state(v: Option<f64>, ok: impl Fn(f64) -> bool) -> (bool, bool) {
    (v.is_some(), v.map_or(false, |x| x.is_finite() && ok(x)))
}

/// (set, valid) of one setting. Pure.
pub(crate) fn setting_state(profile: &OperatorProfile, cfg: &BelowBottomConfig, name: &str) -> (bool, bool) {
    match name {
        "ladder_bottom_usd" => num_state(profile.ladder_bottom_usd, |x| x > 0.0),
        "rearm_hours_above" => num_state(cfg.rearm_hours_above, |x| x >= 0.0),
        "lp_multiplier" => num_state(cfg.lp_multiplier, |x| x >= 1.0),
        "reserve_funds_below_bottom" => (cfg.reserve_funds_below_bottom.is_some(), cfg.reserve_funds_below_bottom.is_some()),
        "lookback_hours" => num_state(cfg.lookback_hours, |x| x >= 1.0),
        "knife_new_low_hours" => num_state(cfg.knife_new_low_hours, |x| x > 0.0),
        "bottom_no_new_low_hours" => num_state(cfg.bottom_no_new_low_hours, |x| x >= 0.0),
        "bottom_market_min_rebound_pct" => num_state(cfg.bottom_market_min_rebound_pct, |x| x >= 0.0),
        "bottom_market_max_fade_pct" => num_state(cfg.bottom_market_max_fade_pct, |x| x >= 0.0),
        "bottom_nock_max_above_low_pct" => num_state(cfg.bottom_nock_max_above_low_pct, |x| x >= 0.0),
        "min_room_below_pct" => num_state(cfg.min_room_below_pct, |x| (0.0..100.0).contains(&x)),
        _ => (false, false),
    }
}

fn what_it_takes(name: &str) -> &'static str {
    match name {
        "ladder_bottom_usd" => "above 0 USD per NOCK",
        "rearm_hours_above" => "0 or more hours",
        "lp_multiplier" => "1 or more",
        "reserve_funds_below_bottom" => "true or false",
        "lookback_hours" => "1 or more hours",
        "knife_new_low_hours" => "above 0 hours",
        "bottom_no_new_low_hours" => "0 or more hours",
        "min_room_below_pct" => "0 or more and under 100 percent",
        _ => "0 or more percent",
    }
}

/// One rule's state from the settings it needs. Pure.
pub(crate) fn below_bottom_rule_state(profile: &OperatorProfile, cfg: &BelowBottomConfig, rule: &str, needs: &[&str]) -> BelowBottomRule {
    let mut missing = Vec::new();
    let mut invalid = Vec::new();
    for n in needs {
        match setting_state(profile, cfg, n) {
            (false, _) => missing.push(full_key(n)),
            (true, false) => invalid.push(full_key(n)),
            _ => {}
        }
    }
    let (status, text) = if !invalid.is_empty() {
        let named: Vec<String> = needs
            .iter()
            .filter(|n| invalid.contains(&full_key(n)))
            .map(|n| format!("{} must be {}", full_key(n), what_it_takes(n)))
            .collect();
        ("invalid", format!("The {rule} rule is off: {}.", named.join("; ")))
    } else if !missing.is_empty() {
        ("off", format!("The {rule} rule is off until set: {}.", missing.join(", ")))
    } else {
        ("on", format!("The {rule} rule is on."))
    };
    BelowBottomRule { rule: rule.to_string(), status: status.to_string(), missing, invalid, text }
}

pub(crate) fn rule_on(bb: &BelowBottom, rule: &str) -> bool {
    bb.rules.iter().any(|r| r.rule == rule && r.status == "on")
}

fn opt_num(v: Option<f64>) -> Option<String> {
    v.map(|x| format!("{x}"))
}

/// "2", "1.4": a multiple in one decimal, a whole one without it. Pure.
pub(crate) fn multiple_text(k: f64) -> String {
    let s = format!("{:.1}", k);
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

/// The block before the rebuild is sized: the settings, every rule, whether spot is below
/// the bottom and whether the reserve is released. Pure.
pub(crate) fn below_bottom_base(profile: &OperatorProfile, cfg: &BelowBottomConfig, spot: f64, reserve_usdc: Option<f64>, usdc_free: f64) -> BelowBottom {
    let mut settings: BTreeMap<String, Option<String>> = BTreeMap::new();
    settings.insert(BOTTOM_KEY.to_string(), opt_num(profile.ladder_bottom_usd));
    settings.insert(full_key("rearm_hours_above"), opt_num(cfg.rearm_hours_above));
    settings.insert(full_key("lp_multiplier"), opt_num(cfg.lp_multiplier));
    settings.insert(full_key("reserve_funds_below_bottom"), cfg.reserve_funds_below_bottom.map(|b| b.to_string()));
    settings.insert(full_key("lookback_hours"), opt_num(cfg.lookback_hours));
    settings.insert(full_key("knife_new_low_hours"), opt_num(cfg.knife_new_low_hours));
    settings.insert(full_key("bottom_no_new_low_hours"), opt_num(cfg.bottom_no_new_low_hours));
    settings.insert(full_key("bottom_market_min_rebound_pct"), opt_num(cfg.bottom_market_min_rebound_pct));
    settings.insert(full_key("bottom_market_max_fade_pct"), opt_num(cfg.bottom_market_max_fade_pct));
    settings.insert(full_key("bottom_nock_max_above_low_pct"), opt_num(cfg.bottom_nock_max_above_low_pct));
    settings.insert(full_key("min_room_below_pct"), opt_num(cfg.min_room_below_pct));
    let rules = vec![
        below_bottom_rule_state(profile, cfg, "alert", &ALERT_NEEDS),
        below_bottom_rule_state(profile, cfg, "double", &DOUBLE_NEEDS),
        below_bottom_rule_state(profile, cfg, "reanchor", &REANCHOR_NEEDS),
        below_bottom_rule_state(profile, cfg, "buy", &DOUBLE_NEEDS),
        below_bottom_rule_state(profile, cfg, "signals", &SIGNAL_NEEDS),
    ];
    let bottom = profile.ladder_bottom_usd.filter(|b| b.is_finite() && *b > 0.0);
    let spot_ok = spot.is_finite() && spot > 0.0;
    let below = matches!(bottom, Some(b) if spot_ok && spot < b);
    let mut bb = BelowBottom {
        settings,
        bottom_usd: bottom.map(|b| format!("{:.6}", b)),
        spot_usd: spot_ok.then(|| format!("{:.6}", spot)),
        below,
        rules,
        statement: "Below the ladder bottom (#198): the alert, the doubled LP tranches and the buy follow your below_bottom settings; the market signals are descriptive only and change no amount.".to_string(),
        ..Default::default()
    };
    bb.reserve_released = below && rule_on(&bb, "double") && cfg.reserve_funds_below_bottom == Some(true) && reserve_usdc.is_some();
    if bb.reserve_released {
        let r = reserve_usdc.unwrap_or(0.0);
        bb.reserve_available_usdc = Some(format!("{:.2}", r.min(usdc_free.max(0.0))));
    }
    bb
}

/// What the double is sized from (#198).
pub(crate) struct DoubleCtx<'a> {
    pub(crate) raw: &'a RawOnChainData,
    pub(crate) lp_target_usd: f64,
    pub(crate) nock_lp_usd: f64,
    pub(crate) wallet_nock: f64,
    pub(crate) floor: f64,
    /// Wallet USDC less the liquid floor (cash target, tax reserve, plan remainder).
    pub(crate) usdc_free: f64,
    /// The NOCK the usual rule tolerates below the floor (named when the usual stands).
    pub(crate) floor_tolerance_nock: f64,
    /// The #162 standing reserve as read this cycle.
    pub(crate) reserve: &'a StandingReserve,
}

/// The sum of one token's legs over a list of suggestions. Pure.
pub(crate) fn leg_sum(sgs: &[LpSuggestion], sym: &str) -> f64 {
    sgs.iter()
        .map(|s| {
            (if s.token0_symbol == sym { s.amount0.parse::<f64>().unwrap_or(0.0) } else { 0.0 })
                + (if s.token1_symbol == sym { s.amount1.parse::<f64>().unwrap_or(0.0) } else { 0.0 })
        })
        .sum()
}

pub(crate) fn add_usd_sum(sgs: &[LpSuggestion]) -> f64 {
    sgs.iter().filter_map(|s| s.add_usd.parse::<f64>().ok()).sum()
}

/// The double's and the buy's words for an invalid standing reserve, as the dry-powder
/// sentence names it. Pure.
pub(crate) fn reserve_invalid_text() -> String {
    format!(
        "The double is not sized: {}. The usual LP tranche suggestion stands as the usual rule sizes it; only the doubled part and the buy with the USDC saved wait until the reserve is valid (an invalid reserve is never read as no reserve).",
        RESERVE_INVALID_NOTE
    )
}

fn double_shell(status: &str, multiplier: f64, text: String) -> BelowBottomDouble {
    BelowBottomDouble { status: status.to_string(), multiplier: multiple_text(multiplier), text, ..Default::default() }
}

/// The doubled rebuild (#198): the suggestions to put in `lp_rebuild` and the double's own
/// statement, recorded on `bb`. Called with the usual suggestions when the rebuild is
/// under target; the usual ones come back unchanged unless the double applies. Pure.
pub(crate) fn double_rebuild(
    bb: &mut BelowBottom,
    cfg: &BelowBottomConfig,
    ctx: &DoubleCtx,
    usual: Vec<LpSuggestion>,
    usual_excluded: Vec<LpExclusion>,
) -> (Vec<LpSuggestion>, Vec<LpExclusion>) {
    if !rule_on(bb, "double") {
        return (usual, usual_excluded);
    }
    let mult = cfg.lp_multiplier.unwrap_or(1.0);
    let bottom = bb.bottom_usd.clone().unwrap_or_default();
    if !bb.below {
        bb.double = Some(double_shell("not_below", mult, format!("NOCK is at or above the ${bottom} ladder bottom: the usual LP tranche suggestion stands.")));
        return (usual, usual_excluded);
    }
    // An invalid reserve is never read as "no reserve": nothing is sized (#162's rule).
    if *ctx.reserve == StandingReserve::Invalid {
        bb.double = Some(double_shell("reserve_invalid", mult, reserve_invalid_text()));
        return (usual, usual_excluded);
    }
    if ctx.nock_lp_usd >= LP_EMPTY_USD {
        bb.double = Some(double_shell(
            "lp_not_empty",
            mult,
            format!("NOCK LP holds ${:.2}: the double applies only while it holds nothing, so the usual suggestion stands.", ctx.nock_lp_usd),
        ));
        return (usual, usual_excluded);
    }
    if usual.is_empty() {
        bb.double = Some(double_shell("nothing_eligible", mult, "No tracked range is eligible for a deposit, so there is nothing to double.".to_string()));
        return (usual, usual_excluded);
    }
    let usual_total = add_usd_sum(&usual);
    let nock_above_floor = (if ctx.floor > 0.0 { ctx.wallet_nock - ctx.floor } else { ctx.wallet_nock }).max(0.0);
    let released = bb.reserve_released;
    // The #162 reserve's own headroom (stable = wallet USDC + NOCK LP USDC + ladder USDC,
    // less the reserve) bounds the USDC unless the reserve is released below the bottom.
    let headroom = if released { None } else { ctx.reserve.headroom().map(|h| h.max(0.0)) };
    let usdc_available = match headroom {
        Some(h) => ctx.usdc_free.min(h),
        None => ctx.usdc_free,
    }
    .max(0.0);
    // The double's own funds: NOCK strictly above the floor (never the tolerance band) and
    // the USDC above. It is never padded up to the usual suggestion's amounts.
    let funds = RebuildFunds { nock: nock_above_floor, floor_tolerance_nock: 0.0, floor_set: ctx.floor > 0.0, usdc: usdc_available };
    let target = mult * ctx.lp_target_usd;
    // Re-anchoring (2.16.0): every concentrated USDC/NOCK range's room below spot. With
    // min_room_below_pct set, a range with less room (none, out of range below its bottom)
    // is sized as a new range at its own ratio to the ladder bottom, moved to spot: the
    // same weights, the same funds and the same pass 2, on a copy of the reads in which
    // that range has the new ticks.
    let ladder_bottom = bb.bottom_usd.as_deref().and_then(|b| b.parse::<f64>().ok()).unwrap_or(0.0);
    let min_room = if rule_on(bb, "reanchor") { cfg.min_room_below_pct } else { None };
    let mut candidates: Vec<BbRoomCandidate> = Vec::new();
    let mut sizing_owned: Option<RawOnChainData> = None;
    for p in &ctx.raw.positions {
        let Some(room) = bb_room_of(ctx.raw, p) else { continue };
        let due = matches!(min_room, Some(m) if room.room_pct < m);
        let plan = due.then(|| {
            ladder_tick_spacing(&ctx.raw.position_facts, p)
                .ok_or_else(|| "the pool's tick spacing was not read this cycle, so the new range cannot be snapped to it".to_string())
                .and_then(|sp| bb_reanchor_ticks(p, ladder_bottom, room.spot, sp))
        });
        if let Some(Ok(plan)) = plan.as_ref() {
            let r = sizing_owned.get_or_insert_with(|| ctx.raw.clone());
            if let Some(q) = r.positions.iter_mut().find(|q| q.position_id == p.position_id) {
                q.tick_lower = plan.tick_lower;
                q.tick_upper = plan.tick_upper;
                q.in_range = true;
            }
        }
        candidates.push(BbRoomCandidate { position_id: p.position_id.clone(), room, plan });
    }
    let sraw: &RawOnChainData = sizing_owned.as_ref().unwrap_or(ctx.raw);
    let (mut dbl, dbl_ex) = lp_rebuild_suggestions(sraw, target, funds);
    // Whether the reserve's headroom, not the liquid floor, sets the USDC: then every reason
    // a deposit gives for being cut on USDC names the headroom.
    let headroom_caps = matches!(headroom, Some(h) if h + 0.005 < ctx.usdc_free);
    if headroom_caps {
        let r = ctx.reserve.amount().unwrap_or(0.0);
        for sg in dbl.iter_mut() {
            if sg.limited_by.as_deref().is_some_and(|w| w.contains("of wallet USDC is free")) {
                sg.limited_by = Some(format!(
                    "only ${:.2} of USDC may go in: the stable balance's headroom above the ${:.2} standing reserve (reserve_funds_below_bottom is false)",
                    usdc_available, r
                ));
            }
        }
    }
    // A re-anchored deposit: exact amounts for the new range, a new-position link.
    let mut reanchors: BTreeMap<String, BelowBottomReanchor> = BTreeMap::new();
    for sg in dbl.iter_mut() {
        let Some(c) = candidates.iter().find(|c| c.position_id == sg.position_id) else { continue };
        let Some(Ok(plan)) = c.plan.as_ref() else { continue };
        let (Some(old), Some(new)) = (ctx.raw.positions.iter().find(|q| q.position_id == sg.position_id), sraw.positions.iter().find(|q| q.position_id == sg.position_id)) else {
            continue;
        };
        reanchors.insert(sg.position_id.clone(), bb_reanchor_deposit(sg, old, new, plan, sraw));
    }
    const UNBOUND: f64 = 1e18;
    let total_with = |f: RebuildFunds| add_usd_sum(&lp_rebuild_suggestions(sraw, target, f).0);
    let full = total_with(RebuildFunds { nock: UNBOUND, usdc: UNBOUND, ..funds });
    let usdc_binds = total_with(RebuildFunds { nock: UNBOUND, ..funds }) < full - 0.01;
    let nock_binds = total_with(RebuildFunds { usdc: UNBOUND, ..funds }) < full - 0.01;
    let dbl_total = add_usd_sum(&dbl);
    let applied = dbl_total > usual_total + 0.005;
    let k = if usual_total > 0.0 && applied { dbl_total / usual_total } else { 1.0 };
    let limited_by = match (usdc_binds, nock_binds) {
        (true, true) => Some("usdc_and_nock"),
        (true, false) => Some("usdc"),
        (false, true) => Some("nock"),
        _ => None,
    };
    let limit_words = |l: &str| match (l, headroom_caps) {
        ("usdc", false) => "USDC",
        ("usdc", true) => "USDC (the standing reserve's headroom)",
        ("nock", _) => "NOCK above the floor",
        (_, false) => "USDC and NOCK above the floor",
        (_, true) => "USDC (the standing reserve's headroom) and NOCK above the floor",
    };
    let label = match limited_by {
        None => format!("×{} of the usual", multiple_text(k)),
        Some(l) => format!("×{}: limited by {}", multiple_text(k), limit_words(l)),
    };
    let (sgs, ex) = if applied { (dbl, dbl_ex) } else { (usual, usual_excluded) };
    let ranges = bb_room_rows(ctx.raw, &candidates, &reanchors, &sgs, applied, ladder_bottom, cfg.min_room_below_pct.filter(|_| min_room.is_some()));
    let in_nock = leg_sum(&sgs, "NOCK");
    let in_usdc = leg_sum(&sgs, "USDC");
    let total = add_usd_sum(&sgs);
    let reserve_amount = ctx.reserve.amount();
    let usdc_words = if released {
        format!("${:.2} of wallet USDC above the liquid floor (the standing reserve may fund it below the bottom, as set)", usdc_available)
    } else if let (Some(h), Some(r)) = (headroom, reserve_amount) {
        let why = if bb.below && cfg.reserve_funds_below_bottom == Some(false) { " (reserve_funds_below_bottom is false)" } else { "" };
        format!(
            "${:.2}: wallet USDC above the liquid floor (${:.2}), at most the ${:.2} the stable balance holds above the ${:.2} reserve{why}",
            usdc_available,
            ctx.usdc_free.max(0.0),
            h,
            r
        )
    } else {
        format!("${:.2} of wallet USDC above the liquid floor", usdc_available)
    };
    let floor_words = if ctx.floor > 0.0 {
        format!("the {:.0} NOCK strictly above the {:.0} floor (no tolerance band)", nock_above_floor, ctx.floor)
    } else {
        format!("the wallet's {:.0} NOCK (no floor is set)", nock_above_floor)
    };
    let text = if applied {
        format!(
            "{label}: ${:.2} of deposits instead of the usual ${:.2}, while NOCK is below the ${bottom} ladder bottom and NOCK LP holds nothing. NOCK comes only from {floor_words}; USDC from {usdc_words}. {LP_SELLS_USDC_NOTE}",
            total, usual_total
        )
    } else {
        // The usual suggestion stands, sized by the usual rule: say where its funds come from.
        let usual_nock_words = if ctx.floor > 0.0 && ctx.floor_tolerance_nock < 0.5 {
            format!("the NOCK above the {:.0} floor (the usual rule; no tolerance band is set)", ctx.floor)
        } else if ctx.floor > 0.0 {
            format!(
                "the NOCK above the {:.0} floor plus the {:.0} NOCK tolerated band (the usual rule)",
                ctx.floor, ctx.floor_tolerance_nock
            )
        } else {
            "the wallet's NOCK (no floor is set)".to_string()
        };
        let why = match limited_by {
            Some(l) => format!(
                " At ×{} from {floor_words} and {usdc_words}, the deposits would come to ${:.2}, no more than the usual: limited by {}.",
                multiple_text(mult),
                dbl_total,
                limit_words(l)
            ),
            None => format!(" At ×{}, the deposits would come to ${:.2}, no more than the usual.", multiple_text(mult), dbl_total),
        };
        format!(
            "{label}: the usual ${:.2} of deposits stands, while NOCK is below the ${bottom} ladder bottom and NOCK LP holds nothing. Its NOCK comes from {usual_nock_words}; its USDC from ${:.2} of wallet USDC above the liquid floor.{why} {LP_SELLS_USDC_NOTE}",
            usual_total,
            ctx.usdc_free.max(0.0)
        )
    };
    bb.double = Some(BelowBottomDouble {
        status: if applied { "applied" } else { "usual_kept" }.to_string(),
        multiplier: multiple_text(mult),
        applied_multiple: Some(format!("{:.2}", k)),
        limited_by: limited_by.map(str::to_string),
        label: Some(label),
        usual_add_usd: Some(format!("{:.2}", usual_total)),
        doubled_add_usd: Some(format!("{:.2}", total)),
        nock_above_floor: Some(format!("{:.0}", nock_above_floor)),
        usdc_available: Some(format!("{:.2}", usdc_available)),
        usdc_in_tranches: Some(format!("{:.2}", in_usdc)),
        nock_in_tranches: Some(format!("{:.0}", in_nock)),
        text,
        min_room_below_pct: min_room.map(|m| multiple_text(m)),
        ranges,
    });
    (sgs, ex)
}

/// One concentrated USDC/NOCK range read for re-anchoring (2.16.0). Pure figures.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BbRoomRead {
    /// The range's edges in USD per NOCK, lower first.
    pub(crate) lower_usd: f64,
    pub(crate) upper_usd: f64,
    /// The pool's own NOCK/USD price.
    pub(crate) spot: f64,
    pub(crate) in_range: bool,
    /// (1 − lower_usd / spot) × 100, never below 0: a range out of range below its bottom
    /// has no room.
    pub(crate) room_pct: f64,
    /// The USDC part of a deposit's value at spot, percent.
    pub(crate) usdc_share_pct: Option<f64>,
}

/// Where a re-anchored range goes (2.16.0).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BbReanchorPlan {
    pub(crate) lower_multiple: f64,
    pub(crate) upper_multiple: f64,
    pub(crate) tick_lower: i32,
    pub(crate) tick_upper: i32,
    pub(crate) tick_spacing: i32,
    pub(crate) lower_usd: f64,
    pub(crate) upper_usd: f64,
}

pub(crate) struct BbRoomCandidate {
    pub(crate) position_id: String,
    pub(crate) room: BbRoomRead,
    /// None: no re-anchor due. Some(Err): due, and why it cannot be placed.
    pub(crate) plan: Option<Result<BbReanchorPlan, String>>,
}

/// USD per NOCK at a (fractional) pool tick of a USDC/NOCK pool. Pure.
pub(crate) fn bb_usd_at_tick(p: &RawPosition, tick: f64) -> f64 {
    let human1_per_0 = 1.0001f64.powf(tick) * 10f64.powi(p.token0.decimals - p.token1.decimals);
    if is_nock_token(&p.token1) {
        1.0 / human1_per_0
    } else {
        human1_per_0
    }
}

/// The fractional pool tick at which NOCK is `usd` USD (USDC/NOCK pools). Pure.
pub(crate) fn bb_tick_at_usd(p: &RawPosition, usd: f64) -> f64 {
    let (d0, d1) = (p.token0.decimals, p.token1.decimals);
    let raw = if is_nock_token(&p.token1) { (1.0 / usd) * 10f64.powi(d1 - d0) } else { usd * 10f64.powi(d1 - d0) };
    raw.ln() / 1.0001f64.ln()
}

fn bb_usdc_nock_pair(p: &RawPosition) -> bool {
    (is_usdc_token(&p.token0) && is_nock_token(&p.token1)) || (is_nock_token(&p.token0) && is_usdc_token(&p.token1))
}

/// A concentrated USDC/NOCK NOCK-LP range's room below spot and USDC share at spot, at its
/// pool's own price. None for a full-range pool, another pair or an unpriced pool. Pure.
pub(crate) fn bb_room_of(raw: &RawOnChainData, p: &RawPosition) -> Option<BbRoomRead> {
    if !is_nock_lp(raw, p) || !bb_usdc_nock_pair(p) || is_full_range(p.tick_lower, p.tick_upper) {
        return None;
    }
    let spot = pool_usd_per_nock(p)?;
    let (a, b) = (bb_usd_at_tick(p, p.tick_lower as f64), bb_usd_at_tick(p, p.tick_upper as f64));
    let (lower_usd, upper_usd) = (a.min(b), a.max(b));
    let in_range = p.tick >= p.tick_lower && p.tick < p.tick_upper;
    let room_pct = ((1.0 - lower_usd / spot) * 100.0).max(0.0);
    let usdc_share_pct = amounts_per_usd(p, spot, raw.live_eth_price_usd).map(|(per0, per1)| {
        let usdc_per_usd = if is_usdc_token(&p.token0) { per0 } else { per1 };
        usdc_per_usd * 100.0
    });
    Some(BbRoomRead { lower_usd, upper_usd, spot, in_range, room_pct, usdc_share_pct })
}

/// The re-anchored range (2.16.0): the tracked range's edges over the ladder bottom, times
/// spot, as pool ticks snapped to the spacing outward (the bottom rounded down and the top
/// up in USD, so the range is never narrower). Pure.
pub(crate) fn bb_reanchor_ticks(p: &RawPosition, ladder_bottom: f64, spot: f64, spacing: i32) -> Result<BbReanchorPlan, String> {
    if !(ladder_bottom.is_finite() && ladder_bottom > 0.0 && spot.is_finite() && spot > 0.0) {
        return Err("the ladder bottom or the pool price is not a price".to_string());
    }
    if spacing <= 0 {
        return Err("the pool's tick spacing is not positive".to_string());
    }
    let (a, b) = (bb_usd_at_tick(p, p.tick_lower as f64), bb_usd_at_tick(p, p.tick_upper as f64));
    let (lower_multiple, upper_multiple) = (a.min(b) / ladder_bottom, a.max(b) / ladder_bottom);
    let (ta, tb) = (bb_tick_at_usd(p, spot * lower_multiple), bb_tick_at_usd(p, spot * upper_multiple));
    let sp = spacing as f64;
    // A tick a float rounding away from a multiple of the spacing is that multiple.
    let lo = ((ta.min(tb) + 1e-6) / sp).floor() as i64 * spacing as i64;
    let hi = ((ta.max(tb) - 1e-6) / sp).ceil() as i64 * spacing as i64;
    let max = (887272 / spacing as i64) * spacing as i64;
    if lo < -max || hi > max || lo >= hi {
        return Err("the re-anchored range falls outside the pool's ticks".to_string());
    }
    let (tick_lower, tick_upper) = (lo as i32, hi as i32);
    let (ua, ub) = (bb_usd_at_tick(p, tick_lower as f64), bb_usd_at_tick(p, tick_upper as f64));
    Ok(BbReanchorPlan { lower_multiple, upper_multiple, tick_lower, tick_upper, tick_spacing: spacing, lower_usd: ua.min(ub), upper_usd: ua.max(ub) })
}

fn bb_floor_to(v: f64, places: i32) -> f64 {
    let m = 10f64.powi(places);
    (v * m + 1e-9).floor() / m
}

/// A re-anchored deposit (2.16.0): the suggestion `sg`, sized by pass 2 on the new range,
/// takes mint_math's exact amounts at the pool's tick and sqrt price (at most the sized
/// amounts, so never more than the funds), is labelled a new position and links to the
/// app's new-position page. Pure.
fn bb_reanchor_deposit(sg: &mut LpSuggestion, old: &RawPosition, new: &RawPosition, plan: &BbReanchorPlan, raw: &RawOnChainData) -> BelowBottomReanchor {
    let nock_usd = raw.spot_price_nock_usd;
    let eth_usd = raw.live_eth_price_usd;
    let add = sg.add_usd.parse::<f64>().unwrap_or(0.0);
    let usdc0 = is_usdc_token(&new.token0);
    let (usdc_dec, nock_dec) = if usdc0 { (new.token0.decimals, new.token1.decimals) } else { (new.token1.decimals, new.token0.decimals) };
    let mut out = BelowBottomReanchor {
        lower_multiple: format!("{:.6}", plan.lower_multiple),
        upper_multiple: format!("{:.6}", plan.upper_multiple),
        tick_lower: plan.tick_lower,
        tick_upper: plan.tick_upper,
        tick_spacing: plan.tick_spacing,
        lower_usd: format!("{:.8}", plan.lower_usd),
        upper_usd: format!("{:.8}", plan.upper_usd),
        room_below_pct: format!("{:.1}", pool_usd_per_nock(new).map(|s| ((1.0 - plan.lower_usd / s) * 100.0).max(0.0)).unwrap_or(0.0)),
        ..Default::default()
    };
    let exact = amounts_per_usd(new, nock_usd, eth_usd).and_then(|(per0, per1)| {
        let max0 = big_from_f64((per0 * add * 10f64.powi(new.token0.decimals)).floor())?;
        let max1 = big_from_f64((per1 * add * 10f64.powi(new.token1.decimals)).floor())?;
        exact_mint(new.tick, &big_from_u256(new.sqrt_price_x96), new.tick_lower, new.tick_upper, &max0, &max1)
    });
    if let Some((l, a0, a1)) = exact {
        let (usdc_raw, nock_raw) = if usdc0 { (a0, a1) } else { (a1, a0) };
        let usdc = bb_floor_to(big_to_f64(&usdc_raw) / 10f64.powi(usdc_dec), 2);
        let nock = bb_floor_to(big_to_f64(&nock_raw) / 10f64.powi(nock_dec), 0);
        let value = usdc + nock * nock_usd;
        let (amt_usdc, amt_nock) = (format!("{:.2}", usdc), format!("{:.0}", nock));
        if usdc0 {
            sg.amount0 = amt_usdc.clone();
            sg.amount1 = amt_nock.clone();
        } else {
            sg.amount0 = amt_nock.clone();
            sg.amount1 = amt_usdc.clone();
        }
        sg.add_usd = format!("{:.2}", value);
        out.usdc = amt_usdc;
        out.nock = amt_nock;
        out.usdc_raw = usdc_raw.to_dec();
        out.nock_raw = nock_raw.to_dec();
        out.liquidity_raw = l.to_dec();
        out.usdc_share_pct = (value > 0.0).then(|| format!("{:.1}", usdc / value * 100.0));
    } else {
        // No exact mint at these amounts: the sized amounts stand, and the block says so.
        out.usdc = if usdc0 { sg.amount0.clone() } else { sg.amount1.clone() };
        out.nock = if usdc0 { sg.amount1.clone() } else { sg.amount0.clone() };
        out.url_note = Some("mint_math found no liquidity at the sized amounts; the amounts are the float sizing".to_string());
    }
    out.add_usd = sg.add_usd.clone();
    out.limited_by = sg.limited_by.clone();
    let base = position_label(old);
    let base = base.strip_suffix(&format!(" #{}", old.nft_id)).unwrap_or(&base).to_string();
    sg.label = format!("new {base} position, ticks {} to {} (re-anchored from #{})", plan.tick_lower, plan.tick_upper, old.nft_id);
    sg.nft_id = 0;
    sg.new_position = true;
    let mut snap = build_position_snapshots(std::slice::from_ref(new), nock_usd, eth_usd);
    apply_position_facts(&mut snap, &raw.position_facts);
    match snap.first().map(|pos| new_position_url(pos, plan.tick_lower, plan.tick_upper, None)) {
        Some(Ok((url, _))) => {
            sg.url = url.clone();
            out.url = Some(url);
        }
        Some(Err(e)) => {
            sg.url = String::new();
            out.url_note = Some(format!("no new-position link: {e}"));
        }
        None => sg.url = String::new(),
    }
    out
}

fn bb_pct(v: f64) -> String {
    format!("{:.1}%", v)
}

/// The double's per-range rows (2.16.0). Pure.
fn bb_room_rows(
    raw: &RawOnChainData,
    candidates: &[BbRoomCandidate],
    reanchors: &BTreeMap<String, BelowBottomReanchor>,
    sgs: &[LpSuggestion],
    applied: bool,
    ladder_bottom: f64,
    min_room: Option<f64>,
) -> Vec<BelowBottomRoom> {
    let mut out = Vec::new();
    for c in candidates {
        let Some(p) = raw.positions.iter().find(|q| q.position_id == c.position_id) else { continue };
        let r = &c.room;
        let label = position_label(p);
        let share = r.usdc_share_pct.map(|v| format!("{:.1}", v));
        let mut row = BelowBottomRoom {
            position_id: p.position_id.clone(),
            nft_id: p.nft_id,
            label: label.clone(),
            range_lower_usd: format!("{:.8}", r.lower_usd),
            range_upper_usd: format!("{:.8}", r.upper_usd),
            spot_usd: format!("{:.6}", r.spot),
            in_range: r.in_range,
            room_below_pct: format!("{:.1}", r.room_pct),
            usdc_share_pct: share.clone(),
            ..Default::default()
        };
        let head = if r.in_range {
            format!(
                "{label}: range ${:.8} to ${:.8}; at ${:.6} it has {} room below spot (1 − bottom/spot) and a deposit at spot is {} USDC.",
                r.lower_usd,
                r.upper_usd,
                r.spot,
                bb_pct(r.room_pct),
                share.as_deref().map(|v| format!("{v}%")).unwrap_or_else(|| "an unpriced share of".to_string())
            )
        } else if r.spot < r.lower_usd {
            format!(
                "{label}: range ${:.8} to ${:.8}; ${:.6} is below its bottom, so it is out of range, holds only NOCK and has no room below spot (0.0%).",
                r.lower_usd, r.upper_usd, r.spot
            )
        } else {
            format!("{label}: range ${:.8} to ${:.8}; ${:.6} is above its top, so it is out of range and holds only USDC.", r.lower_usd, r.upper_usd, r.spot)
        };
        let in_sgs = sgs.iter().find(|s| s.position_id == p.position_id);
        let setting = full_key("min_room_below_pct");
        let (status, tail) = match (&c.plan, min_room) {
            (None, None) => (
                if in_sgs.is_some() { "kept" } else { "out_of_range" },
                format!(
                    " {setting} is not set, so no range is re-anchored{}.",
                    if in_sgs.is_some() { "; the deposit goes into this position" } else { " and this one takes no deposit" }
                ),
            ),
            (None, Some(m)) => (
                if in_sgs.is_some() { "kept" } else { "out_of_range" },
                format!(" That is at least the {}% {setting}: the deposit goes into this position.", multiple_text(m)),
            ),
            (Some(Err(e)), _) => (
                "reanchor_unavailable",
                format!(
                    " It has less room than {setting}, and it cannot be re-anchored: {e}. {}",
                    if in_sgs.is_some() { "The deposit goes into this position." } else { "It takes no deposit." }
                ),
            ),
            (Some(Ok(_)), m) => {
                let why = if r.in_range {
                    format!("{} room below spot is less than the {}% {setting}", bb_pct(r.room_pct), multiple_text(m.unwrap_or(0.0)))
                } else {
                    format!("Out of range counts as no room, less than the {}% {setting}", multiple_text(m.unwrap_or(0.0)))
                };
                match (applied, reanchors.get(&p.position_id), in_sgs.filter(|s| s.new_position)) {
                    (true, Some(ra), Some(sg)) => {
                        row.reanchor = Some(ra.clone());
                        let legs = format!("{} USDC + {} NOCK (${})", ra.usdc, ra.nock, ra.add_usd);
                        (
                            "reanchored",
                            format!(
                                " {why}, so the doubled deposit for it opens a new position instead: ticks {} to {} (tick spacing {}), ${} to ${}, which is {}× to {}× spot, the range's own edges over the ${:.6} ladder bottom, rounded outward to the tick spacing; {}% room below spot, {} USDC at spot. Deposit {legs}{}. It opens a new position (a new NFT); NockNock signs nothing and picks the new position up from the chain afterwards.{}",
                                ra.tick_lower,
                                ra.tick_upper,
                                ra.tick_spacing,
                                ra.lower_usd,
                                ra.upper_usd,
                                ra.lower_multiple,
                                ra.upper_multiple,
                                ladder_bottom,
                                ra.room_below_pct,
                                ra.usdc_share_pct.as_deref().map(|v| format!("{v}%")).unwrap_or_else(|| "an unpriced share".to_string()),
                                sg.limited_by.as_deref().map(|l| format!(", limited: {l}")).unwrap_or_default(),
                                ra.url_note.as_deref().map(|n| format!(" ({n}.)")).unwrap_or_default()
                            ),
                        )
                    }
                    (true, _, _) => ("reanchor_unavailable", format!(" {why}, and the re-anchored range takes no deposit from the funds this cycle.")),
                    (false, _, _) => (
                        "usual_kept",
                        format!(
                            " {why}; the re-anchor applies to the doubled deposits, and the usual suggestion stands{}.",
                            if in_sgs.is_some() { ", into this position" } else { ", without this range" }
                        ),
                    ),
                }
            }
        };
        row.status = status.to_string();
        row.text = format!("{head}{tail}");
        out.push(row);
    }
    out
}

/// The double's statement when the rebuild was not sized this cycle (#198). Pure.
pub(crate) fn double_not_sized(bb: &mut BelowBottom, cfg: &BelowBottomConfig, lp_status: &str) {
    if bb.double.is_some() || !rule_on(bb, "double") {
        return;
    }
    let mult = cfg.lp_multiplier.unwrap_or(1.0);
    bb.double = Some(if !bb.below {
        double_shell("not_below", mult, format!("NOCK is at or above the ${} ladder bottom: no double.", bb.bottom_usd.clone().unwrap_or_default()))
    } else if lp_status == "no_positions" {
        // Matches the rebuild: without an eligible tracked range it says nothing.
        double_shell("no_positions", mult, String::new())
    } else {
        double_shell("not_under_target", mult, format!("NOCK LP is not under its target ({lp_status}): there is no tranche to double."))
    });
}

/// A non-negative f64 as a big integer (raw token units, Q96 prices). Pure.
pub(crate) fn big_from_f64(v: f64) -> Option<Big> {
    if !(v.is_finite() && v >= 0.0) {
        return None;
    }
    if v < 1.0 {
        return Some(Big::zero());
    }
    let bits = v.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1075;
    let mant = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    Some(if exp >= 0 { Big::from_u128(mant as u128).shl(exp as usize) } else { Big::from_u128(mant as u128).shr((-exp) as usize) })
}

fn big_from_u256(v: U256) -> Big {
    Big::from_u128(v.0).shl(128).add(&Big::from_u128(v.1))
}

fn big_to_f64(b: &Big) -> f64 {
    b.to_dec().parse::<f64>().unwrap_or(f64::NAN)
}

/// USDC (human units) a deposit of `nock` NOCK into the range needs at a pool tick and
/// sqrt price (Q96), by `mint_math::exact_mint`. Err when the range holds no NOCK there.
/// Pure.
fn usdc_for_nock_at(p: &RawPosition, tick: i32, sqrt_q96: &Big, nock: f64) -> Result<f64, String> {
    let nock1 = is_nock_token(&p.token1);
    let (nock_dec, usdc_dec) = if nock1 { (p.token1.decimals, p.token0.decimals) } else { (p.token0.decimals, p.token1.decimals) };
    // The side the pool takes at this tick: a range that holds only USDC there takes no NOCK.
    let usdc_only = if nock1 { tick < p.tick_lower } else { tick >= p.tick_upper };
    if usdc_only {
        return Err("the range holds only USDC at that price, so the same NOCK cannot go in".to_string());
    }
    let n = big_from_f64((nock * 10f64.powi(nock_dec)).floor()).ok_or("the NOCK amount is not a number")?;
    let huge = Big::from_u128(u128::MAX);
    let (max0, max1) = if nock1 { (huge, n) } else { (n, huge) };
    let (_l, a0, a1) = exact_mint(tick, sqrt_q96, p.tick_lower, p.tick_upper, &max0, &max1).ok_or("no liquidity at those amounts")?;
    let usdc_raw = if nock1 { a0 } else { a1 };
    Ok(big_to_f64(&usdc_raw) / 10f64.powi(usdc_dec))
}

/// The pool tick and Q96 sqrt price at which NOCK is `usd` USD (USDC/NOCK pools). Pure.
pub(crate) fn pool_point_at_usd(p: &RawPosition, usd: f64) -> Option<(i32, Big)> {
    if !(usd.is_finite() && usd > 0.0) {
        return None;
    }
    let (d0, d1) = (p.token0.decimals, p.token1.decimals);
    // raw price = token1 raw per token0 raw.
    let raw = if is_nock_token(&p.token1) { (1.0 / usd) * 10f64.powi(d1 - d0) } else { usd * 10f64.powi(d1 - d0) };
    let tick = (raw.ln() / 1.0001f64.ln()).floor() as i32;
    let sqrt = big_from_f64(raw.sqrt() * 79228162514264337593543950336.0)?;
    Some((tick, sqrt))
}

/// USD per NOCK at a pool's own price. Pure.
fn pool_usd_per_nock(p: &RawPosition) -> Option<f64> {
    let raw = sqrt_price_x96_to_raw(p.sqrt_price_x96);
    let human1_per_0 = raw * 10f64.powi(p.token0.decimals - p.token1.decimals);
    let v = if is_nock_token(&p.token1) { 1.0 / human1_per_0 } else { human1_per_0 };
    (v.is_finite() && v > 0.0).then_some(v)
}

/// Per suggestion: the USDC it needs at the bottom and at spot, same range, same NOCK. A
/// re-anchored deposit (2.16.0, `reanchored`: position_id -> the new ticks) is measured on
/// the range it suggests, never on the tracked one. Pure.
pub(crate) fn saved_usdc_ranges(raw: &RawOnChainData, suggestions: &[LpSuggestion], bottom: f64, reanchored: &BTreeMap<String, (i32, i32)>) -> Vec<BelowBottomSaved> {
    let mut out = Vec::new();
    for sg in suggestions {
        let nock = if sg.token1_symbol == "NOCK" { sg.amount1.parse::<f64>().unwrap_or(0.0) } else if sg.token0_symbol == "NOCK" { sg.amount0.parse::<f64>().unwrap_or(0.0) } else { 0.0 };
        let mut row = BelowBottomSaved { position_id: sg.position_id.clone(), label: sg.label.clone(), nock: format!("{:.0}", nock), ..Default::default() };
        let Some(p) = raw.positions.iter().find(|p| p.position_id == sg.position_id) else {
            row.method = "none".to_string();
            row.note = Some("the position is not in this cycle's reads".to_string());
            out.push(row);
            continue;
        };
        let usdc_pair = (is_usdc_token(&p.token0) && is_nock_token(&p.token1)) || (is_nock_token(&p.token0) && is_usdc_token(&p.token1));
        if !usdc_pair || nock <= 0.0 {
            row.method = "none".to_string();
            row.note = Some("not a USDC/NOCK deposit with NOCK in it".to_string());
            out.push(row);
            continue;
        }
        if is_full_range(p.tick_lower, p.tick_upper) {
            // An x*y=k pool takes both tokens at its own price: USDC = NOCK × price.
            row.method = "full_range_ratio".to_string();
            match pool_usd_per_nock(p) {
                Some(px) => {
                    let (at_b, at_s) = (nock * bottom, nock * px);
                    row.usdc_at_bottom = Some(format!("{:.2}", at_b));
                    row.usdc_at_spot = Some(format!("{:.2}", at_s));
                    row.saved_usdc = Some(format!("{:.2}", at_b - at_s));
                }
                None => row.note = Some("the pool's price could not be read".to_string()),
            }
            out.push(row);
            continue;
        }
        row.method = "mint_math".to_string();
        let moved;
        let p = match reanchored.get(&sg.position_id) {
            Some(&(lo, hi)) => {
                row.method = "mint_math_reanchored".to_string();
                moved = RawPosition { tick_lower: lo, tick_upper: hi, ..p.clone() };
                &moved
            }
            None => p,
        };
        let spot_sqrt = big_from_u256(p.sqrt_price_x96);
        let at_spot = usdc_for_nock_at(p, p.tick, &spot_sqrt, nock);
        let at_bottom = pool_point_at_usd(p, bottom).ok_or_else(|| "the bottom is not a price".to_string()).and_then(|(t, s)| {
            usdc_for_nock_at(p, t, &s, nock).map_err(|e| {
                let top = bb_usd_at_tick(p, p.tick_lower as f64).max(bb_usd_at_tick(p, p.tick_upper as f64));
                if row.method == "mint_math_reanchored" && bottom > top {
                    format!(
                        "the re-anchored range tops out at ${:.8}, below the ${:.6} bottom: at the bottom's price it would hold only USDC and take no NOCK, so the same deposit has no USDC figure there and nothing saved is counted for it ({e})",
                        top, bottom
                    )
                } else {
                    e
                }
            })
        });
        match (at_bottom, at_spot) {
            (Ok(b), Ok(s)) => {
                row.usdc_at_bottom = Some(format!("{:.2}", b));
                row.usdc_at_spot = Some(format!("{:.2}", s));
                row.saved_usdc = Some(format!("{:.2}", b - s));
            }
            (Err(e), _) | (_, Err(e)) => row.note = Some(e),
        }
        out.push(row);
    }
    out
}

/// The buy with the USDC saved by waiting (#198): only below the bottom, only with the
/// double sized (applied, or the usual kept). Pure.
pub(crate) fn buy_from_double(bb: &mut BelowBottom, raw: &RawOnChainData, suggestions: &[LpSuggestion], spot: f64, usdc_free: f64, reserve: &StandingReserve) {
    if !rule_on(bb, "buy") || !bb.below {
        return;
    }
    let Some(d) = bb.double.as_ref().filter(|d| d.status == "applied" || d.status == "usual_kept") else { return };
    let Some(bottom) = bb.bottom_usd.as_deref().and_then(|b| b.parse::<f64>().ok()) else { return };
    // The ranges the card suggests: a re-anchored deposit is measured on its new range.
    let moved: BTreeMap<String, (i32, i32)> = d
        .ranges
        .iter()
        .filter(|r| r.status == "reanchored")
        .filter_map(|r| r.reanchor.as_ref().map(|a| (r.position_id.clone(), (a.tick_lower, a.tick_upper))))
        .collect();
    let ranges = saved_usdc_ranges(raw, suggestions, bottom, &moved);
    let saved: f64 = ranges.iter().filter_map(|r| r.saved_usdc.as_deref()).filter_map(|v| v.parse::<f64>().ok()).sum::<f64>().max(0.0);
    let at_b: f64 = ranges.iter().filter_map(|r| r.usdc_at_bottom.as_deref()).filter_map(|v| v.parse::<f64>().ok()).sum();
    let at_s: f64 = ranges.iter().filter_map(|r| r.usdc_at_spot.as_deref()).filter_map(|v| v.parse::<f64>().ok()).sum();
    let in_usdc = d.usdc_in_tranches.as_deref().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    // Wallet USDC above the liquid floor that the deposits leave, and, unless the reserve is
    // released below the bottom, no more than the #162 reserve's headroom (depositing into
    // NOCK LP leaves the stable balance, and so the headroom, unchanged).
    let after_deposits = (usdc_free - in_usdc).max(0.0);
    let left = if bb.reserve_released {
        after_deposits
    } else {
        match reserve.headroom() {
            Some(h) => after_deposits.min(h.max(0.0)),
            None => after_deposits,
        }
    };
    let buy = saved.min(left);
    let nock = if spot > 0.0 { buy / spot } else { 0.0 };
    let status = if saved < 0.005 { "nothing_saved" } else if left < 0.005 { "no_usdc_left" } else { "stated" };
    let limited_by = (buy + 0.005 < saved).then(|| "usdc_left".to_string());
    let unmeasured = ranges.iter().filter(|r| r.saved_usdc.is_none()).count();
    let unmeasured_note = if unmeasured > 0 { format!(" {unmeasured} deposit(s) could not be measured; their notes say why.") } else { String::new() };
    let reserve_words = if bb.reserve_released {
        "the USDC left after the deposits, the standing reserve included below the bottom, as set"
    } else if reserve.headroom().is_some() {
        "the USDC left after the deposits, at most the stable balance's headroom above the standing reserve"
    } else {
        "the USDC left after the deposits"
    };
    let text = match status {
        "stated" => format!(
            "Waiting for this price saved ${:.2}: the same deposits (same ranges, same NOCK) would need ${:.2} of USDC at the ${:.6} bottom and need ${:.2} at ${:.6}. The rule: buy NOCK with the USDC saved, ${:.2}{}, about {:.0} NOCK at spot. A statement of the rule; NockNock signs nothing.{}",
            saved,
            at_b,
            bottom,
            at_s,
            spot,
            buy,
            if limited_by.is_some() { format!(" (capped by the ${:.2} of {reserve_words})", left) } else { String::new() },
            nock,
            unmeasured_note
        ),
        "no_usdc_left" => format!(
            "Waiting for this price saved ${:.2}, but the deposits leave no USDC to buy with ({reserve_words}: $0.00).{unmeasured_note}",
            saved
        ),
        _ => format!("The deposits need no less USDC at spot than at the bottom: nothing is saved to buy with.{unmeasured_note}"),
    };
    bb.buy = Some(BelowBottomBuy {
        status: status.to_string(),
        saved_usdc: format!("{:.2}", saved),
        usdc_left_after_tranches: format!("{:.2}", left),
        buy_usdc: format!("{:.2}", if status == "stated" { buy } else { 0.0 }),
        nock_at_spot: format!("{:.0}", if status == "stated" { nock } else { 0.0 }),
        spot_usd: format!("{:.6}", spot),
        bottom_usd: format!("{:.6}", bottom),
        limited_by,
        ranges,
        venue: None,
        venue_note: "No venue was quoted for this buy: NockNock quotes venues only for a due plan tranche.".to_string(),
        text,
    });
}

/// The buy's venue from the plan's route quotes of this cycle, when there are any (#198).
pub(crate) fn attach_buy_venue(data: &mut SnapshotData) {
    let rq = data.derived_metrics.accumulation_plan.as_ref().and_then(|p| p.route_quotes.as_ref()).cloned();
    let Some(buy) = data.derived_metrics.below_bottom.as_mut().and_then(|b| b.buy.as_mut()) else { return };
    if let Some(rq) = rq {
        if let Some(v) = rq.more_nock_venue.clone() {
            buy.venue_note = format!(
                "The plan's route quotes this cycle (for its ${} tranche) found more NOCK on {v}{}.",
                rq.amount_usdc,
                rq.more_nock_by_pct.as_ref().map(|p| format!(", by {p}%")).unwrap_or_default()
            );
            buy.venue = Some(v);
        }
    }
}

// ============================================================
// The alert and its push
// ============================================================

fn parse_t(s: Option<&str>) -> Option<DateTime<Utc>> {
    s.and_then(|v| DateTime::parse_from_rfc3339(v).ok()).map(|t| t.with_timezone(&Utc))
}

fn utc(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M UTC").to_string()
}

/// The alert of this cycle from the previous snapshot's (#198). `continuous` is false after
/// a gap the worker cannot vouch for: a stretch at or above the bottom then restarts, so a
/// gap never re-arms the alert early. Pure.
#[allow(clippy::too_many_arguments)]
pub(crate) fn alert_next(
    prev: Option<&BelowBottomAlert>,
    continuous: bool,
    below: bool,
    spot: f64,
    bottom: f64,
    rearm_hours: f64,
    now: DateTime<Utc>,
) -> BelowBottomAlert {
    let now_s = now.to_rfc3339();
    let prev_episode = prev.and_then(|a| a.episode_started_at.clone());
    let mut a = BelowBottomAlert {
        active: below,
        bottom_usd: format!("{:.6}", bottom),
        spot_usd: format!("{:.6}", spot),
        rearm_hours_above: multiple_text_hours(rearm_hours),
        ..Default::default()
    };
    if below {
        match (prev, prev_episode) {
            (Some(p), Some(ep)) => {
                // The same episode: never pushed again, gap or not.
                a.episode_started_at = Some(ep.clone());
                if continuous {
                    a.below_since = if p.active { p.below_since.clone().or_else(|| Some(now_s.clone())) } else { Some(now_s.clone()) };
                    a.observed_since = p.observed_since.clone().or_else(|| Some(ep.clone()));
                    let prev_low = p.low_usd.as_deref().and_then(|v| v.parse::<f64>().ok());
                    match prev_low {
                        Some(l) if l <= spot => {
                            a.low_usd = p.low_usd.clone();
                            a.low_at = p.low_at.clone();
                        }
                        _ => {
                            a.low_usd = Some(format!("{:.6}", spot));
                            a.low_at = Some(now_s.clone());
                        }
                    }
                } else {
                    // A gap the worker cannot vouch for: the stretch and the low are counted
                    // again from now, never stated across reads it did not make.
                    a.below_since = Some(now_s.clone());
                    a.observed_since = Some(now_s.clone());
                    a.low_usd = Some(format!("{:.6}", spot));
                    a.low_at = Some(now_s.clone());
                }
            }
            _ => {
                a.episode_started_at = Some(now_s.clone());
                a.observed_since = Some(now_s.clone());
                a.below_since = Some(now_s.clone());
                a.low_usd = Some(format!("{:.6}", spot));
                a.low_at = Some(now_s.clone());
            }
        }
        a.armed = false;
        let since = parse_t(a.below_since.as_deref()).unwrap_or(now);
        let h = (now - since).num_seconds().max(0) as f64 / 3600.0;
        a.hours_below = Some(format!("{:.1}", h));
        let low_words = low_words(&a);
        a.text = format!(
            "NOCK ${:.6} is below your ${:.6} ladder bottom, for {:.1} h (since {}). {low_words}: ${} ({}).",
            spot,
            bottom,
            h,
            utc(since),
            a.low_usd.clone().unwrap_or_default(),
            parse_t(a.low_at.as_deref()).map(utc).unwrap_or_default()
        );
        return a;
    }
    match (prev, prev_episode) {
        (Some(p), Some(ep)) => {
            let above_since = match (continuous, p.active, parse_t(p.above_since.as_deref())) {
                (true, false, Some(t)) if t <= now => t,
                _ => now,
            };
            let rearm_at = above_since + chrono::Duration::seconds((rearm_hours * 3600.0).round() as i64);
            if now >= rearm_at {
                a.armed = true;
                a.text = format!(
                    "NOCK ${:.6} is at or above your ${:.6} ladder bottom and has stayed there {} h: the alert is armed again; the next crossing below it is pushed.",
                    spot,
                    bottom,
                    multiple_text_hours(rearm_hours)
                );
            } else {
                // After a gap the reads are unbroken only from now: the low before it is marked as
                // spanning a gap, never "since crossing".
                a.observed_since = if continuous { p.observed_since.clone().or_else(|| Some(ep.clone())) } else { Some(now_s.clone()) };
                a.episode_started_at = Some(ep);
                a.low_usd = p.low_usd.clone();
                a.low_at = p.low_at.clone();
                a.above_since = Some(above_since.to_rfc3339());
                a.rearms_at = Some(rearm_at.to_rfc3339());
                a.armed = false;
                a.text = format!(
                    "NOCK ${:.6} is back at or above your ${:.6} ladder bottom since {}. {}: ${}. The alert re-arms at {} if it stays there ({} h).",
                    spot,
                    bottom,
                    utc(above_since),
                    low_words(&a),
                    a.low_usd.clone().unwrap_or_default(),
                    utc(rearm_at),
                    multiple_text_hours(rearm_hours)
                );
            }
        }
        _ => {
            a.armed = true;
            a.text = format!("NOCK ${:.6} is at or above your ${:.6} ladder bottom; the next crossing below it is pushed.", spot, bottom);
        }
    }
    a
}

/// "Lowest since crossing", or, after a gap in the worker's reads, the time the low is
/// counted from. Pure.
fn low_words(a: &BelowBottomAlert) -> String {
    match (&a.observed_since, &a.episode_started_at) {
        (Some(o), Some(ep)) if o != ep => {
            let (obs, low_at) = (parse_t(Some(o)), parse_t(a.low_at.as_deref()));
            match (obs, low_at) {
                (Some(ob), Some(l)) if l < ob => format!(
                    "Lowest read since crossing, across a gap in the worker's reads before {} (a lower price may have gone unread)",
                    utc(ob)
                ),
                _ => format!("Lowest read since {} (the worker's reads had a gap before it)", obs.map(utc).unwrap_or_default()),
            }
        }
        _ => "Lowest since crossing".to_string(),
    }
}

fn multiple_text_hours(h: f64) -> String {
    multiple_text(h)
}

/// Fill the alert on an assembled snapshot from the previous snapshot's block (#198). Pure.
pub(crate) fn attach_below_bottom_alert(data: &mut SnapshotData, prev: Option<&SnapshotEnvelope>, continuous: bool, profile: &OperatorProfile, now: DateTime<Utc>) {
    let Some(cfg) = profile.below_bottom.as_ref() else { return };
    let Some(bb) = data.derived_metrics.below_bottom.as_mut() else { return };
    if !rule_on(bb, "alert") {
        return;
    }
    let prev_alert = prev.and_then(|p| p.data.derived_metrics.below_bottom.as_ref()).and_then(|b| b.alert.as_ref());
    let (Some(bottom), Some(spot)) = (
        bb.bottom_usd.as_deref().and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0),
        bb.spot_usd.as_deref().and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0),
    ) else {
        // No usable spot this cycle: the previous alert state is carried forward unchanged,
        // so the next cycle neither opens a new episode nor pushes again.
        bb.alert = prev_alert.cloned();
        return;
    };
    let mut a = alert_next(prev_alert, continuous, bb.below, spot, bottom, cfg.rearm_hours_above.unwrap_or(0.0), now);
    if a.active {
        let reserve = match (&bb.reserve_available_usdc, data.derived_metrics.global_status.cash_reserve_usdc.as_deref()) {
            (Some(avail), Some(r)) => format!(" Standing reserve ${r}: ${avail} of it is available, released below the bottom, as set."),
            (None, Some(r)) => format!(
                " Standing reserve ${r}: not released{}.",
                if cfg.reserve_funds_below_bottom == Some(false) { " (reserve_funds_below_bottom is false)" } else { "" }
            ),
            _ => match data.derived_metrics.global_status.reserve_note.as_deref() {
                // An invalid reserve is named, never read as "no reserve" (#162).
                Some(note) => format!(" Standing reserve: invalid ({note}): the doubled tranches and the buy are not sized."),
                None => " No standing reserve is set.".to_string(),
            },
        };
        a.text.push_str(&reserve);
    }
    bb.alert = Some(a);
}

/// The push of a crossing below the bottom (#198): once per episode, decided against the
/// previous stored snapshot's block, so a restart neither swallows nor repeats it. Never a
/// directive change. Pure.
pub(crate) fn below_bottom_push(prev: Option<&BelowBottom>, next: Option<&BelowBottom>) -> Option<String> {
    let bb = next?;
    let a = bb.alert.as_ref().filter(|a| a.active)?;
    let ep = a.episode_started_at.as_ref()?;
    let prev_ep = prev.and_then(|b| b.alert.as_ref()).and_then(|a| a.episode_started_at.as_ref());
    if prev_ep == Some(ep) {
        return None;
    }
    let reserve = match &bb.reserve_available_usdc {
        Some(v) => format!(" The standing reserve is for this zone: ${v} of it may fund the doubled LP tranches and the buy below the bottom, as set."),
        None => " The standing reserve is for this zone.".to_string(),
    };
    Some(format!(
        "Below the ladder bottom: NOCK ${} is under your ${} ladder bottom.{} Pushed once per crossing; it re-arms after NOCK holds at or above the bottom for {} h.",
        a.spot_usd, a.bottom_usd, reserve, a.rearm_hours_above
    ))
}

/// Whether the snapshot's alert is active: the quiet scheduler then reads the chain on every
/// tick (#198). Pure.
pub(crate) fn below_bottom_active(data: &SnapshotData) -> bool {
    data.derived_metrics.below_bottom.as_ref().and_then(|b| b.alert.as_ref()).map_or(false, |a| a.active)
}

// ============================================================
// The signals
// ============================================================

/// One stored reading.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PriceRow {
    pub(crate) at: DateTime<Utc>,
    pub(crate) nock: Option<f64>,
    pub(crate) eth: Option<f64>,
}

/// The last reading of one UTC hour, per series.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HourClose {
    pub(crate) hour: DateTime<Utc>,
    pub(crate) nock: Option<f64>,
    pub(crate) eth: Option<f64>,
}

/// The settings the signals read, all valid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SignalSettings {
    pub(crate) lookback_hours: f64,
    pub(crate) knife_new_low_hours: f64,
    pub(crate) bottom_no_new_low_hours: f64,
    pub(crate) min_rebound_pct: f64,
    pub(crate) max_fade_pct: f64,
    pub(crate) nock_max_above_low_pct: f64,
}

impl SignalSettings {
    pub(crate) fn from_config(cfg: &BelowBottomConfig) -> Option<SignalSettings> {
        Some(SignalSettings {
            lookback_hours: cfg.lookback_hours?,
            knife_new_low_hours: cfg.knife_new_low_hours?,
            bottom_no_new_low_hours: cfg.bottom_no_new_low_hours?,
            min_rebound_pct: cfg.bottom_market_min_rebound_pct?,
            max_fade_pct: cfg.bottom_market_max_fade_pct?,
            nock_max_above_low_pct: cfg.bottom_nock_max_above_low_pct?,
        })
    }
}

pub(crate) fn hour_start(t: DateTime<Utc>) -> DateTime<Utc> {
    let ts = t.timestamp();
    Utc.timestamp_opt(ts - ts.rem_euclid(3600), 0).single().unwrap_or(t)
}

/// Hourly closes of completed hours (every reading before `before`, the start of the
/// current hour): per series, the last positive reading of each UTC hour. Rows in any
/// order. Pure.
pub(crate) fn hourly_closes(rows: &[PriceRow], before: DateTime<Utc>) -> Vec<HourClose> {
    let mut sorted: Vec<&PriceRow> = rows.iter().filter(|r| r.at < before).collect();
    sorted.sort_by_key(|r| r.at);
    let mut by_hour: BTreeMap<DateTime<Utc>, HourClose> = BTreeMap::new();
    let ok = |v: Option<f64>| v.filter(|x| x.is_finite() && *x > 0.0);
    for r in sorted {
        let h = hour_start(r.at);
        let c = by_hour.entry(h).or_insert(HourClose { hour: h, nock: None, eth: None });
        if let Some(n) = ok(r.nock) {
            c.nock = Some(n);
        }
        if let Some(e) = ok(r.eth) {
            c.eth = Some(e);
        }
    }
    by_hour.into_values().collect()
}

fn hhmm(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:00 UTC").to_string()
}

/// The signals from hourly closes, over the `lookback_hours` closes ending at the latest
/// one. Pure.
pub(crate) fn signals_from_closes(closes: &[HourClose], s: &SignalSettings) -> BelowBottomSignals {
    let lb = multiple_text(s.lookback_hours);
    let mut out = BelowBottomSignals { lookback_hours: lb.clone(), note: SIGNALS_NOTE.to_string(), ..Default::default() };
    let Some(last) = closes.iter().map(|c| c.hour).max() else {
        out.status = "insufficient".to_string();
        out.reason = Some("no stored readings in the window".to_string());
        out.line = "Signals: not measured (no stored readings in the window).".to_string();
        return out;
    };
    let from = last - chrono::Duration::seconds(((s.lookback_hours - 1.0).max(0.0) * 3600.0).round() as i64);
    let w: Vec<&HourClose> = closes.iter().filter(|c| c.hour >= from && c.hour <= last).collect();
    let nk: Vec<(DateTime<Utc>, f64)> = w.iter().filter_map(|c| c.nock.map(|v| (c.hour, v))).collect();
    let et: Vec<(DateTime<Utc>, f64)> = w.iter().filter_map(|c| c.eth.map(|v| (c.hour, v))).collect();
    out.nock_closes = nk.len();
    out.eth_closes = et.len();
    out.through_hour = Some(last.to_rfc3339());
    if nk.len() < 2 || et.len() < 2 {
        out.status = "insufficient".to_string();
        out.reason = Some(format!("{} NOCK and {} ETH hourly closes in the {lb} h window; two of each are needed", nk.len(), et.len()));
        out.line = format!("Signals: not measured ({}).", out.reason.clone().unwrap_or_default());
        return out;
    }
    // Lows: dated to the EARLIEST hour at the lowest close. A price that sits at its low for
    // hours made no new low after the first of them.
    let low_of = |v: &[(DateTime<Utc>, f64)]| {
        let m = v.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
        let h = v.iter().filter(|x| x.1 == m).map(|x| x.0).min().unwrap_or(last);
        (h, m)
    };
    let (n_low_h, n_low) = low_of(&nk);
    let (n_last_h, n_close) = *nk.last().unwrap();
    // One definition of a new low for every statement (the knife, the hours since, the "new
    // low this hour" wording): a close strictly below every close of the lookback_hours
    // before it. None: no close read was a new low.
    let latest_new_low = latest_new_low_hour(closes, last, s.lookback_hours);
    let since_low: Option<i64> = latest_new_low.map(|h| (last - h).num_hours());
    let first_hour = closes.iter().filter(|c| c.nock.is_some()).map(|c| c.hour).min().unwrap_or(last);
    let span_hours = (last - first_hour).num_hours();
    let above_pct = (n_close / n_low - 1.0) * 100.0;
    let (e_low_h, e_low) = low_of(&et);
    let (_, e_close) = *et.last().unwrap();
    let e_high = et.iter().filter(|x| x.0 >= e_low_h).map(|x| x.1).fold(f64::NEG_INFINITY, f64::max);
    let rebound = (e_close / e_low - 1.0) * 100.0;
    let fade = (e_high - e_close) / e_high * 100.0;
    out.status = "measured".to_string();
    out.nock_close_usd = Some(format!("{:.6}", n_close));
    out.nock_low_usd = Some(format!("{:.6}", n_low));
    out.nock_low_hour = Some(n_low_h.to_rfc3339());
    out.nock_hours_since_low = since_low;
    out.nock_pct_above_low = Some(format!("{:.1}", above_pct));
    out.eth_close_usd = Some(format!("{:.2}", e_close));
    out.eth_low_usd = Some(format!("{:.2}", e_low));
    out.eth_low_hour = Some(e_low_h.to_rfc3339());
    out.eth_high_since_low_usd = Some(format!("{:.2}", e_high));
    out.eth_rebound_pct = Some(format!("{:.1}", rebound));
    out.eth_fade_pct = Some(format!("{:.1}", fade));
    // Falling knife: the most recent NOCK close that was a new low (strictly below every
    // close in the lookback_hours before it) is under knife_new_low_hours old.
    let knife = matches!(since_low, Some(a) if (a as f64) < s.knife_new_low_hours);
    let new_low_age = since_low.filter(|_| knife);
    out.nock_last_new_low_hour = latest_new_low.filter(|_| knife).map(|h| h.to_rfc3339());
    // With no new low among the closes read, the hours without one are at least their span.
    let no_new_low = since_low.unwrap_or(span_hours) as f64 >= s.bottom_no_new_low_hours;
    let rebounded = rebound >= s.min_rebound_pct;
    let near_high = fade <= s.max_fade_pct;
    let near_low = above_pct <= s.nock_max_above_low_pct;
    out.falling_knife = knife;
    out.bottom_may_be_in = no_new_low && rebounded && near_high && near_low;
    let knife_text = match new_low_age {
        Some(a) => format!(
            "falling knife (NOCK's last new {lb} h low close was {a} h ago; within {} h counts)",
            multiple_text(s.knife_new_low_hours)
        ),
        None => format!(
            "falling knife (no NOCK close in the last {} h was below every close of the {lb} h before it)",
            multiple_text(s.knife_new_low_hours)
        ),
    };
    let bottom_text = format!(
        "a bottom may be in (NOCK no new low for {} h or more, ETH {}% or more off its low and within {}% of its high since, NOCK at most {}% above its low)",
        multiple_text(s.bottom_no_new_low_hours),
        multiple_text(s.min_rebound_pct),
        multiple_text(s.max_fade_pct),
        multiple_text(s.nock_max_above_low_pct)
    );
    for (seen, text) in [(knife, knife_text), (out.bottom_may_be_in, bottom_text)] {
        if seen { out.observed.push(text) } else { out.not_observed.push(text) }
    }
    let nock_part = match since_low {
        Some(0) => format!("NOCK ${:.6}: a new {lb} h low this hour", n_close),
        Some(h) => format!("NOCK ${:.6}: no new {lb} h low for {h} h, {:.1}% above its {lb} h low", n_close, above_pct),
        None => format!("NOCK ${:.6}: no new {lb} h low in the {span_hours} h of closes read, {:.1}% above its {lb} h low", n_close, above_pct),
    };
    let titles = |v: &[String]| v.iter().map(|t| t.split(" (").next().unwrap_or("").to_string()).collect::<Vec<_>>().join("; ");
    out.line = format!(
        "{nock_part}; ETH {:+.1}% off its {lb} h low and within {:.1}% of its high since (hourly closes through {}). Observed: {}. Not observed: {}.",
        rebound,
        fade,
        hhmm(n_last_h.max(et.last().unwrap().0)),
        if out.observed.is_empty() { "none".to_string() } else { titles(&out.observed) },
        if out.not_observed.is_empty() { "none".to_string() } else { titles(&out.not_observed) },
    );
    out
}

/// The hour of the most recent NOCK close, within `knife_new_low_hours` of `last`, that is
/// strictly below every NOCK close in the `lookback_hours` before it (at least one such
/// close is needed to call it new). Pure.
pub(crate) fn last_new_low_hour(closes: &[HourClose], last: DateTime<Utc>, s: &SignalSettings) -> Option<DateTime<Utc>> {
    let knife_from = last - chrono::Duration::seconds((s.knife_new_low_hours * 3600.0).round() as i64);
    latest_new_low_hour(closes, last, s.lookback_hours).filter(|h| *h > knife_from)
}

/// The hour of the most recent NOCK close at or before `last` that is strictly below every
/// NOCK close in the `lookback_hours` before it (at least one is needed). Pure.
pub(crate) fn latest_new_low_hour(closes: &[HourClose], last: DateTime<Utc>, lookback_hours: f64) -> Option<DateTime<Utc>> {
    let lookback = chrono::Duration::seconds((lookback_hours * 3600.0).round() as i64);
    let nk: Vec<(DateTime<Utc>, f64)> = closes.iter().filter(|c| c.hour <= last).filter_map(|c| c.nock.map(|v| (c.hour, v))).collect();
    nk.iter()
        .rev()
        .find(|(h, v)| {
            let before: Vec<f64> = nk.iter().filter(|(b, _)| *b < *h && *b >= *h - lookback).map(|x| x.1).collect();
            !before.is_empty() && before.iter().all(|b| v < b)
        })
        .map(|(h, _)| *h)
}

/// USD per NOCK from a stored price-source pool (`sqrt_price_x96` hex, decimals and the
/// token0 symbol), for rows without `floor_breach.spot_price_usd`. Pure.
pub(crate) fn usd_per_nock_from_pool(sqrt_hex: &str, token0_symbol: &str, d0: i32, d1: i32) -> Option<f64> {
    let u = U256::from_hex_be(sqrt_hex.trim()).ok()?;
    let raw = sqrt_price_x96_to_raw(u);
    let human1_per_0 = raw * 10f64.powi(d0 - d1);
    let v = if token0_symbol == "USDC" { 1.0 / human1_per_0 } else if token0_symbol == "NOCK" { human1_per_0 } else { return None };
    (v.is_finite() && v > 0.0).then_some(v)
}

/// The window's stored readings, and whether any row was stored before the window: one
/// bounded query, only the fields used. The second answer is one index probe on
/// `generated_at`, made once per statement; the LEFT JOIN carries it when the window holds
/// no row (that one row has no `generated_at` and is no reading). `None` only if the
/// answer could not be read.
pub(crate) async fn fetch_price_rows(db: &PgPool, since: DateTime<Utc>, until: DateTime<Utc>) -> Result<(Vec<PriceRow>, Option<bool>)> {
    let rows = sqlx::query(
        r#"
        SELECT s.generated_at,
               s.data->'derived_metrics'->'floor_breach'->>'spot_price_usd' AS nock,
               s.data->'derived_metrics'->'global_status'->>'eth_price_usd' AS eth,
               (SELECT m->>'sqrt_price_x96'
                  FROM jsonb_array_elements(s.data->'positions') p
                  JOIN jsonb_array_elements(s.data->'pool_mechanics') m ON m->>'pool_id' = p->>'pool_id'
                 WHERE (p->>'is_price_source')::boolean LIMIT 1) AS src_sqrt,
               (SELECT p->'token0'->>'symbol' FROM jsonb_array_elements(s.data->'positions') p
                 WHERE (p->>'is_price_source')::boolean LIMIT 1) AS src_t0,
               (SELECT (p->'token0'->>'decimals')::int FROM jsonb_array_elements(s.data->'positions') p
                 WHERE (p->>'is_price_source')::boolean LIMIT 1) AS src_d0,
               (SELECT (p->'token1'->>'decimals')::int FROM jsonb_array_elements(s.data->'positions') p
                 WHERE (p->>'is_price_source')::boolean LIMIT 1) AS src_d1,
               f.stored_before
        FROM (SELECT EXISTS (SELECT 1 FROM snapshots o WHERE o.generated_at < $1) AS stored_before) f
        LEFT JOIN snapshots s ON s.generated_at >= $1 AND s.generated_at < $2
        ORDER BY s.generated_at ASC
        "#,
    )
    .bind(since)
    .bind(until)
    .fetch_all(db)
    .await?;
    let stored_before = rows.first().and_then(|r| r.try_get::<Option<bool>, _>("stored_before").ok().flatten());
    let prices = rows
        .iter()
        .filter_map(|r| {
            let at: DateTime<Utc> = r.try_get("generated_at").ok()?;
            let txt = |k: &str| r.try_get::<Option<String>, _>(k).ok().flatten();
            let num = |k: &str| txt(k).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0);
            let from_pool = || {
                let (sq, t0) = (txt("src_sqrt")?, txt("src_t0")?);
                let d0 = r.try_get::<Option<i32>, _>("src_d0").ok().flatten()?;
                let d1 = r.try_get::<Option<i32>, _>("src_d1").ok().flatten()?;
                usd_per_nock_from_pool(&sq, &t0, d0, d1)
            };
            Some(PriceRow { at, nock: num("nock").or_else(from_pool), eth: num("eth") })
        })
        .collect();
    Ok((prices, stored_before))
}

/// One hourly read of the stored price history, shared by the below-bottom signals and the
/// structural channels (#200): every stored reading of the `window_hours` before `hour`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PriceHistory {
    /// The start of the UTC hour the rows were read in: every row is before it.
    pub(crate) hour: DateTime<Utc>,
    pub(crate) window_hours: f64,
    pub(crate) computed_at: DateTime<Utc>,
    pub(crate) rows: Vec<PriceRow>,
    /// This cycle's read failed and these are the rows of the last read that worked.
    pub(crate) carried: bool,
    /// Whether any row was stored before the window read; `None` when that is not known.
    /// The structural channels need it to tell a young history from an hour with no
    /// reading at the window's edge.
    pub(crate) stored_before: Option<bool>,
}

static PRICE_HISTORY_CACHE: std::sync::Mutex<Option<PriceHistory>> = std::sync::Mutex::new(None);

/// Whether cached rows still serve: same UTC hour, same window. Pure.
pub(crate) fn signals_cache_fresh(cached_hour: DateTime<Utc>, cached_lookback: f64, now: DateTime<Utc>, lookback: f64) -> bool {
    cached_hour == hour_start(now) && cached_lookback == lookback
}

/// The hours of history the signals read, when every signal setting is set and valid:
/// the knife looks back `lookback_hours` from each of the last `knife_new_low_hours`
/// closes, so the window is both. Pure.
pub(crate) fn signals_window_hours(profile: &OperatorProfile) -> Option<f64> {
    let cfg = profile.below_bottom.as_ref()?;
    let ok = SIGNAL_NEEDS.iter().all(|n| setting_state(profile, cfg, n) == (true, true));
    let s = SignalSettings::from_config(cfg).filter(|_| ok)?;
    Some(s.lookback_hours + s.knife_new_low_hours)
}

/// The hours one cycle reads: the structural channels' loaded window, or the signals'
/// window when that is longer. One read serves both. Pure.
pub(crate) fn price_history_hours(profile: &OperatorProfile) -> f64 {
    (crate::structural_channels::CHANNEL_LOADED_HOURS as f64).max(signals_window_hours(profile).unwrap_or(0.0))
}

/// This cycle's stored price history: the cached rows while the UTC hour is the same,
/// otherwise one bounded query over the window. A failed query carries the last rows read
/// forward (`carried`; `computed_at` says how old); with none, `None`, and each reader says
/// that the history could not be read. Never fails the cycle.
pub(crate) async fn price_history_for_cycle(db: &PgPool, now: DateTime<Utc>, window_hours: f64) -> Option<PriceHistory> {
    price_history_with(&PRICE_HISTORY_CACHE, db, now, window_hours).await
}

/// `price_history_for_cycle` on a given cache slot.
pub(crate) async fn price_history_with(
    slot: &std::sync::Mutex<Option<PriceHistory>>,
    db: &PgPool,
    now: DateTime<Utc>,
    window_hours: f64,
) -> Option<PriceHistory> {
    let this_hour = hour_start(now);
    let cached = slot.lock().unwrap_or_else(|p| p.into_inner()).clone();
    match cached {
        Some(c) if signals_cache_fresh(c.hour, c.window_hours, now, window_hours) => Some(PriceHistory { carried: false, ..c }),
        stale => {
            let since = this_hour - chrono::Duration::seconds((window_hours * 3600.0).round() as i64);
            match fetch_price_rows(db, since, this_hour).await {
                Ok((rows, stored_before)) => {
                    let fresh = PriceHistory { hour: this_hour, window_hours, computed_at: now, rows, carried: false, stored_before };
                    *slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(fresh.clone());
                    Some(fresh)
                }
                Err(e) => {
                    tracing::warn!("stored price history query failed (non-fatal): {e}");
                    stale.filter(|c| c.window_hours == window_hours).map(|c| PriceHistory { carried: true, ..c })
                }
            }
        }
    }
}

/// This cycle's signals from the shared hourly read: the readings of their own window
/// (`lookback_hours` plus `knife_new_low_hours` before the hour the history was read for).
/// A carried history says so (`computed_at` says how old); with none, the block says why.
/// `None` while a signal setting is unset or invalid. Pure.
pub(crate) fn signals_from_history(profile: &OperatorProfile, history: Option<&PriceHistory>) -> Option<BelowBottomSignals> {
    let cfg = profile.below_bottom.as_ref()?;
    let window = signals_window_hours(profile)?;
    let s = SignalSettings::from_config(cfg)?;
    let Some(h) = history else {
        return Some(BelowBottomSignals {
            status: "unavailable".to_string(),
            reason: Some("the stored history could not be read this cycle".to_string()),
            lookback_hours: multiple_text(s.lookback_hours),
            line: "Signals: not measured (the stored history could not be read this cycle).".to_string(),
            note: SIGNALS_NOTE.to_string(),
            ..Default::default()
        });
    };
    // The same rows the signals' own query returned: from their window's start on.
    let since = h.hour - chrono::Duration::seconds((window * 3600.0).round() as i64);
    let rows: Vec<PriceRow> = h.rows.iter().filter(|r| r.at >= since).cloned().collect();
    let closes = hourly_closes(&rows, h.hour);
    let mut sig = signals_from_closes(&closes, &s);
    sig.computed_at = Some(h.computed_at.to_rfc3339());
    if h.carried {
        sig.reason = Some("the stored history could not be read this cycle; the last hourly closes read are used".to_string());
    }
    Some(sig)
}

// ============================================================
// Events
// ============================================================

/// The below-bottom events (#198): a top event while the alert is active, with the
/// double, the buy and the signals line; a quiet line while the episode waits to re-arm;
/// a quiet line naming the settings a rule still needs. Pure.
pub(crate) fn below_bottom_events(data: &SnapshotData) -> Vec<serde_json::Value> {
    let Some(bb) = data.derived_metrics.below_bottom.as_ref() else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(a) = bb.alert.as_ref() {
        if a.active {
            let mut text = a.text.clone();
            if let Some(d) = bb.double.as_ref().filter(|d| d.status == "applied" || d.status == "usual_kept") {
                text.push_str(&format!(" LP tranches: {}", d.text));
                for r in &d.ranges {
                    text.push_str(&format!(" {}", r.text));
                }
            } else if let Some(d) = bb.double.as_ref().filter(|d| !d.text.is_empty()) {
                text.push_str(&format!(" LP tranches: {}", d.text));
            }
            if let Some(b) = bb.buy.as_ref() {
                text.push_str(&format!(" Buy: {}", b.text));
            }
            if let Some(s) = bb.signals.as_ref() {
                text.push_str(&format!(" Signals: {}", s.line));
            }
            let mut numbers = serde_json::Map::new();
            numbers.insert("bottom_usd".into(), json!(a.bottom_usd));
            numbers.insert("spot_usd".into(), json!(a.spot_usd));
            numbers.insert("hours_below".into(), json!(a.hours_below));
            numbers.insert("low_usd".into(), json!(a.low_usd));
            numbers.insert("reserve_available_usdc".into(), json!(bb.reserve_available_usdc));
            if let Some(d) = bb.double.as_ref() {
                numbers.insert("lp_multiple".into(), json!(d.applied_multiple));
            }
            if let Some(b) = bb.buy.as_ref() {
                numbers.insert("saved_usdc".into(), json!(b.saved_usdc));
                numbers.insert("buy_usdc".into(), json!(b.buy_usdc));
            }
            out.push(json!({
                "id": "below_bottom",
                "kind": "below_bottom",
                "tier": "top",
                "title": "NOCK BELOW THE LADDER BOTTOM",
                "what_changed": format!("NOCK is below your ${} ladder bottom.", a.bottom_usd),
                "text": text,
                "numbers": serde_json::Value::Object(numbers),
                "since": a.below_since,
                "links": [],
                "would_sign": serde_json::Value::Null,
                "card": "accumulation_plan",
                "source": "derived_metrics.below_bottom",
            }));
        } else if a.episode_started_at.is_some() {
            out.push(json!({
                "id": "below_bottom_rearm",
                "kind": "below_bottom",
                "tier": "quiet",
                "title": "NOCK BACK AT OR ABOVE THE LADDER BOTTOM",
                "what_changed": "The below-bottom alert waits to re-arm.",
                "text": a.text,
                "numbers": { "bottom_usd": a.bottom_usd, "spot_usd": a.spot_usd, "rearms_at": a.rearms_at },
                "since": a.above_since,
                "links": [],
                "would_sign": serde_json::Value::Null,
                "card": "accumulation_plan",
                "source": "derived_metrics.below_bottom.alert",
            }));
        }
    }
    let unset: Vec<&BelowBottomRule> = bb.rules.iter().filter(|r| r.status != "on").collect();
    if !unset.is_empty() {
        let text = unset.iter().map(|r| r.text.clone()).collect::<Vec<_>>().join(" ");
        out.push(json!({
            "id": "below_bottom_setting",
            "kind": "below_bottom_setting",
            "tier": "quiet",
            "title": "BELOW-BOTTOM RULES NOT ALL ON",
            "what_changed": "A below-bottom rule is off until its settings are set.",
            "text": text,
            "numbers": {},
            "links": [],
            "would_sign": serde_json::Value::Null,
            "card": "accumulation_plan",
            "source": "derived_metrics.below_bottom.rules",
        }));
    }
    out
}
