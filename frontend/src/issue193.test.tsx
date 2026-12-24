/**
 * Issue #193: the dashboard defects found on 2026-12-06, each on the snapshot the worker
 * stored that day (issue193.fixture.ts). The fourth, the closed-position lines, is fixed
 * in the worker (tests_closed_events.rs); here the page is checked against both shapes.
 */
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { ISSUE_193 as S } from './issue193.fixture';
import { QUIET_FIXTURE as Q } from './quietPositions.fixture';
import { EMPTY_POSITIONS_NOTE, emptyPositionLine, isEmptyPosition, splitPositions, trackedPositionsHeader } from './quietPositions';
import { positionRangeText } from './positions';
import { rangeSide } from './aeroCl';
import { eventsOf, topOfPage } from './events';
import { EmptyPositionsCard } from './components/EmptyPositions';
import { AccumulationPlanPanel } from './components/AccumulationPlanPanel';
import { LitePlanSection } from './components/LitePhoneCards';
import { EventAnchors } from './components/EventAnchors';
import { CHANNEL_CAPTION, CHANNEL_PANEL_TITLE, RSI_ROWS_LABEL, RSI_ROWS_TITLE } from './channelWording';

const text = (html: string) => html.replace(/<[^>]+>/g, '').replace(/&#x27;/g, "'").replace(/&amp;/g, '&');
const aero = S.positions[1];
const plan = S.derived_metrics.accumulation_plan;
const lp = S.derived_metrics.lp_rebuild;

describe('#193: the fixture', () => {
  it('is the snapshot the worker tests read, part for part', () => {
    const file = new URL('../../ingestion-worker/testdata/events/live_2026-12-06.json', import.meta.url);
    // A frontend-only checkout has no worker directory; the copy is then all there is.
    if (!existsSync(file)) return;
    const doc = JSON.parse(readFileSync(file, 'utf8'));
    expect(S.generated_at).toBe(doc.meta.generated_at);
    expect(S.positions).toEqual(doc.data.positions);
    expect(S.contract_fees).toEqual(doc.data.contract_fees);
    expect(S.closed_positions).toEqual(doc.data.closed_positions.map(({ evidence, ...rest }: any) => rest));
    for (const key of ['accumulation_plan', 'lp_rebuild', 'events']) {
      expect(S.derived_metrics[key], key).toEqual(doc.data.derived_metrics[key]);
    }
  });
});

describe('#193: the emptied Aero basic pool folds like every other empty position', () => {
  it('is the real one: full range, LP token balance 0, both amounts 0, $0.00', () => {
    expect(aero.protocol).toBe('aerodrome');
    expect(aero.full_range).toBe(true);
    expect(aero.liquidity_amount).toBe('0');
    expect([aero.amount0, aero.amount1, aero.amount_usd]).toEqual(['0.000000', '0.000000', '0.00']);
  });

  it('counts as empty, so it takes no card', () => {
    expect(isEmptyPosition(aero)).toBe(true);
    const { holding, empty } = splitPositions<any>(S.positions);
    expect(holding.map((h) => h.index)).toEqual([7, 8, 9]);
    expect(empty.map((e) => e.index)).toEqual([0, 1, 2, 3, 4, 5, 6]);
    expect(trackedPositionsHeader(S.positions)).toBe('TRACKED POSITIONS (3 holding, 7 empty)');
  });

  it('the fold names it as a pool with no range and no NFT number', () => {
    expect(emptyPositionLine(aero, positionRangeText(aero))).toBe('USDC/NOCK Aero · 0.3%: empty; full range');
    const html = renderToStaticMarkup(<EmptyPositionsCard positions={S.positions} />);
    expect(html.match(/data-testid="empty-position-row"/g)).toHaveLength(7);
    expect(text(html)).toContain('7 empty positions: still tracked, holding nothing');
    expect(text(html)).toContain('USDC/NOCK Aero · 0.3%: empty; full range');
    // The pool has no NFT: the note no longer says every one of them is an NFT.
    expect(EMPTY_POSITIONS_NOTE).toContain('Each NFT or pool is still tracked and can be refilled.');
  });

  it('a full-range pool that holds something, or was not read, is never called empty', () => {
    expect(isEmptyPosition(Q.positions[1])).toBe(false); // the same pool on 2026-12-05, holding $342
    expect(isEmptyPosition({ ...Q.positions[1], liquidity_amount: '0' })).toBe(false); // amounts still say it holds
    expect(isEmptyPosition({ ...aero, liquidity_amount: undefined })).toBe(false);
    expect(isEmptyPosition({ ...aero, liquidity_amount: '' })).toBe(false);
    expect(isEmptyPosition({ ...aero, amount0: 'not read' })).toBe(false);
    expect(isEmptyPosition({ ...aero, liquidity_amount: '1' })).toBe(false);
  });

  it('stays a card while its gauge still holds a reward, or the reward was not read', () => {
    const earned = { ...aero.collectible_reward, amount: '0.054048', usd: '0.02' };
    expect(isEmptyPosition({ ...aero, collectible_reward: earned })).toBe(false);
    expect(isEmptyPosition({ ...aero, collectible_reward: { ...aero.collectible_reward, status: 'not_read', amount: null, usd: null } })).toBe(false);
    expect(isEmptyPosition({ ...aero, collectible_reward: undefined, unclaimed_aero: '0.5' })).toBe(false);
    // An older snapshot with no reward fields at all: the balance decides.
    expect(isEmptyPosition({ ...aero, collectible_reward: undefined, unclaimed_aero: undefined })).toBe(true);
  });

  it('is still "full range" to the range helpers: it has no side to be on', () => {
    expect(rangeSide(aero)).toBe('full_range');
  });
});

describe('#193: a complete plan asks for nothing typed', () => {
  it('is the real plan: 5 of 5 buys verified, $0.00 remaining', () => {
    expect([plan.status, plan.fills, plan.tranches_total, plan.remaining_usdc]).toEqual(['complete', 5, 5, '0.00']);
  });

  it('shows no input and no RECORD BUY, and says why', () => {
    const html = renderToStaticMarkup(<AccumulationPlanPanel plan={plan} />);
    expect(html).not.toContain('<input');
    expect(text(html)).not.toContain('RECORD BUY');
    expect(text(html)).not.toContain('RECORD A BUY BY TRANSACTION HASH');
    expect(text(html)).toContain('All 5 buys verified; the budget is deployed.');
    expect(text(html)).toContain('The plan is complete: there is no buy left to record.');
    expect(text(html)).toContain('$100.00 of $100.00');
  });

  it('keeps the field while a buy can still count', () => {
    for (const status of ['tranche_due', 'waiting', 'pending', 'paused', 'blocked'] as const) {
      const html = renderToStaticMarkup(<AccumulationPlanPanel plan={{ ...plan, status, fills: 3, spent_usdc: '60.00', remaining_usdc: '40.00' }} />);
      expect(html, status).toContain('<input');
      expect(text(html), status).toContain('RECORD BUY');
      expect(text(html), status).not.toContain('there is no buy left to record');
    }
    // An invalid plan never had the field.
    expect(renderToStaticMarkup(<AccumulationPlanPanel plan={{ ...plan, status: 'invalid' }} />)).not.toContain('<input');
  });
});

describe('#193: the phone plan panel carries the rebuild line the desktop shows', () => {
  const desktop = text(renderToStaticMarkup(<AccumulationPlanPanel plan={plan} lpRebuild={lp} />));
  const phone = text(renderToStaticMarkup(<LitePlanSection metrics={S.derived_metrics} />));

  it('the desktop line, on the real snapshot', () => {
    expect(lp.status).toBe('under_target');
    expect(desktop).toContain('REBUILD LP TRANCHES · NOCK LP holds $0.00 against a $637.08 target (20% of portfolio), $637.08 short.');
  });

  it('the phone shows the same line and both sized deposits', () => {
    expect(phone).toContain('REBUILD LP TRANCHES · NOCK LP holds $0.00 against a $637.08 target (20% of portfolio), $637.08 short.');
    expect(phone).toContain('v4 USDC/NOCK 3.00% #3163450');
    expect(phone).toContain('Aero USDC/NOCK 0.30% (full range)');
    expect(phone).toContain('($318.54)');
    expect(phone).toBe(`ACCUMULATION PLAN${desktop}`);
  });

  it('shows it with no plan configured too, and nothing when there is nothing to show', () => {
    const noPlan = text(renderToStaticMarkup(<LitePlanSection metrics={{ lp_rebuild: lp }} />));
    expect(noPlan).toContain('REBUILD LP TRANCHES');
    expect(noPlan).toContain('No accumulation plan is configured.');
    expect(renderToStaticMarkup(<LitePlanSection metrics={{ lp_rebuild: { ...lp, status: 'on_target' } }} />)).toBe('');
    expect(renderToStaticMarkup(<LitePlanSection metrics={undefined} />)).toBe('');
  });
});

describe('#193: closed positions are one quiet event', () => {
  it('the snapshot of that day carried seven, none at the top', () => {
    const events = eventsOf(S)!;
    expect(events.filter((e) => e.kind === 'closed_position')).toHaveLength(7);
    expect(topOfPage(events)).toHaveLength(0);
  });

  it('the one event of a newer worker lands on the closed positions card', () => {
    const one = {
      ...eventsOf(S)!.find((e) => e.kind === 'closed_position')!,
      id: 'closed_positions',
      deep_link: '#event-closed-positions',
      title: 'POSITIONS CLOSED',
    };
    const html = renderToStaticMarkup(<EventAnchors events={[one]} card="closed_positions" />);
    expect(html).toBe('<span id="event-closed-positions" data-event-anchor="closed_position"></span>');
  });
});

describe('#193: the volatility readouts say what they are (text only)', () => {
  const app = readFileSync(new URL('./App.tsx', import.meta.url), 'utf8');

  it('the channel chart says what it is, with no forecast (since #200: NOCK hourly closes)', () => {
    // #193 made the caption say "total portfolio value ... Not a NOCK price band", which was
    // true then. #200 moved the channels to NOCK's hourly closes, so the caption says that.
    expect(CHANNEL_CAPTION).toBe(
      "NOCK's USD price on hourly closes: the last stored reading of each completed UTC hour, drawn at the end of that hour. Each channel is the mean of its last 20 closes (of its closes since it started, when it holds fewer) with bands at 1σ and 2σ of the same closes. No regression is fitted. Times are UTC.",
    );
    expect(CHANNEL_PANEL_TITLE).toBe('Structural Channels (NOCK Hourly Closes, 20-Close Mean, 1 and 2 Sigma Bands)');
    expect(app).toContain('<CanvasPanel title={CHANNEL_PANEL_TITLE}>');
    const chart = readFileSync(new URL('./components/StructuralChannelsChart.tsx', import.meta.url), 'utf8');
    expect(chart).toContain('{CHANNEL_CAPTION}');
    for (const source of [app, chart, CHANNEL_CAPTION]) {
      for (const gone of ['Regression channel', 'band squeezes', 'volatility expansion', '20-Period', '20-Row', 'Not a NOCK price band']) {
        expect(source, gone).not.toContain(gone);
      }
    }
  });

  it('the second RSI chip is not called a 5-minute reading', () => {
    expect(RSI_ROWS_LABEL).toBe('RSI(14 ROWS)');
    expect(RSI_ROWS_TITLE).toContain('5 to 30 minutes apart');
    expect(app).not.toContain('RSI(5M)');
    expect(app).toContain('title={RSI_ROWS_TITLE}>{RSI_ROWS_LABEL}: ');
    // The daily chip is what it says: RSI(14) on daily closes.
    expect(app).toContain('RSI(14D): ');
  });
});
