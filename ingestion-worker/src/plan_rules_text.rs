//! Words for the accumulation plan's NOCK target and dip rule (issue #228).
//!
//! This file is compiled into both binaries, like fill_text.rs: the worker (its advice, its
//! notifications and its HTTP MCP text) and the stdio MCP server, which cannot import from
//! main.rs. It depends on serde_json only and reads the snapshot's `accumulation_plan`
//! object. With neither setting every function returns nothing, so such a plan reads as
//! it did before.

use serde_json::Value;

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(|x| x.as_str()).filter(|x| !x.is_empty())
}

/// An amount of NOCK in whole NOCK; anything that is not a number as it is.
fn whole(v: &str) -> String {
    v.parse::<f64>().map(|n| format!("{n:.0}")).unwrap_or_else(|_| v.to_string())
}

fn ledger_unread(plan: &Value) -> bool {
    plan.get("progress_unknown").and_then(|x| x.as_bool()) == Some(true)
}

/// "12345 of 38566 NOCK acquired (32.0%), 26221 to go". None without a target.
pub fn target_progress(plan: &Value) -> Option<String> {
    let target = text(plan, "target_nock")?;
    if ledger_unread(plan) {
        return Some(format!("{target} NOCK; how much is acquired is unknown this cycle"));
    }
    Some(format!(
        "{} of {target} NOCK acquired ({}%), {} to go",
        whole(text(plan, "acquired_nock")?),
        text(plan, "target_progress_pct")?,
        whole(text(plan, "target_remaining_nock")?)
    ))
}

/// Why the dip rule asks for more than the nominal amount now: the step, the reference and
/// the price. None when it does not (no rule, no step reached, or a multiple of 1).
pub fn dip_reason(plan: &Value) -> Option<String> {
    let dip = plan.get("dip_rule").filter(|d| !d.is_null())?;
    let reached = text(dip, "reached_below_pct")?;
    let step = dip.get("steps")?.as_array()?.iter().find(|s| text(s, "below_pct") == Some(reached))?;
    let multiple = text(dip, "multiple").filter(|m| *m != "1")?;
    Some(format!(
        "spot ${} is at or below ${}, {reached}% under your ${} reference, so your dip rule asks for {multiple} times the nominal ${}: ${}",
        text(dip, "spot_price_usd")?,
        text(step, "price_usd")?,
        text(dip, "reference_price_usd")?,
        text(plan, "nominal_tranche_usdc")?,
        text(dip, "asks_usdc")?
    ))
}

/// What ended a complete plan, in words. None while it runs, and for a plan with no target
/// (only its budget can end it).
pub fn plan_end_sentence(plan: &Value) -> Option<String> {
    let by = text(plan, "completed_by")?;
    let of = format!("{} of {} NOCK acquired", whole(text(plan, "acquired_nock")?), text(plan, "target_nock")?);
    if by == "budget" {
        return Some(format!("The budget is spent before the NOCK target was reached: {of}."));
    }
    let short = text(plan, "target_remaining_nock").and_then(|r| r.parse::<f64>().ok()).is_some_and(|r| r > 0.0);
    Some(format!(
        "The NOCK target is reached: {of}.{}",
        if short { " What is left is worth less than $1 at the plan's average cost, so it counts as reached." } else { "" }
    ))
}

/// The amount of a tranche that is not due yet, and what to add after it: " (note)" or
/// nothing. The worker sizes it with what is left of the budget and the target (`next_buy`);
/// without the settings it is the nominal amount alone.
pub fn next_buy(plan: &Value) -> (String, String) {
    let next = plan.get("next_buy").filter(|n| !n.is_null());
    let usdc = next.and_then(|n| text(n, "usdc")).or(text(plan, "nominal_tranche_usdc")).unwrap_or("n/a");
    let note = next.and_then(|n| text(n, "note")).map(|n| format!(" ({n})")).unwrap_or_default();
    (usdc.to_string(), note)
}

/// The get_accumulation_plan lines, each ending in a newline. Empty with neither setting.
pub fn plan_rule_lines(plan: &Value) -> String {
    let mut out = String::new();
    if let Some(p) = target_progress(plan) {
        out.push_str(&format!("• NOCK target: {p}\n"));
    }
    if let Some(s) = plan_end_sentence(plan) {
        out.push_str(&format!("• Ended: {s}\n"));
    }
    let Some(dip) = plan.get("dip_rule").filter(|d| !d.is_null()) else { return out };
    let g = |v: &Value, k: &str| text(v, k).unwrap_or("n/a").to_string();
    let steps: Vec<String> = dip
        .get("steps")
        .and_then(|s| s.as_array())
        .into_iter()
        .flatten()
        .map(|s| format!("{} times nominal (${}) at or below ${} ({}% under)", g(s, "multiple"), g(s, "asks_usdc"), g(s, "price_usd"), g(s, "below_pct")))
        .collect();
    out.push_str(&format!("• Dip rule, from your ${} reference, asks for {}\n", g(dip, "reference_price_usd"), steps.join("; ")));
    if text(plan, "status") == Some("complete") {
        return out;
    }
    // No amount here when the rule adds nothing: the buy can still be under the nominal one.
    let now = match (dip_reason(plan), text(dip, "spot_price_usd"), text(dip, "reached_below_pct")) {
        (Some(why), ..) => why,
        (None, None, _) => "the spot price could not be read, so no step applies".to_string(),
        (None, Some(spot), None) => format!("spot ${spot} is above every step, so your dip rule does not enlarge the buy"),
        (None, Some(spot), Some(b)) => format!("spot ${spot} reaches the {b}% step, whose multiple is 1, so your dip rule does not enlarge the buy"),
    };
    out.push_str(&format!("• Dip rule now: {now}\n"));
    out
}
