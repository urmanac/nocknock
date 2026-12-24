//! The accumulation plan's two optional settings (issue #228): `target_nock`, the NOCK the
//! plan is to acquire, and `dip_rule`, larger buys at prices under the operator's own
//! reference. Pure: settings, ledger totals and a price in, decisions out.
//!
//! There is no default for any number here. A setting that is present but empty, half
//! filled or impossible makes the plan `invalid` with every problem named.

use crate::*;

/// What is left of the NOCK target counts as reached when it is worth less than this at
/// the plan's own average cost. A swap pays a fee and moves the price, so a last buy sized
/// at spot lands slightly short; without this the plan would stay open for cents. It is
/// the plan's own dust (the budget uses the same), and it reads the ledger only: the price
/// moving can neither end a plan nor reopen one.
pub(crate) const PLAN_TARGET_DUST_USDC: f64 = PLAN_DUST_USDC;

/// Relative width of "at" a step's price. The step price and spot are floats made from
/// decimals, so 0.01004 less 5% can come out a hair off 0.009538. One part in a billion is
/// far above that rounding and far below any price shown.
const STEP_PRICE_TOLERANCE: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DipStep {
    pub(crate) below_pct: f64,
    pub(crate) multiple: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DipRule {
    pub(crate) reference_price_usd: f64,
    /// Shallowest first.
    pub(crate) steps: Vec<DipStep>,
}

impl DipRule {
    /// The price a step starts at.
    pub(crate) fn step_price(&self, step: &DipStep) -> f64 {
        self.reference_price_usd * (100.0 - step.below_pct) / 100.0
    }

    fn at_step(&self, step: &DipStep, spot: f64) -> bool {
        spot <= self.step_price(step) * (1.0 + STEP_PRICE_TOLERANCE)
    }

    /// The deepest step reached at `spot`. None above every step, and None for a price that
    /// is not a positive number: an unreadable price never enlarges a buy.
    pub(crate) fn reached(&self, spot: f64) -> Option<&DipStep> {
        if !readable_price(spot) {
            return None;
        }
        self.steps.iter().rev().find(|s| self.at_step(s, spot))
    }
}

/// `target_nock` and `dip_rule` as checked. Both None without the settings.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PlanRules {
    pub(crate) target_nock: Option<f64>,
    pub(crate) dip: Option<DipRule>,
}

impl PlanRules {
    pub(crate) fn any(&self) -> bool {
        self.target_nock.is_some() || self.dip.is_some()
    }

    /// What times the nominal tranche the dip rule asks for at `spot`: 1 without a rule or
    /// a reached step.
    pub(crate) fn multiple(&self, spot: f64) -> f64 {
        self.dip.as_ref().and_then(|d| d.reached(spot)).map_or(1.0, |s| s.multiple)
    }
}

pub(crate) fn readable_price(p: f64) -> bool {
    p.is_finite() && p > 0.0
}

/// Check both settings. Every problem is listed, none is completed with a default.
pub(crate) fn resolve_plan_rules(cfg: &AccumulationPlanConfig) -> std::result::Result<PlanRules, String> {
    let mut problems: Vec<String> = Vec::new();
    unknown_keys(cfg.unknown_settings.keys(), &[], "accumulation_plan", &mut problems);
    let target_nock = cfg
        .target_nock
        .as_ref()
        .and_then(|v| positive(v, "accumulation_plan.target_nock", "the NOCK to acquire", &mut problems));
    let nominal = cfg.budget_usdc / cfg.tranches as f64;
    let dip = cfg.dip_rule.as_ref().and_then(|v| resolve_dip_rule(v, nominal, &mut problems));
    if problems.is_empty() {
        Ok(PlanRules { target_nock, dip })
    } else {
        Err(problems.join("; "))
    }
}

fn positive(v: &serde_json::Value, key: &str, what: &str, problems: &mut Vec<String>) -> Option<f64> {
    let said = match (v, config_number(v)) {
        (serde_json::Value::Null, _) => format!("{key} is empty ({what}, a number greater than zero)"),
        (_, Some(x)) if x > 0.0 => return Some(x),
        (_, Some(x)) => format!("{key} must be greater than zero (it is {x})"),
        _ => format!("{key} must be a number greater than zero (it is {v})"),
    };
    problems.push(said);
    None
}

/// Settings in a mapping that NockNock does not read: a misspelt one must not be dropped.
fn unknown_keys<'a>(keys: impl Iterator<Item = &'a String>, known: &[&str], at: &str, problems: &mut Vec<String>) {
    for k in keys.filter(|k| !known.contains(&k.as_str())) {
        problems.push(format!("{at} has a setting NockNock does not know: {k}"));
    }
}

fn resolve_dip_rule(v: &serde_json::Value, nominal: f64, problems: &mut Vec<String>) -> Option<DipRule> {
    const AT: &str = "accumulation_plan.dip_rule";
    let empty = serde_json::Value::Null;
    let Some(map) = v.as_object() else {
        problems.push(format!("{AT} needs reference_price_usd and steps, each with below_pct and multiple"));
        return None;
    };
    unknown_keys(map.keys(), &["reference_price_usd", "steps"], AT, problems);
    let reference = positive(
        map.get("reference_price_usd").unwrap_or(&empty),
        &format!("{AT}.reference_price_usd"),
        "the USD price the steps are measured from",
        problems,
    );
    let mut steps: Vec<DipStep> = Vec::new();
    let list = map.get("steps").and_then(|s| s.as_array()).filter(|s| !s.is_empty());
    if list.is_none() {
        problems.push(format!("{AT}.steps must list at least one step with below_pct and multiple"));
    }
    for (i, raw) in list.into_iter().flatten().enumerate() {
        let at = format!("{AT}.steps[{}]", i + 1);
        let Some(step) = raw.as_object() else {
            problems.push(format!("{at} needs below_pct and multiple"));
            continue;
        };
        unknown_keys(step.keys(), &["below_pct", "multiple"], &at, problems);
        let below = step.get("below_pct").and_then(config_number).filter(|x| *x > 0.0 && *x < 100.0);
        if below.is_none() {
            problems.push(format!("{at}.below_pct must be a number between 0 and 100, neither included"));
        }
        // The amount it asks for must be a number too: 1e308 times $50 is not one.
        let multiple = step.get("multiple").and_then(config_number).filter(|x| *x >= 1.0 && (x * nominal).is_finite());
        if multiple.is_none() {
            problems.push(format!("{at}.multiple must be a number of 1 or more (a dip never makes a buy smaller)"));
        }
        if let (Some(below_pct), Some(multiple)) = (below, multiple) {
            steps.push(DipStep { below_pct, multiple });
        }
    }
    steps.sort_by(|a, b| a.below_pct.total_cmp(&b.below_pct));
    for w in steps.windows(2) {
        if w[0].below_pct == w[1].below_pct {
            problems.push(format!("{AT}.steps has two steps at below_pct {}", w[0].below_pct));
        } else if w[1].multiple < w[0].multiple {
            problems.push(format!(
                "{AT}.steps: the deeper step at below_pct {} has a smaller multiple ({}) than the one at {} ({})",
                w[1].below_pct, w[1].multiple, w[0].below_pct, w[0].multiple
            ));
        }
    }
    reference.map(|reference_price_usd| DipRule { reference_price_usd, steps })
}

/// What ended a plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PlanEnd {
    Target,
    Budget,
}

/// NOCK still to acquire; never below zero.
pub(crate) fn target_shortfall(target: f64, fills: &PlanFills) -> f64 {
    (target - fills.acquired_nock).max(0.0)
}

/// Whether the plan is over, and by what. From the ledger's totals alone, so a price can
/// neither end a plan nor reopen it. A last buy that does both reached the target.
pub(crate) fn plan_end(cfg: &AccumulationPlanConfig, rules: &PlanRules, fills: &PlanFills) -> Option<PlanEnd> {
    if let Some(target) = rules.target_nock {
        let short = target_shortfall(target, fills);
        let avg = fills.spent_usdc / fills.acquired_nock;
        if short <= 0.0 || (readable_price(avg) && short * avg < PLAN_TARGET_DUST_USDC) {
            return Some(PlanEnd::Target);
        }
    }
    (cfg.budget_usdc - fills.spent_usdc < PLAN_DUST_USDC).then_some(PlanEnd::Budget)
}

/// USDC that buys what is left of the target at `spot`, in whole cents. Rounded down,
/// except that it is never under the smallest buy NockNock advises ($1): what is left can
/// be worth $1 at the plan's average cost and less at a lower price, and a plan must not
/// wait there for ever. Spot undershoots what a swap pays, so the buy lands slightly
/// short; it is not padded for that, and `PLAN_TARGET_DUST_USDC` closes the plan.
pub(crate) fn target_cost_usdc(target: f64, fills: &PlanFills, spot: f64) -> f64 {
    floor_cents(target_shortfall(target, fills) * spot).max(PLAN_DUST_USDC)
}

/// Whole cents, rounded down; a float a hair under a cent is that cent.
pub(crate) fn floor_cents(usdc: f64) -> f64 {
    (usdc * 100.0 + 1e-6).floor() / 100.0
}

/// A number as the operator would write it: at most `dp` decimals, no trailing zeros.
pub(crate) fn plain_number(v: f64, dp: usize) -> String {
    let s = format!("{v:.dp$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// The dip rule as the snapshot states it, at this cycle's price. None without a valid one.
pub(crate) fn dip_rule_status(cfg: &AccumulationPlanConfig, spot: f64) -> Option<DipRuleStatus> {
    let rules = resolve_plan_rules(cfg).ok()?;
    let dip = rules.dip.as_ref()?;
    let nominal = cfg.budget_usdc / cfg.tranches as f64;
    let asks = |m: f64| format!("{:.2}", nominal * m);
    let multiple = rules.multiple(spot);
    // Spot and the step prices are printed with the same decimals: 8, or as many more as it
    // takes for the printed pair to agree with the step that applies. Only the printing
    // follows the comparison, never the other way: rounding must not enlarge a buy.
    let printed = |v: f64, dp: usize| plain_number(v, dp).parse::<f64>().unwrap_or(v);
    let agrees = |dp: &usize| {
        dip.steps.iter().all(|s| (printed(spot, *dp) <= printed(dip.step_price(s), *dp)) == dip.at_step(s, spot))
    };
    let dp = if readable_price(spot) { (8..=20).find(agrees).unwrap_or(8) } else { 8 };
    Some(DipRuleStatus {
        reference_price_usd: plain_number(dip.reference_price_usd, 8),
        spot_price_usd: readable_price(spot).then(|| plain_number(spot, dp)),
        steps: dip
            .steps
            .iter()
            .map(|s| DipStepStatus {
                below_pct: s.below_pct.to_string(),
                multiple: s.multiple.to_string(),
                price_usd: plain_number(dip.step_price(s), dp),
                asks_usdc: asks(s.multiple),
            })
            .collect(),
        reached_below_pct: dip.reached(spot).map(|s| s.below_pct.to_string()),
        multiple: multiple.to_string(),
        asks_usdc: asks(multiple),
    })
}

/// What only the caller that knows this cycle's price can state (#228): the dip rule read
/// at it, and the size of a buy that is not due yet.
pub(crate) fn attach_plan_rules(ps: &mut AccumulationPlanStatus, cfg: &AccumulationPlanConfig, fills: &PlanFills, spot: f64) {
    ps.dip_rule = dip_rule_status(cfg, spot);
    let open = matches!(ps.status.as_str(), "waiting" | "pending" | "paused" | "blocked") && !ps.progress_unknown;
    ps.next_buy = if open { next_buy_status(cfg, fills, spot) } else { None };
}

/// The next buy of a plan that is not due: never stated larger than what is left of the
/// budget or the target can make it, because a person may prepare the amount they read.
/// None without either setting. Guardrails are not in it, as they are not in the nominal
/// amount: they are applied when the buy comes due.
fn next_buy_status(cfg: &AccumulationPlanConfig, fills: &PlanFills, spot: f64) -> Option<NextBuyStatus> {
    let rules = resolve_plan_rules(cfg).ok().filter(PlanRules::any)?;
    let nominal = cfg.budget_usdc / cfg.tranches as f64;
    let remaining = cfg.budget_usdc - fills.spent_usdc;
    let cost = |price: f64| rules.target_nock.map_or(f64::INFINITY, |t| target_cost_usdc(t, fills, price));
    // A step asks for its amount from its own price down, and what is left of the target
    // costs the most at that price.
    let on_a_dip = rules
        .dip
        .iter()
        .flat_map(|d| d.steps.iter().map(|s| (nominal * s.multiple).min(remaining).min(cost(d.step_price(s)))))
        .fold(0.0, f64::max);
    let cents = |v: f64| format!("{:.2}", floor_cents(v));
    let said = |usdc: String, note: Option<String>| Some(NextBuyStatus { usdc, note });
    if rules.target_nock.is_some() && !readable_price(spot) {
        return said(
            cents(nominal.min(remaining).max(on_a_dip)),
            Some("at most: what is left of the NOCK target cannot be priced this cycle".to_string()),
        );
    }
    let left = remaining.min(cost(spot));
    // As the directive rounds it: the nominal amount in cents, unless that is over what is left.
    if (nominal * 100.0).round() / 100.0 > left + 1e-9 {
        let short = rules.target_nock.map_or(0.0, |t| target_shortfall(t, fills));
        let note = if left >= remaining {
            "all that is left of the budget".to_string()
        } else if left <= PLAN_DUST_USDC {
            format!("the smallest buy NockNock advises: the last {short:.0} NOCK of the target are worth about that or less")
        } else {
            format!("at this cycle's price, what buys the last {short:.0} NOCK of the target")
        };
        return said(cents(left), Some(note));
    }
    let larger = on_a_dip > nominal + 0.005;
    said(format!("{nominal:.2}"), larger.then(|| format!("more on a dip, by your dip rule, up to ${}", cents(on_a_dip))))
}
