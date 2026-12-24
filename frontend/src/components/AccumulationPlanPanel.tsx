/**
 * Accumulation Plan panel (v0.5.0, issue #79).
 *
 * Shows the dollar-cost-averaging plan the worker is pacing, the standing LP-rebuild
 * bias, the swaps the worker found on-chain and offers for confirmation (v0.6.0,
 * issue #118), and a field to record a buy by transaction hash, which does not depend
 * on swap detection (it still needs a plan, an RPC key and a readable receipt). A
 * complete plan shows no field (#193): no buy is left to record.
 * The worker verifies the receipt on-chain before anything counts; this panel never
 * marks a tranche done on its own.
 */
import { useState } from 'react';
import { api } from '../api/client';
import type { AccumulationPlanStatus, LpRebuild } from '../types/snapshot';
import { LpRebuildSteps } from './LpRebuildSteps';
import { BelowBottomCard } from './BelowBottomCard';
import { doubleLabel, type BelowBottom } from '../belowBottom';
import { FillOffers } from './FillOffers';
import { PlanFills } from './PlanFills';
import { RouteQuotes } from './RouteQuotes';
import { refreshWithin, trancheDueHint } from '../fillOffers';
import {
  PLAN_STATUS_COLOR,
  PLAN_STATUS_LABEL,
  dcaVsLumpSumNock,
  dipStepNow,
  isTxHash,
  lpRebuildActive,
  planEndedText,
  planProgressPct,
  spentVsFirstPriceNock,
  targetProgress,
  timeUntil,
} from '../accumulation';

const label = { fontSize: '0.7rem', letterSpacing: 2, color: '#8b949e', marginBottom: 6 } as const;
const big = { fontSize: '1.4rem', fontWeight: 700 } as const;
const small = { fontSize: '0.7rem', color: '#8b949e', marginTop: 6, lineHeight: 1.6 } as const;

export function AccumulationPlanPanel({
  plan,
  lpRebuild,
  belowBottom,
  onRecorded,
}: {
  plan?: AccumulationPlanStatus | null;
  lpRebuild?: LpRebuild;
  /** Below the ladder bottom (2.15.0, #198); absent without the setting or from an older worker. */
  belowBottom?: BelowBottom | null;
  onRecorded?: () => void;
}) {
  const [txHash, setTxHash] = useState('');
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);

  const record = async () => {
    const hash = txHash.trim();
    if (!isTxHash(hash)) {
      setMessage({ ok: false, text: 'That is not a 32-byte transaction hash.' });
      return;
    }
    setBusy(true);
    setMessage(null);
    try {
      const res = await api.recordAccumulation(hash);
      setMessage({
        ok: true,
        text: res.duplicate
          ? 'Already recorded: this transaction is in the ledger.'
          : `Verified on-chain: $${res.usdc_spent} USDC bought ${Number(res.nock_received).toLocaleString(undefined, { maximumFractionDigits: 2 })} NOCK at $${Number(res.effective_price_usd).toFixed(6)}.`,
      });
      setTxHash('');
      // Refresh the worker so the plan advances, then the dashboard. A failed refresh
      // is not a failed recording: the next scheduled cycle picks it up.
      await refreshWithin(() => api.ingestNow());
      onRecorded?.();
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : 'Recording failed.' });
    } finally {
      setBusy(false);
    }
  };

  // The double's "×2 of the usual" / "×1.3: limited by USDC", when it sized this suggestion.
  const multiple = doubleLabel(belowBottom);
  const lpNote = lpRebuildActive(lpRebuild) && lpRebuild && (
    <div
      style={{
        border: '1px solid #30363d',
        borderLeft: '3px solid #38bdf8',
        borderRadius: 6,
        padding: '10px 14px',
        marginBottom: 14,
        fontSize: '0.8rem',
        color: '#c9d1d9',
        lineHeight: 1.6,
      }}
    >
      <strong style={{ color: '#38bdf8', letterSpacing: 1 }}>REBUILD LP TRANCHES</strong>
      {multiple && (
        <strong data-testid="lp-multiple" style={{ color: '#f59e0b' }}>
          {' '}
          · {multiple}
        </strong>
      )}{' '}
      · NOCK LP holds ${lpRebuild.actual_usd}{' '}
      against a ${lpRebuild.target_usd} target ({(lpRebuild.target_weight_bps / 100).toFixed(0)}% of portfolio), $
      {lpRebuild.gap_usd} short. Re-establishing ranges from NOCK and USDC already held is a reposition, not a purchase:
      the stable total is unchanged, only its location moves.
      <LpRebuildSteps lp={lpRebuild} />
    </div>
  );

  if (!plan) {
    return (
      <div>
        <BelowBottomCard belowBottom={belowBottom} />
        {lpNote}
        <div style={{ fontSize: '0.8rem', color: '#8b949e', lineHeight: 1.6 }}>
          No accumulation plan is configured. Add an <code>accumulation_plan</code> section to the worker's config.yaml
          (budget, tranches, interval, with your own numbers) to have NOCK buys paced; NockNock does not size buys without one.
        </div>
      </div>
    );
  }

  const color = PLAN_STATUS_COLOR[plan.status] ?? '#8b949e';
  const pct = planProgressPct(plan);
  const due = timeUntil(plan.next_due_at);
  // A plan with a NOCK target can stop with budget unspent (#228), so it is compared on
  // what it spent, not on the whole budget.
  const vsLump = plan.target_nock ? spentVsFirstPriceNock(plan) : dcaVsLumpSumNock(plan);
  const target = targetProgress(plan);
  const targetPct = parseFloat(plan.target_progress_pct ?? '');
  const ended = planEndedText(plan);
  const dip = plan.dip_rule;
  const dipNow = dipStepNow(plan);
  const acquired = parseFloat(plan.acquired_nock);
  // The ledger was not read this cycle (issue #130): progress is unknown, never zero.
  const unknown = plan.progress_unknown === true;
  const canRecord = plan.status !== 'invalid';
  // A complete plan has no buy left to count, so it asks for nothing typed (#193). The
  // recorded buys stay listed, and the record endpoint itself is unchanged.
  const canType = canRecord && plan.status !== 'complete';
  // What to say around "Buy $X" follows the detection state (v0.6.0, issue #118).
  const dueHint = trancheDueHint(plan.fill_detection);

  return (
    <div>
      <BelowBottomCard belowBottom={belowBottom} />
      {lpNote}
      <div style={{ display: 'flex', gap: 24, flexWrap: 'wrap', marginBottom: 14 }}>
        <div style={{ flex: 1, minWidth: 200 }}>
          <div style={label}>
            PLAN “{plan.plan_id}”
            {plan.venue ? ` · YOUR VENUE LABEL: ${plan.venue.toUpperCase()}` : ''}
          </div>
          <div style={{ ...big, color }}>{PLAN_STATUS_LABEL[plan.status] ?? plan.status}</div>
          <div style={small}>
            {plan.status === 'tranche_due' && (
              <>
                {dueHint.offerFirst && (
                  <>
                    <strong data-testid="offer-first" style={{ color: '#38bdf8' }}>
                      {dueHint.offerFirst}
                    </strong>{' '}
                  </>
                )}
                Buy <strong style={{ color: '#f0f6fc' }}>${plan.tranche_usdc}</strong> of NOCK (tranche {plan.tranche_index} of{' '}
                {plan.tranches_total}).{' '}
                {dipNow && (
                  <span data-testid="dip-reason" style={{ color: '#38bdf8' }}>
                    {parseFloat(plan.tranche_usdc) > parseFloat(plan.nominal_tranche_usdc)
                      ? 'Larger than the nominal buy'
                      : 'Why this size'}
                    : spot ${dip?.spot_price_usd} is at or below ${dipNow.price_usd}, {dipNow.below_pct}% under your $
                    {dip?.reference_price_usd} reference, so your dip rule asks for {dipNow.multiple} times the nominal $
                    {plan.nominal_tranche_usdc}: ${dipNow.asks_usdc}.{' '}
                  </span>
                )}
                {dueHint.afterBuying}
              </>
            )}
            {plan.status === 'waiting' && (
              <>
                Tranche {plan.tranche_index} of {plan.tranches_total} (${plan.next_buy?.usdc ?? plan.nominal_tranche_usdc}
                {plan.next_buy?.note ? `; ${plan.next_buy.note}` : ''}) is due {due ?? '—'}.
              </>
            )}
            {plan.status === 'pending' && <>Starts {due ?? '—'}.</>}
            {plan.status === 'complete' && (
              <>
                All {plan.fills} buys verified{ended ? `. ${ended}` : '; the budget is deployed.'}
              </>
            )}
            {(plan.status === 'paused' || plan.status === 'blocked' || plan.status === 'invalid') &&
              (plan.binding_constraint ?? '—')}
          </div>
          {plan.status === 'tranche_due' && plan.binding_constraint && (
            <div style={{ ...small, color: '#f59e0b' }}>
              {dipNow ? `Sized below that $${dipNow.asks_usdc}` : `Sized below the nominal $${plan.nominal_tranche_usdc}`}:{' '}
              {plan.binding_constraint}.
            </div>
          )}
        </div>

        <div style={{ flex: 1, minWidth: 200 }}>
          <div style={label}>BUDGET DEPLOYED</div>
          <div style={{ ...big, color: '#f0f6fc' }}>
            {unknown ? 'unknown' : `$${plan.spent_usdc}`}{' '}
            <span style={{ fontSize: '0.85rem', color: '#8b949e' }}>of ${plan.budget_usdc}</span>
          </div>
          <div
            style={{
              background: '#0d1117',
              borderRadius: 999,
              height: 10,
              border: '1px solid #30363d',
              overflow: 'hidden',
              marginTop: 6,
            }}
          >
            {pct !== null && <div style={{ width: `${pct}%`, background: color, height: '100%', borderRadius: 999 }} />}
          </div>
          <div style={small}>
            {unknown
              ? 'Verified buys and the remainder are unknown: the ledger was not read this cycle.'
              : `${plan.fills} verified buy${plan.fills === 1 ? '' : 's'} · $${plan.remaining_usdc} remaining`}
          </div>
          {plan.cash_reserve_usdc && (
            <div style={{ ...small, color: '#2ecc71', letterSpacing: 1 }}>
              ✓ ${plan.cash_reserve_usdc} CASH RESERVE PROTECTED — the plan never draws below it
            </div>
          )}
        </div>

        <div style={{ flex: 1, minWidth: 200 }}>
          <div style={label}>AVERAGE COST</div>
          <div style={{ ...big, color: '#f0f6fc' }}>
            {unknown ? 'unknown' : plan.avg_price_usd ? `$${parseFloat(plan.avg_price_usd).toFixed(5)}` : '—'}
          </div>
          <div style={small}>
            {unknown
              ? 'NOCK acquired is unknown this cycle'
              : acquired > 0
                ? `${acquired.toLocaleString(undefined, { maximumFractionDigits: 0 })} NOCK acquired`
                : 'No verified buys yet'}
            {vsLump !== null && (
              <>
                <br />
                {plan.target_nock ? 'So far' : 'On pace for'}{' '}
                <strong style={{ color: vsLump >= 0 ? '#10b981' : '#f59e0b' }}>
                  {vsLump >= 0 ? '+' : '−'}
                  {Math.abs(vsLump).toLocaleString(undefined, { maximumFractionDigits: 0 })} NOCK
                </strong>{' '}
                vs {plan.target_nock ? 'spending the same dollars' : 'buying the whole budget'} at the first fill's price.
              </>
            )}
          </div>
        </div>
      </div>

      {/* The NOCK target and the dip rule (#228): drawn only when the operator set them. */}
      {target && (
        <div data-testid="plan-target" style={{ marginBottom: 14 }}>
          <div style={label}>NOCK TARGET</div>
          <div
            style={{ background: '#0d1117', borderRadius: 999, height: 10, border: '1px solid #30363d', overflow: 'hidden' }}
          >
            {Number.isFinite(targetPct) && (
              <div style={{ width: `${Math.min(100, targetPct)}%`, background: color, height: '100%', borderRadius: 999 }} />
            )}
          </div>
          <div style={small}>{target}. The plan ends here or when the budget is spent, whichever is first.</div>
        </div>
      )}
      {dip && (
        <div data-testid="plan-dip-rule" style={{ marginBottom: 14 }}>
          <div style={label}>DIP RULE · FROM YOUR ${dip.reference_price_usd} REFERENCE</div>
          <div style={{ ...small, marginTop: 0 }}>
            {dip.steps.map((s) => {
              const now = plan.status !== 'complete' && s.below_pct === dip.reached_below_pct;
              return (
                <div key={s.below_pct} style={{ color: now ? '#38bdf8' : '#8b949e' }}>
                  At or below ${s.price_usd} ({s.below_pct}% under): asks for {s.multiple} times nominal, ${s.asks_usdc}
                  {now ? ' · APPLIES NOW' : ''}
                </div>
              );
            })}
            {plan.status !== 'complete' &&
              (dip.spot_price_usd
                ? !dip.reached_below_pct && `Spot $${dip.spot_price_usd} is above every step: the rule does not enlarge the buy.`
                : 'The spot price could not be read, so no step applies.')}
          </div>
        </div>
      )}

      {/* Read-only quotes for the due tranche on Aero and on Uniswap (v0.7.0, issue #115). */}
      {plan.status === 'tranche_due' && (
        <RouteQuotes quotes={plan.route_quotes} trancheUsdc={plan.tranche_usdc} onChanged={onRecorded} />
      )}

      {/* Detected swaps: offered, never counted until confirmed (v0.6.0, issue #118). */}
      {canRecord && <FillOffers detection={plan.fill_detection} onChanged={onRecorded} />}

      {plan.status === 'complete' && (
        <div data-testid="plan-nothing-to-record" style={small}>
          The plan is complete: there is no buy left to record.
        </div>
      )}
      {canType && (
        <div style={{ ...label, marginBottom: 4 }}>RECORD A BUY BY TRANSACTION HASH · WORKS WITHOUT SWAP DETECTION</div>
      )}
      {canType && (
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
          <input
            aria-label="Transaction hash of a NOCK purchase"
            value={txHash}
            onChange={(e) => setTxHash(e.target.value)}
            placeholder="0x… transaction hash of your USDC→NOCK swap"
            spellCheck={false}
            style={{
              flex: 1,
              minWidth: 260,
              background: '#0d1117',
              border: '1px solid #30363d',
              borderRadius: 6,
              color: '#f0f6fc',
              padding: '8px 10px',
              fontFamily: 'monospace',
              fontSize: '0.8rem',
            }}
          />
          <button
            onClick={record}
            disabled={busy || txHash.trim() === ''}
            style={{
              background: busy || txHash.trim() === '' ? '#21262d' : '#1f6feb',
              color: '#f0f6fc',
              border: '1px solid #30363d',
              borderRadius: 6,
              padding: '8px 14px',
              fontSize: '0.8rem',
              letterSpacing: 1,
              cursor: busy || txHash.trim() === '' ? 'default' : 'pointer',
            }}
          >
            {busy ? 'VERIFYING…' : 'RECORD BUY'}
          </button>
        </div>
      )}
      {message && (
        <div role="status" style={{ ...small, color: message.ok ? '#10b981' : '#f59e0b' }}>
          {message.text}
        </div>
      )}
      {canRecord && <PlanFills planId={plan.plan_id} refreshKey={`${plan.fills}:${plan.last_fill_at ?? ''}`} />}
      <div style={{ ...small, color: '#484f58' }}>
        The plan paces buys; it never executes them. Progress counts only swaps the worker has verified on-chain as
        USDC leaving and NOCK entering the sovereign wallet. A swap NockNock finds on its own is offered, not counted:
        it counts once you confirm it, and confirming verifies its receipt again. Missed windows do not stack.
      </div>
    </div>
  );
}
