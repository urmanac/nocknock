//! The accumulation plan's NOCK target and dip rule (issue #228). A person swaps the amount
//! this code prints: the worst failures are a buy larger than the rule says and a plan that
//! never ends, so most of what is here pins those two.
//!
//! The settings are the operator's plan of 2026-12-24: 8 buys of $50, budget $400, target
//! 38,566 NOCK, reference $0.01004, 5% -> 1.5 and 10% -> 2.
use super::*;
use serde_json::Value;

const BUDGET: f64 = 400.0;
const TARGET: f64 = 38566.0;

fn t(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

const START: &str = "2026-12-24T12:00:00Z";
const BASE: &str = "id: december\nbudget_usdc: 400\ntranches: 8\ninterval_hours: 24\n";
const TARGET_YAML: &str = "target_nock: 38566\n";
const DIP_YAML: &str =
    "dip_rule:\n  reference_price_usd: 0.01004\n  steps:\n    - {below_pct: 5, multiple: 1.5}\n    - {below_pct: 10, multiple: 2}\n";

/// The plan as the worker reads it: a config.yaml on disk through `load_app_config`, whose
/// YAML reader is the `config` crate's and not serde_yaml.
fn load(plan_yaml: &str) -> anyhow::Result<AccumulationPlanConfig> {
    let path = std::env::temp_dir().join(format!("nocknock-plan-rules-{}.yaml", Uuid::now_v7()));
    let indented: String = plan_yaml.lines().map(|l| format!("  {l}\n")).collect();
    std::fs::write(&path, format!("accumulation_plan:\n{indented}")).unwrap();
    let loaded = load_app_config("/nonexistent/example", Some(path.to_str().unwrap()), false);
    std::fs::remove_file(&path).unwrap();
    Ok(loaded?.accumulation_plan.expect("the plan is configured"))
}

fn cfg(extra: &str) -> AccumulationPlanConfig {
    load(&format!("{BASE}{extra}")).unwrap()
}

fn full() -> AccumulationPlanConfig {
    cfg(&format!("{TARGET_YAML}{DIP_YAML}"))
}

fn guards(spot: f64) -> PlanGuards {
    PlanGuards { spot_price: spot, wallet_usdc: 5000.0, ..Default::default() }
}

fn fills(count: i64, spent: f64, acquired: f64) -> PlanFills {
    PlanFills {
        count,
        spent_usdc: spent,
        acquired_nock: acquired,
        last_at: (count > 0).then(|| t(START)),
        first_price: (count > 0).then_some(0.01004),
    }
}

/// The directive two days after the last buy, so the cadence never holds it back.
fn decide(cfg: &AccumulationPlanConfig, f: &PlanFills, g: &PlanGuards) -> PlanDirective {
    plan_directive(cfg, f, g, false, t(START) + chrono::Duration::days(2))
}

/// The amount due and what limited it.
fn due(cfg: &AccumulationPlanConfig, f: &PlanFills, g: &PlanGuards) -> (f64, Option<String>) {
    match decide(cfg, f, g) {
        PlanDirective::TrancheDue { usdc, limited_by } => (usdc, limited_by),
        other => panic!("no tranche is due: {other:?}"),
    }
}

fn invalid(extra: &str) -> String {
    match decide(&cfg(extra), &PlanFills::default(), &guards(0.01)) {
        PlanDirective::Invalid { reason } => reason,
        other => panic!("{extra:?} must be invalid, not {other:?}"),
    }
}

/// The status as the directive engine publishes it.
fn status(cfg: &AccumulationPlanConfig, f: &PlanFills, g: &PlanGuards) -> AccumulationPlanStatus {
    let mut ps = build_plan_status(cfg, f, &decide(cfg, f, g));
    attach_plan_rules(&mut ps, cfg, f, g.spot_price);
    ps
}

// ---------------- Settings ----------------

#[test]
fn test_half_filled_or_impossible_settings_make_the_plan_invalid() {
    let steps = |s: &str| format!("dip_rule:\n  reference_price_usd: 0.01004\n  steps: {s}\n");
    for (extra, says) in [
        ("target_nock:\n".to_string(), "target_nock is empty"),
        ("target_nock: 0\n".to_string(), "target_nock must be greater than zero (it is 0)"),
        ("target_nock: -5\n".to_string(), "must be greater than zero"),
        ("target_nock: \".nan\"\n".to_string(), "target_nock"),
        ("target_nock: inf\n".to_string(), "target_nock"),
        ("target_nock: \"38,566\"\n".to_string(), "must be a number greater than zero (it is \"38,566\")"),
        ("target_nock: [1]\n".to_string(), "must be a number"),
        ("dip_rule:\n".to_string(), "dip_rule needs reference_price_usd and steps"),
        ("dip_rule: 5\n".to_string(), "dip_rule needs"),
        ("dip_rule: {}\n".to_string(), "reference_price_usd is empty"),
        ("dip_rule: {}\n".to_string(), "steps must list at least one step"),
        ("dip_rule: {reference_price_usd: 0.01004}\n".to_string(), "steps must list at least one step"),
        ("dip_rule: {steps: [{below_pct: 5, multiple: 2}]}\n".to_string(), "reference_price_usd is empty"),
        ("dip_rule: {reference_price_usd: 0, steps: [{below_pct: 5, multiple: 2}]}\n".to_string(), "greater than zero"),
        (steps("[]"), "at least one step"),
        (steps("{below_pct: 5, multiple: 2}"), "at least one step"),
        (steps("[5]"), "steps[1] needs below_pct and multiple"),
        (steps("[{multiple: 2}]"), "steps[1].below_pct must be a number between 0 and 100"),
        (steps("[{below_pct: 5}]"), "steps[1].multiple must be a number of 1 or more"),
        (steps("[{below_pct: 0, multiple: 2}]"), "below_pct"),
        (steps("[{below_pct: 100, multiple: 2}]"), "below_pct"),
        (steps("[{below_pct: -5, multiple: 2}]"), "below_pct"),
        (steps("[{below_pct: 5, multiple: 0.99}]"), "multiple"),
        (steps("[{below_pct: 5, multiple: inf}]"), "multiple"),
        (steps("[{below_pct: 5, multiple: 1.0e+308}]"), "multiple"),
        (steps("[{below_pct: 5, multiple: 2}, {below_pct: 5.0, multiple: 3}]"), "two steps at below_pct 5"),
        (steps("[{below_pct: 10, multiple: 1.5}, {below_pct: 5, multiple: 2}]"), "the deeper step at below_pct 10 has a smaller multiple (1.5) than the one at 5 (2)"),
        (steps("[{below_pct: 5, multiple: 2, multiplier: 3}]"), "does not know: multiplier"),
        ("dip_rule: {reference_price_usd: 0.01004, steps: [{below_pct: 5, multiple: 2}], step: 1}\n".to_string(), "does not know: step"),
    ] {
        let reason = invalid(&extra);
        assert!(reason.contains(says), "{extra:?} says {reason:?}");
        // Named in the status and the advice, with none of the new fields: nothing is guessed.
        let ps = status(&cfg(&extra), &PlanFills::default(), &guards(0.009));
        assert_eq!((ps.status.as_str(), ps.tranche_usdc.as_str()), ("invalid", "0.00"));
        assert!(ps.target_nock.is_none() && ps.dip_rule.is_none());
        assert!(plan_advice(&ps, 0.009).1.contains(&reason));
        assert_eq!(
            detection_gate(&cfg(&extra), &PlanFills::default(), false, t(START)),
            DetectionGate::Skip { reason: "the plan configuration is invalid".to_string(), list_known: false }
        );
    }
    // Every problem is listed at once.
    let both = invalid("target_nock: 0\ndip_rule: {}\n");
    assert!(both.contains("target_nock") && both.contains("reference_price_usd") && both.contains("steps"));
}

#[test]
fn test_a_setting_written_twice_or_not_a_number_never_loads() {
    // The worker's own YAML reader refuses the file and names the key, at every depth, so
    // the last of two values is never used silently.
    let steps = |s: &str| format!("dip_rule:\n  reference_price_usd: 0.01004\n  steps:\n    - {s}\n");
    for (extra, key) in [
        (steps("{below_pct: 5, multiple: 1.5, multiple: 8}"), "multiple"),
        (steps("{below_pct: 5, below_pct: 1, multiple: 1.5}"), "below_pct"),
        (format!("{}  reference_price_usd: 0.02\n", steps("{below_pct: 5, multiple: 1.5}")), "reference_price_usd"),
        (format!("{}  steps:\n    - {{below_pct: 1, multiple: 8}}\n", steps("{below_pct: 5, multiple: 1.5}")), "steps"),
        (format!("{DIP_YAML}{DIP_YAML}"), "dip_rule"),
        (format!("{TARGET_YAML}target_nock: 99999\n"), "target_nock"),
    ] {
        let e = load(&format!("{BASE}{extra}")).expect_err(&extra).to_string();
        assert!(e.contains("duplicated key") && e.contains(key), "{extra:?}: {e}");
    }
    for bad in ["target_nock: .nan\n", "target_nock: .inf\n"] {
        assert!(load(&format!("{BASE}{bad}")).is_err(), "{bad:?}");
    }
}

#[test]
fn test_a_misspelt_plan_setting_makes_the_plan_invalid_and_is_named() {
    // 41,176 NOCK for $350 is past the 38,566 the operator meant to stop at.
    let f = fills(7, 350.0, 41176.0);
    for (extra, key) in [
        ("target_nocks: 38566\n", "target_nocks"),
        ("target-nock: 38566\n", "target-nock"),
        ("target_nock: 38566\ndip_rules: {reference_price_usd: 0.01004}\n", "dip_rules"),
        ("reference_price_usd: 0.01004\n", "reference_price_usd"),
        ("cash_reserve: 688\n", "cash_reserve"),
        ("target_nocks:\n", "target_nocks"),
    ] {
        match decide(&cfg(extra), &f, &guards(0.0085)) {
            PlanDirective::Invalid { reason } => {
                assert_eq!(reason, format!("accumulation_plan has a setting NockNock does not know: {key}"))
            }
            other => panic!("{extra:?}: {other:?}"),
        }
    }
    // The loader folds case, so this one is the setting itself.
    assert_eq!(decide(&cfg("Target_NOCK: 38566\n"), &f, &guards(0.0085)), PlanDirective::Complete);
    // Every setting the example documents is known.
    let every = "starts_at: \"2026-12-24T00:00:00Z\"\nvenue: Aero\nmax_price_usd: 0.02\npause_when_overextended: true\nrespect_cash_target: true\ncash_reserve_usdc: 688\n";
    assert!(resolve_plan_rules(&cfg(&format!("{every}{TARGET_YAML}{DIP_YAML}"))).is_ok());
}

#[test]
fn test_valid_settings_are_read_in_any_order_and_neither_is_required() {
    assert_eq!(resolve_plan_rules(&cfg("")).unwrap(), PlanRules::default());
    let r = resolve_plan_rules(&cfg("dip_rule: {reference_price_usd: 1, steps: [{below_pct: 10, multiple: 2}, {below_pct: 5, multiple: 1}]}\n")).unwrap();
    let steps = r.dip.unwrap().steps;
    assert_eq!(steps, vec![DipStep { below_pct: 5.0, multiple: 1.0 }, DipStep { below_pct: 10.0, multiple: 2.0 }]);
    assert_eq!(resolve_plan_rules(&cfg(TARGET_YAML)).unwrap().target_nock, Some(TARGET));
}

#[test]
fn test_the_example_config_documents_both_settings_and_they_are_valid_uncommented() {
    let example = include_str!("../config.yaml.example");
    let parsed: AppConfig = serde_yaml::from_str(example).unwrap();
    assert!(parsed.accumulation_plan.is_none(), "the example configures no plan");
    let block: String = example
        .lines()
        .skip_while(|l| *l != "# accumulation_plan:")
        .take_while(|l| !l.is_empty())
        .map(|l| format!("{}\n", l.strip_prefix("# ").or(l.strip_prefix('#')).unwrap()))
        .collect();
    let parsed: AppConfig = serde_yaml::from_str(&block).unwrap();
    let rules = resolve_plan_rules(&parsed.accumulation_plan.unwrap()).unwrap();
    assert!(rules.target_nock.is_some());
    assert_eq!(rules.dip.unwrap().steps.len(), 2);
}

// ---------------- The dip rule ----------------

#[test]
fn test_the_deepest_step_reached_sizes_the_buy_and_the_boundary_is_included() {
    let c = cfg(DIP_YAML);
    for (spot, usdc) in [
        (0.02, 50.0),
        (0.01004, 50.0),
        (0.00953801, 50.0),
        (0.009538, 75.0), // 0.01004 less 5%, exactly
        (0.0094, 75.0),
        (0.00903601, 75.0),
        (0.009036, 100.0), // less 10%, exactly
        (0.001, 100.0),
    ] {
        assert_eq!(due(&c, &PlanFills::default(), &guards(spot)), (usdc, None), "at {spot}");
    }
}

#[test]
fn test_no_decimal_step_price_is_missed_or_widened_by_a_float_rounding() {
    // Every reference of five decimals from 0.00500 to 0.02000 at every whole percent: the
    // step price has seven decimals, written out here as a decimal and parsed.
    for reference in 500..=2000u64 {
        for pct in 1..100u64 {
            let rule = DipRule {
                reference_price_usd: format!("0.{reference:05}").parse().unwrap(),
                steps: vec![DipStep { below_pct: pct as f64, multiple: 2.0 }],
            };
            let step = reference * (100 - pct); // in units of 0.0000001
            let price = |tenths: u64| format!("0.{tenths:08}").parse::<f64>().unwrap();
            assert!(rule.reached(price(step * 10)).is_some(), "0.{reference:05} less {pct}%");
            assert!(rule.reached(price(step * 10 + 1)).is_none(), "0.{reference:05} less {pct}% plus 0.00000001");
        }
    }
}

#[test]
fn test_an_unreadable_price_never_enlarges_a_buy() {
    for spot in [0.0, -0.001, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let g = guards(spot);
        assert_eq!(due(&cfg(DIP_YAML), &PlanFills::default(), &g), (50.0, None), "{spot}");
        let ps = status(&cfg(DIP_YAML), &PlanFills::default(), &g);
        let dip = ps.dip_rule.as_ref().unwrap();
        assert_eq!((dip.spot_price_usd.clone(), dip.reached_below_pct.clone(), dip.multiple.as_str()), (None, None, "1"));
        assert!(plan_rules_text::plan_rule_lines(&plan_as_json(&ps)).contains("could not be read, so no step applies"));
        // With a target, what is left cannot be priced: nothing is advised.
        for f in [PlanFills::default(), fills(7, 380.0, 38000.0)] {
            match decide(&full(), &f, &g) {
                PlanDirective::Blocked { reason } => assert!(reason.contains("price could not be read")),
                other => panic!("{spot}: {other:?}"),
            }
        }
    }
}

#[test]
fn test_every_guardrail_applies_after_the_multiple_and_the_text_stays_true() {
    let c = cfg(DIP_YAML);
    let dip = 0.009; // asks for $100
    let base = guards(dip);
    let reserve = PlanGuards { standing_reserve_usdc: Some(4940.0), ..base };
    let tax = PlanGuards { tax_reserve_usd: 4920.0, ..base };
    let cash = PlanGuards { cash_target_usd: 4970.0, ..base };
    for (g, usdc, names) in [(reserve, 60.0, "protected cash reserve"), (tax, 80.0, "tax reserve"), (cash, 30.0, "cash target")] {
        let (got, limit) = due(&c, &PlanFills::default(), &g);
        assert!((got - usdc).abs() < 1e-9, "{names}: {got}");
        assert!(limit.as_ref().unwrap().contains(names));
        let ps = status(&c, &PlanFills::default(), &g);
        let (action, details) = plan_advice(&ps, dip);
        assert_eq!(action, "DCA TRANCHE DUE (1 of 8)");
        assert!(details.contains("Sized below that $100.00: "), "{details}");
        assert!(!details.contains("Sized below the nominal"), "{details}");
        // $30 is not larger than the nominal $50, whatever the rule asked for.
        assert_eq!(details.contains("Larger than the nominal buy"), usdc > 50.0, "{details}");
        assert_eq!(details.contains("Why this size"), usdc <= 50.0, "{details}");
    }
    // The price ceiling and the RSI pause hold it back whatever the rule asks for.
    let mut ceiling = c.clone();
    ceiling.max_price_usd = Some(0.0089);
    assert!(matches!(decide(&ceiling, &PlanFills::default(), &base), PlanDirective::Paused { .. }));
    assert!(matches!(decide(&c, &PlanFills::default(), &PlanGuards { overextended: true, ..base }), PlanDirective::Paused { .. }));
    // Nothing spendable blocks, as before.
    assert!(matches!(decide(&c, &PlanFills::default(), &PlanGuards { wallet_usdc: 0.5, ..base }), PlanDirective::Blocked { .. }));
}

#[test]
fn test_the_budget_is_a_hard_cap_to_the_cent() {
    let c = cfg(DIP_YAML);
    // Fractions of a cent included: $99.997 left is $99.99, never $100.00.
    for spent in [300.0, 300.003, 330.0, 349.994, 349.996, 350.004, 398.0, 398.994] {
        for c in [&c, &full()] {
            let (usdc, _) = due(c, &fills(5, spent, 20000.0), &guards(0.009));
            let printed: f64 = format!("{usdc:.2}").parse().unwrap();
            assert!(printed <= (BUDGET - spent) + 1e-9, "spent {spent}: ${printed}");
            assert!(printed <= 100.0 && printed > BUDGET - spent - 0.01 - 1e-9);
        }
    }
    let (usdc, limit) = due(&c, &fills(5, 340.0, 30000.0), &guards(0.009));
    assert_eq!((usdc, limit.as_deref()), (60.0, Some("only $60.00 of the plan budget remains")));
    assert_eq!(decide(&c, &fills(5, 399.5, 30000.0), &guards(0.009)), PlanDirective::Complete);
}

#[test]
fn test_the_printed_amount_never_passes_a_reserve_or_the_wallet_by_a_part_of_a_cent() {
    let reserve = |wallet: f64| PlanGuards { standing_reserve_usdc: Some(688.0), wallet_usdc: wallet, ..guards(0.01004) };
    for (wallet, printed) in [(727.9982, "39.99"), (737.9951, "49.99"), (738.0, "50.00"), (737.99, "49.99"), (700.0049, "12.00")] {
        let ps = status(&full(), &PlanFills::default(), &reserve(wallet));
        assert_eq!(ps.tranche_usdc, printed, "wallet {wallet}");
        let named = ps.binding_constraint.is_some_and(|c| c.contains("protected cash reserve"));
        assert_eq!(named, printed != "50.00", "wallet {wallet}: the limit is named whenever it takes something off");
    }
    // Every guardrail, over a run of fractions of a cent.
    for i in 0..2000 {
        let x = 1.0 + i as f64 * 0.0437 + 0.0001 * (i % 7) as f64;
        for g in [
            PlanGuards { wallet_usdc: x, ..guards(0.009) },
            PlanGuards { tax_reserve_usd: 5000.0 - x, ..guards(0.009) },
            PlanGuards { cash_target_usd: 5000.0 - x, ..guards(0.009) },
            PlanGuards { standing_reserve_usdc: Some(5000.0 - x), ..guards(0.009) },
        ] {
            let printed: f64 = status(&full(), &PlanFills::default(), &g).tranche_usdc.parse().unwrap();
            assert!(printed <= x + 1e-9 && printed > x.min(100.0) - 0.01 - 1e-9, "${printed} with ${x} spendable");
        }
    }
    // Rounding down can leave less than the smallest buy: nothing is advised, with the reason.
    let mut small = full();
    (small.budget_usdc, small.tranches) = (400.0, 400);
    match decide(&small, &PlanFills::default(), &PlanGuards { wallet_usdc: 0.996, ..guards(0.01004) }) {
        PlanDirective::Blocked { reason } => assert!(reason.contains("wallet USDC"), "{reason}"),
        other => panic!("{other:?}"),
    }
}

// ---------------- The NOCK target ----------------

#[test]
fn test_the_last_buy_is_capped_at_what_is_left_of_the_target() {
    let c = full();
    // 3,566 NOCK left at $0.01004 cost $35.80; a dip asks for more and gets no more.
    let (usdc, limit) = due(&c, &fills(7, 350.0, 35000.0), &guards(0.01004));
    assert_eq!(usdc, 35.80);
    assert_eq!(limit.as_deref(), Some("only 3566 NOCK are left of the plan's 38566 NOCK target, about $35.80 at spot"));
    let (usdc, limit) = due(&c, &fills(5, 250.0, 35000.0), &guards(0.009));
    assert_eq!(usdc, 32.09);
    assert!(limit.unwrap().contains("NOCK target"));
    // The smaller of the budget and the target wins, and is the one named.
    let (usdc, limit) = due(&c, &fills(7, 380.0, 35000.0), &guards(0.01004));
    assert_eq!((usdc, limit.as_deref()), (20.0, Some("only $20.00 of the plan budget remains")));
}

#[test]
fn test_the_plan_ends_at_its_target_or_its_budget_from_the_ledger_alone() {
    let c = full();
    let ended = |f: &PlanFills| -> Vec<Option<String>> {
        [0.0001, 0.009, 0.01004, 5.0, f64::NAN].iter().map(|s| status(&c, f, &guards(*s)).completed_by).collect()
    };
    let all = |v: &str| vec![Some(v.to_string()); 5];
    assert_eq!(ended(&fills(8, 380.0, 38566.0)), all("target"));
    assert_eq!(ended(&fills(8, 380.0, 40000.0)), all("target"));
    // Average cost $0.01: 99 NOCK short is $0.99, under the dust; 101 NOCK is $1.01, open.
    assert_eq!(ended(&fills(8, 384.67, 38467.0)), all("target"));
    assert_eq!(ended(&fills(8, 384.65, 38465.0)), vec![None; 5]);
    // The budget first, short of the target; and both at once is the target.
    assert_eq!(ended(&fills(8, 400.0, 35000.0)), all("budget"));
    assert_eq!(ended(&fills(8, 400.0, 38566.0)), all("target"));
    // Without a target the plan ends as it always did and says nothing new.
    let plain = status(&cfg(""), &fills(8, 400.0, 50000.0), &guards(0.01));
    assert_eq!((plain.status.as_str(), plain.completed_by), ("complete", None));
    assert_eq!(status(&cfg(""), &fills(8, 380.0, 50000.0), &guards(0.01)).status, "tranche_due");
}

#[test]
fn test_what_is_left_is_never_stuck_under_the_smallest_buy() {
    // 120 NOCK short: $1.20 at the average cost of $0.01, so the plan is open, but $0.60 at
    // $0.005. It asks for the smallest buy, $1.00, and that ends it.
    let c = full();
    let f = fills(8, 384.46, 38446.0);
    let (usdc, limit) = due(&c, &f, &guards(0.005));
    assert_eq!(usdc, 1.0);
    assert!(limit.unwrap().contains("only 120 NOCK are left of the plan's 38566 NOCK target, under $1.00 at spot"));
    let after = PlanFills { spent_usdc: f.spent_usdc + 1.0, acquired_nock: f.acquired_nock + 1.0 / 0.005 * 0.97, count: 9, ..f };
    assert_eq!(decide(&c, &after, &guards(0.005)), PlanDirective::Complete);
}

// ---------------- Whole plans ----------------

struct Run {
    buys: Vec<f64>,
    spent: f64,
    acquired: f64,
    ended_by: String,
}

/// Follow the plan's own advice, one buy a day at `price(day)`, each swap paying `cost`
/// over spot. Every printed amount is checked against the rule as the issue states it.
fn run_plan(c: &AccumulationPlanConfig, price: impl Fn(usize) -> f64, cost: f64) -> Run {
    let nominal = c.budget_usdc / c.tranches as f64;
    let mut f = PlanFills::default();
    let mut buys = Vec::new();
    for day in 0..100 {
        let spot = price(day);
        let now = t(START) + chrono::Duration::days(day as i64);
        let d = plan_directive(c, &f, &guards(spot), false, now);
        let ps = build_plan_status(c, &f, &d);
        match d {
            PlanDirective::Complete => {
                return Run { buys, spent: f.spent_usdc, acquired: f.acquired_nock, ended_by: ps.completed_by.unwrap_or_default() };
            }
            PlanDirective::TrancheDue { .. } => {}
            other => panic!("day {day}: {other:?}"),
        }
        assert_eq!(ps.tranche_index as usize, day + 1);
        assert!(ps.tranches_total >= ps.tranche_index);
        // What a person reads and swaps.
        let usdc: f64 = ps.tranche_usdc.parse().unwrap();
        let allowed = if spot <= 0.009036 { 2.0 } else if spot <= 0.009538 { 1.5 } else { 1.0 };
        assert!(usdc >= 1.0 && usdc <= nominal * allowed + 1e-9, "day {day}: ${usdc} at {spot}");
        assert!(f.spent_usdc + usdc <= c.budget_usdc + 1e-9, "day {day}: over the budget");
        // At spot it never passes the target, except by part of the smallest buy, $1.
        if c.target_nock.is_some() && usdc > 1.0 {
            assert!(f.acquired_nock + usdc / spot <= TARGET + 1e-3, "day {day}: past the target");
        }
        buys.push(usdc);
        f.count += 1;
        f.spent_usdc += usdc;
        f.acquired_nock += usdc / (spot * (1.0 + cost));
        f.last_at = Some(now);
        f.first_price = f.first_price.or(Some(spot * (1.0 + cost)));
    }
    panic!("the plan never ended: {buys:?}");
}

#[test]
fn test_a_whole_plan_at_a_flat_a_rising_and_a_falling_price() {
    let c = full();
    // Flat at the reference: seven nominal buys, then what is left of the target.
    let flat = run_plan(&c, |_| 0.01004, 0.0);
    assert_eq!(flat.buys, vec![50.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0, 37.20]);
    assert_eq!(flat.ended_by, "target");
    assert!((flat.spent - 387.20).abs() < 1e-9 && TARGET - flat.acquired < 1.0);

    // Rising 2% a day: the same dollars each day, the budget ends it, short of the target.
    let rising = run_plan(&c, |d| 0.01004 * 1.02f64.powi(d as i32), 0.0);
    assert_eq!(rising.buys, vec![50.0; 8]);
    assert_eq!((rising.ended_by.as_str(), rising.spent), ("budget", BUDGET));
    assert!(rising.acquired < TARGET);

    // Falling 3% a day: larger buys, the target reached with budget left.
    let falling = run_plan(&c, |d| 0.01004 * 0.97f64.powi(d as i32), 0.0);
    assert_eq!(falling.buys[..5], [50.0, 50.0, 75.0, 75.0, 100.0]);
    assert_eq!((falling.buys.len(), falling.ended_by.as_str()), (6, "target"));
    assert!(falling.spent < flat.spent && TARGET - falling.acquired < 1.5);
}

#[test]
fn test_every_whole_plan_ends_inside_its_budget_whatever_the_price_and_the_swap_cost() {
    let c = full();
    for cost in [0.0, 0.003, 0.01, 0.03, 0.10] {
        for start in [0.0061, 0.008, 0.009, 0.00904, 0.0095, 0.00954, 0.01004, 0.0125, 0.03] {
            for step in [0.80, 0.93, 0.97, 0.995, 1.0, 1.004, 1.03, 1.25] {
                for wobble in [0.0, 0.06, 0.3] {
                    let price = |d: usize| start * f64::powi(step, d.min(20) as i32) * (1.0 + if d % 2 == 0 { wobble } else { -wobble });
                    let r = run_plan(&c, price, cost);
                    assert!(r.spent <= BUDGET + 1e-9);
                    assert!(r.buys.len() <= 12, "{} buys", r.buys.len());
                    assert!(r.ended_by == "target" || r.ended_by == "budget");
                }
            }
        }
    }
    // The dip rule alone, and the target alone, end too.
    assert_eq!(run_plan(&cfg(DIP_YAML), |_| 0.009, 0.01).buys, vec![100.0; 4]);
    assert_eq!(run_plan(&cfg(TARGET_YAML), |_| 0.005, 0.0).buys, vec![50.0, 50.0, 50.0, 42.83]);
}

// ---------------- What the surfaces say ----------------

/// The status three hours after the last buy: the next one is not due.
fn waiting(c: &AccumulationPlanConfig, f: &PlanFills, spot: f64) -> AccumulationPlanStatus {
    let now = t(START) + chrono::Duration::hours(3);
    let mut ps = build_plan_status(c, f, &plan_directive(c, f, &guards(spot), false, now));
    assert_eq!(ps.status, "waiting");
    attach_plan_rules(&mut ps, c, f, spot);
    ps
}

#[test]
fn test_a_buy_that_is_not_due_yet_is_never_stated_larger_than_what_is_left() {
    let next = |c: &AccumulationPlanConfig, f: &PlanFills, spot: f64, says: &str| {
        let ps = waiting(c, f, spot);
        let advice = plan_advice(&ps, spot).1;
        let (usdc, note) = says.split_once(' ').unwrap_or((says, ""));
        let sp = if note.is_empty() { "" } else { " " };
        assert!(advice.contains(&format!("the next {usdc} tranche{sp}{note} is due at")), "{says}: {advice}");
        let mcp = format_accumulation_plan_text(&json!({ "derived_metrics": { "accumulation_plan": plan_as_json(&ps) } }));
        assert!(mcp.contains(&format!("— {usdc} when due{sp}{note}\n")), "{says}: {mcp}");
    };
    let c = full();
    let dip = |up_to: &str| format!("$50.00 (more on a dip, by your dip rule, up to ${up_to})");
    next(&c, &fills(3, 150.0, 14940.0), 0.0105, &dip("100.00"));
    // The rest of the budget, and the rest of the target, stop a dip buy short of its step.
    next(&c, &fills(5, 320.0, 30000.0), 0.01004, &dip("77.40"));
    next(&c, &fills(5, 320.0, 20000.0), 0.01004, &dip("80.00"));
    next(&c, &fills(6, 300.0, 33000.0), 0.01004, &dip("53.08"));
    // $51.20 of NOCK is left at spot and less than $50 at every step: a dip adds nothing.
    next(&c, &fills(6, 300.0, 33466.0), 0.01004, "$50.00");
    // The reviewers' case: $14 of budget and 120 NOCK left.
    let last = fills(8, 386.0, 38446.0);
    next(&c, &last, 0.01004, "$1.20 (at this cycle's price, what buys the last 120 NOCK of the target)");
    next(&c, &last, 0.005, "$1.00 (the smallest buy NockNock advises: the last 120 NOCK of the target are worth about that or less)");
    next(&c, &fills(8, 386.0, 30000.0), 0.01004, "$14.00 (all that is left of the budget)");
    next(&c, &fills(7, 350.0, 34860.0), 0.01004, "$37.20 (at this cycle's price, what buys the last 3706 NOCK of the target)");
    // No readable price: the most it can be at any price, and it says so.
    next(&c, &fills(3, 150.0, 14940.0), f64::NAN, "$100.00 (at most: what is left of the NOCK target cannot be priced this cycle)");
    next(&c, &last, f64::NAN, "$14.00 (at most: what is left of the NOCK target cannot be priced this cycle)");
    // Each setting alone, and neither: the nominal amount as it always was.
    next(&cfg(TARGET_YAML), &fills(3, 150.0, 14940.0), 0.009, "$50.00");
    next(&cfg(DIP_YAML), &fills(8, 386.0, 30000.0), 0.009, "$14.00 (all that is left of the budget)");
    next(&cfg(""), &fills(8, 386.0, 30000.0), 0.009, "$50.00");

    // Whatever is stated, no price makes the buy larger: the due amount at each of them.
    for f in [fills(3, 150.0, 14940.0), fills(5, 320.0, 30000.0), fills(6, 300.0, 33000.0), fills(6, 300.0, 33466.0)] {
        let nb = waiting(&c, &f, 0.01004).next_buy.unwrap();
        let most: f64 = nb.note.as_deref().and_then(|n| n.split_once("up to $")).map_or(nb.usdc.as_str(), |x| x.1).parse().unwrap();
        let largest = (1..4000).map(|i| due(&c, &f, &guards(i as f64 * 0.00001)).0).fold(0.0, f64::max);
        assert!(largest <= most + 0.005 && largest > most - 0.1, "stated up to ${most}, sized ${largest}");
    }
}

#[test]
fn test_no_line_calls_a_shrunk_buy_the_nominal_amount() {
    let one = "dip_rule: {reference_price_usd: 0.01004, steps: [{below_pct: 5, multiple: 1}, {below_pct: 10, multiple: 2}]}\n";
    let f = fills(7, 350.0, 34860.0);
    for (c, spot, says) in [
        (full(), 0.01004, "spot $0.01004 is above every step, so your dip rule does not enlarge the buy"),
        (cfg(&format!("{TARGET_YAML}{one}")), 0.0095, "spot $0.0095 reaches the 5% step, whose multiple is 1, so your dip rule does not enlarge the buy"),
    ] {
        let ps = status(&c, &f, &guards(spot));
        assert!(ps.status == "tranche_due" && ps.tranche_usdc != "50.00");
        let lines = plan_rules_text::plan_rule_lines(&plan_as_json(&ps));
        assert!(lines.contains(says), "{lines}");
        assert!(!lines.contains("nominal $50.00"), "{lines}");
    }
}

#[test]
fn test_the_printed_spot_agrees_with_the_step_that_applies() {
    let c = cfg(DIP_YAML);
    for (spot, reached, printed) in [
        (0.0095380049, false, "0.009538005"),
        (0.009538, true, "0.009538"),
        (0.00953800000000001, true, "0.009538"),
        (0.0095, true, "0.0095"),
        (0.00903600002, true, "0.00903600002"), // under 5%, a hair over 10%
        (0.0104567891234, false, "0.01045679"),
    ] {
        let d = dip_rule_status(&c, spot).unwrap();
        assert_eq!(d.reached_below_pct.is_some(), reached, "{spot}");
        assert_eq!(d.spot_price_usd.as_deref(), Some(printed));
        let n = |s: &str| s.parse::<f64>().unwrap();
        for s in &d.steps {
            let applies = d.reached_below_pct.as_ref().is_some_and(|r| n(r) >= n(&s.below_pct));
            assert_eq!(n(printed) <= n(&s.price_usd), applies, "{spot} against {}", s.price_usd);
        }
    }
}

#[test]
fn test_a_plan_that_reached_its_target_has_no_budget_left_to_spend_on_the_ladder_lines() {
    let mut env = tests_ladder_suggest::live();
    let mut lines = |f: PlanFills, c: &AccumulationPlanConfig| {
        env.data.derived_metrics.accumulation_plan = Some(status(c, &f, &guards(0.0089)));
        let v = ladder_suggestion(&env, Ok(Some(0.01)));
        v["stated"]["lines"][0].as_str().unwrap().to_string()
    };
    assert_eq!(
        lines(fills(6, 348.5, 38500.0), &full()),
        "Plan budget not yet spent: $0.00 (stated, not a gate): the plan reached its NOCK target and $51.50 of its budget was not needed."
    );
    assert!(lines(fills(6, 387.0, 38600.0), &full()).ends_with("target and $13.00 of its budget was not needed."));
    // A plan that is running, and one its budget ended, read as before.
    assert_eq!(lines(fills(3, 150.0, 14940.0), &full()), "Plan budget not yet spent: $250.00 (stated, not a gate).");
    assert_eq!(lines(fills(8, 399.6, 14940.0), &cfg("")), "Plan budget not yet spent: $0.40 (stated, not a gate).");

    // The simulator's own line, on both transports.
    let mut env = tests_ladder::fixture();
    let mut text = |f: PlanFills| {
        env.data.derived_metrics.accumulation_plan = Some(status(&full(), &f, &guards(0.0089)));
        let ask = [("usdc", "741"), ("low", "0.01"), ("high", "spot")].map(|(k, v)| (k.to_string(), v.to_string()));
        let request = LadderRequest::from_params(&ask.into_iter().collect()).unwrap();
        ladder_text::ladder_text(&simulate_ladder(&env, &request, t(START), "ok").unwrap())
    };
    assert!(text(fills(6, 348.5, 38500.0))
        .contains("the accumulation plan's unspent $0.00 (the plan reached its NOCK target and $51.50 of its budget was not needed);"));
    assert!(text(fills(3, 150.0, 14940.0)).contains("the accumulation plan's unspent $250.00;"));
}

/// The plan statuses the MCP and dashboard tests read, from the worker's own code.
fn golden_statuses() -> Vec<(&'static str, AccumulationPlanStatus)> {
    let c = full();
    let f = fills(3, 150.0, 14940.0);
    let shrunk = PlanGuards { standing_reserve_usdc: Some(4940.0), ..guards(0.0089) };
    let mut unread = build_plan_status(&c, &PlanFills::default(), &plan_directive(&c, &PlanFills::default(), &guards(0.0094), true, t(START)));
    attach_plan_rules(&mut unread, &c, &PlanFills::default(), 0.0094);
    vec![
        ("due_on_a_dip", status(&c, &f, &guards(0.0094))),
        ("due_on_a_dip_shrunk", status(&c, &f, &shrunk)),
        ("last_buy", status(&c, &fills(7, 350.0, 35000.0), &guards(0.01004))),
        ("waiting", waiting(&c, &f, 0.0105)),
        ("waiting_for_the_last_buy", waiting(&c, &fills(8, 386.0, 38446.0), 0.01004)),
        ("complete_at_target", status(&c, &fills(6, 348.5, 38500.0), &guards(0.0089))),
        ("complete_at_budget", status(&c, &fills(8, 400.0, 35000.0), &guards(0.0125))),
        ("ledger_unread", unread),
    ]
}

/// Pins the statuses with their MCP lines and advice. The stdio MCP test and the
/// dashboard's `planRules.render.test.tsx` read this file. Regenerate for an intended change:
///   NOCKNOCK_BLESS_GOLDEN=1 cargo test test_golden_plan_rules
#[test]
fn test_golden_plan_rules() {
    let doc: serde_json::Map<String, Value> = golden_statuses()
        .into_iter()
        .map(|(name, ps)| {
            let plan = plan_as_json(&ps);
            let spot = ps.dip_rule.as_ref().unwrap().spot_price_usd.as_ref().unwrap().parse().unwrap();
            let advice = if ps.status == "complete" { Value::Null } else { json!(plan_advice(&ps, spot).1) };
            let lines = plan_rules_text::plan_rule_lines(&plan);
            (name.to_string(), json!({ "plan": plan, "mcp_lines": lines, "advice": advice }))
        })
        .collect();
    let actual = format!("{}\n", serde_json::to_string_pretty(&doc).unwrap());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/plan_rules/golden_plan_rules.json");
    if std::env::var("NOCKNOCK_BLESS_GOLDEN").is_ok() {
        std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
        std::fs::write(path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(path).expect("testdata/plan_rules/golden_plan_rules.json is checked in");
    assert!(actual == expected, "plan rule text changed; compare {path} with a fresh NOCKNOCK_BLESS_GOLDEN=1 run and `git diff` it");
}

#[test]
fn test_the_http_mcp_text_shows_the_target_and_the_reason() {
    for (name, ps) in golden_statuses() {
        let plan = plan_as_json(&ps);
        let text = format_accumulation_plan_text(&json!({ "derived_metrics": { "accumulation_plan": plan } }));
        let lines = plan_rules_text::plan_rule_lines(&plan);
        assert!(!lines.is_empty() && text.contains(&lines), "{name}: {text}");
    }
    let advice = |name: &str| {
        let ps = golden_statuses().into_iter().find(|(n, _)| *n == name).unwrap().1;
        plan_advice(&ps, 0.0094).1
    };
    let due = advice("due_on_a_dip");
    assert!(due.contains(
        "Buy $75.00 of NOCK (spot $0.00940). Larger than the nominal buy: spot $0.0094 is at or below $0.009538, 5% under your $0.01004 reference, so your dip rule asks for 1.5 times the nominal $50.00: $75.00."
    ), "{due}");
    assert!(due.contains("NOCK target: 14940 of 38566 NOCK acquired (38.7%), 23626 to go."), "{due}");
    // The route-quote pointer still sits with the amount, before the plan's progress.
    let quoted = with_route_quote_pointer("DCA TRANCHE DUE (4 of 8)", due, Some(&RouteQuotes::default()));
    assert!(quoted.find("Read-only route quotes").unwrap() < quoted.find("Plan \"december\"").unwrap());
}

#[test]
fn test_without_the_settings_every_output_is_what_it_was() {
    let c = cfg("");
    let states = [
        (PlanFills::default(), guards(0.009)),
        (fills(3, 150.0, 14940.0), guards(0.0001)),
        (fills(7, 390.0, 38000.0), guards(0.01)),
        (fills(8, 400.0, 38000.0), guards(0.01)),
        (fills(3, 150.0, 14940.0), PlanGuards { wallet_usdc: 20.0, ..guards(0.009) }),
    ];
    for (f, g) in states {
        let ps = status(&c, &f, &g);
        let plan = plan_as_json(&ps);
        for key in ["target_nock", "target_remaining_nock", "target_progress_pct", "completed_by", "dip_rule", "next_buy"] {
            assert!(plan.get(key).is_none(), "{key} is absent without its setting");
        }
        assert_eq!(plan_rules_text::plan_rule_lines(&plan), "");
        let (_, details) = plan_advice(&ps, g.spot_price);
        assert!(!details.contains("target") && !details.contains("dip"), "{details}");
        // A price that cannot be read changes nothing for such a plan.
        assert_eq!(decide(&c, &f, &PlanGuards { spot_price: f64::NAN, ..g }), decide(&c, &f, &g));
    }
    // An odd split keeps the rounding it had: a third of $100 is $33.33.
    let mut odd = cfg("");
    (odd.budget_usdc, odd.tranches) = (100.0, 3);
    assert_eq!(due(&odd, &PlanFills::default(), &guards(0.01)).0, 100.0 / 3.0);
    // And an older snapshot, without the fields, still parses.
    let ps = status(&c, &PlanFills::default(), &guards(0.01));
    assert_eq!(serde_json::from_value::<AccumulationPlanStatus>(plan_as_json(&ps)).unwrap(), ps);
}

// ---------------- Quotes, pushes and the state hash ----------------

fn metrics(spot: f64, c: &AccumulationPlanConfig, f: PlanFills) -> DerivedMetrics {
    metrics_with_floor(spot, c, f, 0.0)
}

fn metrics_with_floor(spot: f64, c: &AccumulationPlanConfig, f: PlanFills, floor: f64) -> DerivedMetrics {
    let balance = |sym: &str, addr: &str, amount: &str| WalletBalance {
        wallet_address: "0x00000000000000000000000000000000000000aa".to_string(),
        token_symbol: sym.to_string(),
        token_address: addr.to_string(),
        amount: amount.to_string(),
        amount_usd: "0".to_string(),
        updated_at: "now".to_string(),
    };
    let raw = RawOnChainData {
        spot_price_nock_usd: spot,
        live_eth_price_usd: 3000.0,
        wallet_eth: Some(0.01),
        wallet_weth: Some(0.0),
        wallet_balances: vec![balance("NOCK", NOCK_BASE, "50000"), balance("USDC", USDC_BASE, "2000")],
        ..Default::default()
    };
    let profile: OperatorProfile = serde_yaml::from_str(&format!("treasury_floor_nock: {floor}\n")).unwrap();
    let ctx = PlanContext { cfg: Some(c.clone()), fills: f, ledger_unavailable: false, now: t(START) + chrono::Duration::days(2) };
    compute_derived_metrics_with_plan(
        &raw, 0.0, &profile, StructuralChannels::default(), &[], &LedgerAggregate::default(), &MarketRegime::default(), &ctx,
    )
}

fn pushed(prev: &DerivedMetrics, next: &DerivedMetrics) -> Option<String> {
    cycle_notification(
        Some(&prev.global_status.shot_advice_action),
        &next.global_status.shot_advice_action,
        &next.global_status.shot_advice_details,
        prev.accumulation_plan.as_ref(),
        next.accumulation_plan.as_ref(),
        None,
        None,
    )
}

#[test]
fn test_a_step_crossed_back_and_forth_moves_the_amount_and_pushes_nothing() {
    let c = full();
    let f = fills(3, 150.0, 14940.0);
    let mut prev = metrics(0.0096, &c, f);
    assert_eq!(prev.accumulation_plan.as_ref().unwrap().tranche_usdc, "50.00");
    for (spot, usdc) in [(0.0095, "75.00"), (0.0096, "50.00"), (0.0090, "100.00"), (0.0095, "75.00"), (0.0101, "50.00")] {
        let next = metrics(spot, &c, f);
        let ps = next.accumulation_plan.as_ref().unwrap();
        assert_eq!(ps.tranche_usdc, usdc);
        assert_eq!(next.global_status.shot_advice_action, "DCA TRANCHE DUE (4 of 8)");
        assert!(next.global_status.shot_advice_details.contains(&format!("Buy ${usdc} of NOCK")));
        assert_eq!(pushed(&prev, &next), None, "at {spot}");
        // The quotes ask for the amount advised, enlarged or not.
        let (quoted, raw) = tranche_to_quote(true, Some(ps)).unwrap();
        assert_eq!((quoted.as_str(), raw as f64 / 1e6), (usdc, usdc.parse::<f64>().unwrap()));
        prev = next;
    }
    // The last buy follows spot by cents, under one title too.
    let nearly = fills(7, 350.0, 35000.0);
    let (a, b) = (metrics(0.0100, &c, nearly), metrics(0.0101, &c, nearly));
    assert_ne!(a.accumulation_plan.as_ref().unwrap().tranche_usdc, b.accumulation_plan.as_ref().unwrap().tranche_usdc);
    assert_eq!(pushed(&a, &b), None);
}

#[test]
fn test_reaching_the_target_is_pushed_once_and_says_what_ended_the_plan() {
    let c = full();
    let open = metrics(0.0095, &c, fills(5, 300.0, 33000.0));
    let done = metrics(0.0095, &c, fills(6, 352.0, 38540.0));
    let text = pushed(&open, &done).expect("the plan completing is news");
    assert!(text.contains("The NOCK target is reached: 38540 of 38566 NOCK acquired. What is left is worth less than $1"), "{text}");
    assert!(text.contains("until you raise its target_nock or configure a new plan"), "{text}");
    // No price brings it back, so it is never announced twice.
    for spot in [0.002, 0.0095, 0.05] {
        assert_eq!(plan_completion_note(done.accumulation_plan.as_ref(), metrics(spot, &c, fills(6, 352.0, 38540.0)).accumulation_plan.as_ref()), None);
    }
    let spent = metrics(0.0120, &c, fills(8, 400.0, 36000.0));
    let text = pushed(&open, &spent).unwrap();
    assert!(text.contains("The budget is spent before the NOCK target was reached: 36000 of 38566 NOCK acquired."), "{text}");
    assert!(text.contains("until you extend its budget_usdc"), "{text}");

    // Under the floor the completed plan says the same, and what makes it run again.
    let below = metrics_with_floor(0.0095, &c, fills(6, 352.0, 38540.0), 100000.0).global_status.shot_advice_details;
    assert!(below.contains("is complete. The NOCK target is reached") && below.contains("raise its target_nock or add a new plan"), "{below}");
    // Detection says why it stopped looking.
    let gate = |f: PlanFills| match detection_gate(&c, &f, false, t(START)) {
        DetectionGate::Skip { reason, list_known: true } => reason,
        other => panic!("{other:?}"),
    };
    assert!(gate(fills(6, 352.0, 38540.0)).starts_with("the plan's NOCK target is reached"));
    assert!(gate(fills(8, 400.0, 36000.0)).starts_with("the plan's budget is spent"));
    assert_eq!(detection_gate(&c, &fills(3, 150.0, 14940.0), false, t(START)), DetectionGate::Run);
}

#[test]
fn test_the_state_hash_follows_the_amount_and_the_published_fields_are_in_the_spec() {
    let c = full();
    let f = fills(3, 150.0, 14940.0);
    let hash = |m: DerivedMetrics| {
        let (data, _) = cycle_snapshot_data(RawOnChainData::default(), m, None, "now");
        compute_state_hash(&data)
    };
    let same = hash(metrics(0.0095, &c, f));
    assert_eq!(hash(metrics(0.0095, &c, f)), same, "nothing moved: no new row");
    assert_ne!(hash(metrics(0.0096, &c, f)), same, "another amount is another state");

    let spec: serde_yaml::Value = serde_yaml::from_str(include_str!("../../specs/core/snapshot.yaml")).unwrap();
    let schemas = &spec["components"]["schemas"];
    for (_, ps) in golden_statuses() {
        let plan = plan_as_json(&ps);
        for key in plan.as_object().unwrap().keys() {
            assert!(schemas["AccumulationPlanStatus"]["properties"][key.as_str()].is_mapping(), "{key} is in the spec");
        }
        for key in plan["dip_rule"].as_object().unwrap().keys() {
            assert!(schemas["DipRuleStatus"]["properties"][key.as_str()].is_mapping(), "dip_rule.{key} is in the spec");
        }
        for key in plan["dip_rule"]["steps"][0].as_object().unwrap().keys() {
            assert!(schemas["DipRuleStatus"]["properties"]["steps"]["items"]["properties"][key.as_str()].is_mapping());
        }
    }
}
