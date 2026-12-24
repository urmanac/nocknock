/**
 * The plan panel with a NOCK target and a dip rule (#228), on the plan statuses the
 * worker's own code produced (ingestion-worker/testdata/plan_rules/golden_plan_rules.json).
 */
import { readFileSync } from 'node:fs';
import { describe, it, expect } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { spentVsFirstPriceNock, targetProgress } from '../accumulation';
import type { AccumulationPlanStatus } from '../types/snapshot';
import { AccumulationPlanPanel } from './AccumulationPlanPanel';

const golden: Record<string, { plan: AccumulationPlanStatus }> = JSON.parse(
  readFileSync(
    new URL('../../../ingestion-worker/testdata/plan_rules/golden_plan_rules.json', import.meta.url),
    'utf8',
  ),
);
const text = (plan: AccumulationPlanStatus) =>
  renderToStaticMarkup(<AccumulationPlanPanel plan={plan} />)
    .replace(/<[^>]+>/g, '')
    .replace(/&#x27;/g, "'")
    .replace(/&amp;/g, '&');

describe('#228: a NOCK target and larger buys on a dip', () => {
  it('says why today\'s buy is larger, and shows progress to the target', () => {
    const t = text(golden.due_on_a_dip.plan);
    expect(t).toContain('Buy $75.00 of NOCK (tranche 4 of 8).');
    expect(t).toContain(
      'Larger than the nominal buy: spot $0.0094 is at or below $0.009538, 5% under your $0.01004 reference, so your dip rule asks for 1.5 times the nominal $50.00: $75.00.',
    );
    expect(t).toContain('14,940 of 38,566 NOCK (38.7%) · 23,626 to go');
    expect(t).not.toContain('Sized below');
  });

  it('lists the price each step starts at, and marks the one that applies', () => {
    const t = text(golden.due_on_a_dip.plan);
    expect(t).toContain('DIP RULE · FROM YOUR $0.01004 REFERENCE');
    expect(t).toContain('At or below $0.009538 (5% under): asks for 1.5 times nominal, $75.00 · APPLIES NOW');
    expect(t).toContain('At or below $0.009036 (10% under): asks for 2 times nominal, $100.00');
    expect(t.match(/APPLIES NOW/g)).toHaveLength(1);
    const waiting = text(golden.waiting.plan);
    expect(waiting).toContain('($50.00; more on a dip, by your dip rule, up to $100.00) is due');
    expect(waiting).toContain('Spot $0.0105 is above every step: the rule does not enlarge the buy.');
    expect(waiting).not.toContain('APPLIES NOW');
  });

  it('never states a buy larger than what is left can make it', () => {
    const next = text(golden.waiting_for_the_last_buy.plan);
    expect(next).toContain(
      "Tranche 9 of 9 ($1.20; at this cycle's price, what buys the last 120 NOCK of the target) is due",
    );
    expect(next).not.toContain('$50.00');
    // The last buy: $35.80 is due, and no line beside it calls a buy the nominal $50.00.
    const last = text(golden.last_buy.plan);
    expect(last).toContain('Buy $35.80 of NOCK');
    expect(last).toContain('Spot $0.01004 is above every step: the rule does not enlarge the buy.');
    expect(last).not.toContain('a buy is the nominal');
    // A plan without the settings has no next_buy and reads as it did.
    const plan = { ...golden.waiting.plan };
    delete plan.next_buy;
    delete plan.dip_rule;
    delete plan.target_nock;
    expect(text(plan)).toContain('Tranche 4 of 8 ($50.00) is due');
  });

  it('measures a shrunk dip buy against what the rule asked for', () => {
    const t = text(golden.due_on_a_dip_shrunk.plan);
    expect(t).toContain('Buy $60.00 of NOCK');
    expect(t).toContain('Sized below that $100.00: stable balance');
    expect(t).not.toContain('Sized below the nominal');
    const under = text({ ...golden.due_on_a_dip_shrunk.plan, tranche_usdc: '30.00' });
    expect(under).toContain('Why this size: spot');
    expect(under).not.toContain('Larger than the nominal buy');
    expect(text(golden.last_buy.plan)).toContain('Sized below the nominal $50.00: only 3566 NOCK are left');
  });

  it('says which one ended the plan', () => {
    const target = text(golden.complete_at_target.plan);
    expect(target).toContain('All 6 buys verified. The NOCK target is reached: 38,500 of 38,566 NOCK acquired.');
    expect(target).toContain('worth less than $1');
    expect(target).toContain('$51.50 of the budget was not needed.');
    expect(target).not.toContain('the budget is deployed');
    expect(target).not.toContain('APPLIES NOW');
    const budget = text(golden.complete_at_budget.plan);
    expect(budget).toContain('The budget is spent before the NOCK target was reached: 35,000 of 38,566 NOCK acquired.');
  });

  it('shows no figure for a cycle that could not read the ledger, or a price that could not be read', () => {
    const t = text(golden.ledger_unread.plan);
    expect(t).toContain('unknown of 38,566 NOCK');
    expect(t).not.toContain('NaN');
    const plan = golden.due_on_a_dip.plan;
    const dip = { ...plan.dip_rule!, spot_price_usd: null, reached_below_pct: null, multiple: '1', asks_usdc: '50.00' };
    const noPrice = text({ ...plan, tranche_usdc: '50.00', dip_rule: dip });
    expect(noPrice).toContain('The spot price could not be read, so no step applies.');
    expect(noPrice).not.toContain('Larger than');
  });

  it('compares a target plan on what it spent, never on a budget it may not spend', () => {
    // 14,940 NOCK for $150; at the first fill's price $150 of the $400 buys 14,940.
    expect(Math.abs(spentVsFirstPriceNock(golden.due_on_a_dip.plan)!)).toBeLessThan(1);
    expect(text(golden.complete_at_target.plan)).toContain("vs spending the same dollars at the first fill's price");
    expect(text(golden.complete_at_target.plan)).not.toContain('On pace for');
  });

  it('draws nothing new for a plan without the settings', () => {
    const plan = { ...golden.due_on_a_dip_shrunk.plan, tranche_usdc: '40.00' };
    delete plan.target_nock;
    delete plan.dip_rule;
    expect(targetProgress(plan)).toBeNull();
    const t = text(plan);
    expect(t).not.toContain('NOCK TARGET');
    expect(t).not.toContain('DIP RULE');
    expect(t).toContain('Sized below the nominal $50.00: stable balance');
  });
});
