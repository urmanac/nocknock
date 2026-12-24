/**
 * Accumulation plan display helpers (snapshot 2.1.0, issue #79).
 *
 * Pure functions only: everything shown comes from the worker's snapshot, which in
 * turn derives plan progress from receipt-verified buys. Nothing here invents a
 * number — a missing value renders as an em dash.
 */
import type { AccumulationPlanStatus, LpRebuild, LpSuggestion } from './types/snapshot';

/** "78.20 USDC + 8,730 NOCK" — legs with a zero amount are left out (single-sided ranges). */
export function suggestionLegs(
  sg: Pick<LpSuggestion, 'amount0' | 'token0_symbol' | 'amount1' | 'token1_symbol'>,
): string {
  const fmt = (amount: string) => {
    const decimals = amount.includes('.') ? amount.split('.')[1].length : 0;
    return parseFloat(amount).toLocaleString('en-US', {
      minimumFractionDigits: decimals,
      maximumFractionDigits: decimals,
    });
  };
  return [
    [sg.amount0, sg.token0_symbol],
    [sg.amount1, sg.token1_symbol],
  ]
    .filter(([amount]) => parseFloat(amount) > 0)
    .map(([amount, symbol]) => `${fmt(amount)} ${symbol}`)
    .join(' + ');
}

/**
 * Button text for a suggestion's link, taken from where the link really goes. The
 * button used to read "Open in Uniswap" for every suggestion, including the Aerodrome
 * one whose link is the pool on a block explorer. "Uniswap" alone was also ambiguous
 * here: the position link opens the Uniswap web app, not the Uniswap wallet app.
 */
export function suggestionLinkLabel(url: string): string {
  let host = '';
  try {
    host = new URL(url).hostname.toLowerCase();
  } catch {
    return 'OPEN LINK ↗';
  }
  if (host === 'app.uniswap.org') return 'OPEN POSITION IN UNISWAP WEB APP ↗';
  if (host === 'app.aero.xyz') return 'OPEN DEPOSIT ON AERO.XYZ ↗';
  if (host === 'basescan.org') return 'VIEW POOL ON BASESCAN ↗';
  return `OPEN ${host.toUpperCase()} ↗`;
}

export const PLAN_STATUS_LABEL: Record<AccumulationPlanStatus['status'], string> = {
  pending: 'PENDING',
  tranche_due: 'TRANCHE DUE',
  waiting: 'ON SCHEDULE',
  paused: 'PAUSED',
  blocked: 'BLOCKED',
  complete: 'COMPLETE',
  invalid: 'INVALID CONFIG',
};

export const PLAN_STATUS_COLOR: Record<AccumulationPlanStatus['status'], string> = {
  pending: '#8b949e',
  tranche_due: '#38bdf8',
  waiting: '#10b981',
  paused: '#f59e0b',
  blocked: '#f59e0b',
  complete: '#10b981',
  invalid: '#ef4444',
};

/**
 * Share of the plan budget already spent, 0–100. Null when the worker could not read the
 * ledger this cycle (issue #130): the progress is unknown, not zero.
 */
export function planProgressPct(
  plan: Pick<AccumulationPlanStatus, 'spent_usdc' | 'budget_usdc' | 'progress_unknown'>,
): number | null {
  if (plan.progress_unknown) return null;
  const spent = parseFloat(plan.spent_usdc);
  const budget = parseFloat(plan.budget_usdc);
  if (!(budget > 0) || !Number.isFinite(spent)) return 0;
  return Math.min(100, Math.max(0, (spent / budget) * 100));
}

/** "in 14h 05m" / "in 3d 2h" / "now" — null when there is no due time. */
export function timeUntil(iso: string | null | undefined, now: Date = new Date()): string | null {
  if (!iso) return null;
  const due = new Date(iso).getTime();
  if (Number.isNaN(due)) return null;
  const mins = Math.round((due - now.getTime()) / 60000);
  if (mins <= 0) return 'now';
  const d = Math.floor(mins / 1440);
  const h = Math.floor((mins % 1440) / 60);
  const m = mins % 60;
  if (d > 0) return `in ${d}d ${h}h`;
  if (h > 0) return `in ${h}h ${String(m).padStart(2, '0')}m`;
  return `in ${m}m`;
}

/**
 * DCA vs "bought it all at the first fill": NOCK the plan is on pace to acquire for the
 * whole budget at its average cost, minus the lump-sum counterfactual. Positive means
 * averaging is ahead. Null until there is at least one fill.
 */
export function dcaVsLumpSumNock(
  plan: Pick<AccumulationPlanStatus, 'avg_price_usd' | 'lump_sum_nock' | 'budget_usdc'>,
): number | null {
  if (!plan.avg_price_usd || !plan.lump_sum_nock) return null;
  const avg = parseFloat(plan.avg_price_usd);
  const lump = parseFloat(plan.lump_sum_nock);
  const budget = parseFloat(plan.budget_usdc);
  if (!(avg > 0) || !Number.isFinite(lump) || !(budget > 0)) return null;
  return budget / avg - lump;
}

const wholeNock = (v: string): string => {
  const n = parseFloat(v);
  return Number.isFinite(n) ? n.toLocaleString('en-US', { maximumFractionDigits: 0 }) : v;
};

/**
 * "12,345 of 38,566 NOCK (32.0%) · 26,221 to go", from the worker's own figures (#228).
 * Null without a target.
 */
export function targetProgress(
  plan: Pick<
    AccumulationPlanStatus,
    'target_nock' | 'target_remaining_nock' | 'target_progress_pct' | 'acquired_nock' | 'progress_unknown'
  >,
): string | null {
  if (!plan.target_nock) return null;
  if (plan.progress_unknown) return `unknown of ${wholeNock(plan.target_nock)} NOCK`;
  return `${wholeNock(plan.acquired_nock)} of ${wholeNock(plan.target_nock)} NOCK (${plan.target_progress_pct ?? '—'}%) · ${wholeNock(plan.target_remaining_nock ?? '—')} to go`;
}

/**
 * NOCK acquired so far, less what the same dollars would have bought at the first fill's
 * price. For a plan with a NOCK target (#228), which can stop with budget unspent: "on pace
 * for the whole budget" would describe buys it never makes.
 */
export function spentVsFirstPriceNock(
  plan: Pick<AccumulationPlanStatus, 'acquired_nock' | 'spent_usdc' | 'lump_sum_nock' | 'budget_usdc'>,
): number | null {
  if (!plan.lump_sum_nock) return null;
  const [acquired, spent, lump, budget] = [plan.acquired_nock, plan.spent_usdc, plan.lump_sum_nock, plan.budget_usdc].map(
    parseFloat,
  );
  if (![acquired, spent, lump].every(Number.isFinite) || !(budget > 0)) return null;
  return acquired - (spent / budget) * lump;
}

/** The step of the dip rule that applies now, when it makes a buy larger (#228). */
export function dipStepNow(plan: Pick<AccumulationPlanStatus, 'dip_rule'>) {
  const dip = plan.dip_rule;
  if (!dip || dip.multiple === '1') return null;
  return dip.steps.find((s) => s.below_pct === dip.reached_below_pct) ?? null;
}

/** What ended a complete plan (#228), or null for a plan without a target. */
export function planEndedText(
  plan: Pick<
    AccumulationPlanStatus,
    'completed_by' | 'target_nock' | 'acquired_nock' | 'target_remaining_nock' | 'remaining_usdc'
  >,
): string | null {
  if (!plan.completed_by || !plan.target_nock) return null;
  const of = `${wholeNock(plan.acquired_nock)} of ${wholeNock(plan.target_nock)} NOCK acquired`;
  if (plan.completed_by === 'budget') return `The budget is spent before the NOCK target was reached: ${of}.`;
  const short = parseFloat(plan.target_remaining_nock ?? '') > 0;
  return `The NOCK target is reached: ${of}.${
    short ? " What is left is worth less than $1 at the plan's average cost, so it counts as reached." : ''
  }${parseFloat(plan.remaining_usdc) > 0 ? ` $${plan.remaining_usdc} of the budget was not needed.` : ''}`;
}

/** True when the standing LP-rebuild bias should be shown. */
export function lpRebuildActive(lp: LpRebuild | null | undefined): boolean {
  return lp?.status === 'under_target';
}

/** 32-byte hex transaction hash, with or without 0x. */
export function isTxHash(s: string): boolean {
  return /^(0x)?[0-9a-fA-F]{64}$/.test(s.trim());
}
