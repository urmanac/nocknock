//! The stdio MCP text for the plan's NOCK target and dip rule (issue #228), on the plan
//! statuses the worker's own code produced (testdata/plan_rules/golden_plan_rules.json).
//! Lives outside src/bin so cargo does not take it for another binary.

use super::*;

fn golden() -> Value {
    serde_json::from_str(include_str!("../testdata/plan_rules/golden_plan_rules.json")).unwrap()
}

fn text(plan: &Value) -> String {
    format_accumulation_plan(&json!({ "derived_metrics": { "accumulation_plan": plan } }))
}

#[test]
fn stdio_prints_the_workers_own_target_and_dip_lines() {
    for (name, case) in golden().as_object().unwrap() {
        let out = text(&case["plan"]);
        assert!(out.contains(case["mcp_lines"].as_str().unwrap()), "{name}: {out}");
    }
}

#[test]
fn stdio_says_why_the_buy_is_larger_and_what_shrank_it() {
    let g = golden();
    let due = text(&g["due_on_a_dip"]["plan"]);
    assert!(due.contains("4 of 8 — $75.00 due now (nominal $50.00)"), "{due}");
    assert!(due.contains("• Dip rule now: spot $0.0094 is at or below $0.009538, 5% under your $0.01004 reference"), "{due}");
    assert!(!due.contains("Constraint"), "{due}");
    let shrunk = text(&g["due_on_a_dip_shrunk"]["plan"]);
    assert!(shrunk.contains("$60.00 due now") && shrunk.contains("• Constraint: stable balance"), "{shrunk}");
    let waiting = text(&g["waiting"]["plan"]);
    assert!(waiting.contains("$50.00 when due (more on a dip, by your dip rule)"), "{waiting}");
    let done = text(&g["complete_at_target"]["plan"]);
    assert!(done.contains("none (plan complete)") && done.contains("• Ended: The NOCK target is reached"), "{done}");
}

#[test]
fn stdio_text_of_a_plan_without_the_settings_does_not_change() {
    let mut plan = golden()["due_on_a_dip_shrunk"]["plan"].clone();
    for k in ["target_nock", "target_remaining_nock", "target_progress_pct", "dip_rule"] {
        plan.as_object_mut().unwrap().remove(k);
    }
    let out = text(&plan);
    assert!(!out.contains("target:") && !out.contains("Dip rule") && !out.contains("Constraint"), "{out}");
}
