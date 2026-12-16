import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { QUIET_FIXTURE as F } from './quietPositions.fixture';
import {
  distinctNames,
  drawnSeriesDefs,
  nftOfPositionId,
  emptyNotListedText,
  emptyPositionLine,
  emptyPositionsSummary,
  emptyRungsSummary,
  idleVelocityText,
  isEmptyPosition,
  splitPositions,
  splitVelocityRows,
  trackedPositionsHeader,
} from './quietPositions';
import { ethBracketRows, nockBracketRows, notDrawnRangesText, positionRangeText } from './positions';
import { velocityRows } from './rewards';
import {
  closedNeedsAttention,
  closedPositionsOf,
  closedPositionsSummary,
  configClosed,
  untrackAllClosed,
  untrackAllLabel,
  untrackableClosed,
} from './closedPositions';
import { V4_SOURCE_DATA } from './closedPositions.fixture';
import { EmptyPositionsCard } from './components/EmptyPositions';
import { ClosedPositionsCard, ClosedPositionsLiteCard } from './components/ClosedPositions';
import { LaddersCard } from './components/Ladders';
import { RangeSideList } from './components/PositionRangeNotes';

// The real wallet on 2026-12-05 (quietPositions.fixture.ts): 10 tracked positions, 5 of
// them emptied; 7 closed; 4 empty ladder rungs. The operator judged this too noisy.
const data = { positions: F.positions, closed_positions: F.closed_positions, ladders: F.ladders };

describe('empty tracked positions fold into one line (v0.10.0)', () => {
  it('splits the tracked list, keeping each index in the snapshot list', () => {
    const { holding, empty } = splitPositions<any>(F.positions);
    expect(holding.map((h) => h.index)).toEqual([0, 1, 7, 8, 9]);
    expect(empty.map((e) => e.p.nft_id)).toEqual([6607225, 3244699, 3244700, 3244701, 3249844]);
    expect(trackedPositionsHeader(F.positions)).toBe('TRACKED POSITIONS (5 holding, 5 empty)');
    expect(trackedPositionsHeader(holding.map((h) => h.p))).toBe('TRACKED POSITIONS (5)');
    expect(trackedPositionsHeader(null)).toBe('TRACKED POSITIONS (0)');
  });

  it('a full-range pool and a missing value are never called empty', () => {
    expect(isEmptyPosition(F.positions[1])).toBe(false); // Aerodrome full range
    expect(isEmptyPosition({ ...F.positions[1], liquidity_amount: '0' })).toBe(false);
    expect(isEmptyPosition(null)).toBe(false);
    expect(isEmptyPosition({ in_range: false })).toBe(false);
  });

  it('the fold names every empty position and what it is, and claims no value', () => {
    const html = renderToStaticMarkup(<EmptyPositionsCard positions={F.positions} />);
    expect(html).toContain('<details data-testid="empty-positions"');
    expect(html).not.toContain('<details data-testid="empty-positions" open');
    expect(html).toContain(emptyPositionsSummary(5));
    expect(html).toContain('5 empty positions: still tracked, holding nothing');
    expect(html.match(/data-testid="empty-position-row"/g)).toHaveLength(5);
    const cap = F.positions[3];
    expect(emptyPositionLine(cap, positionRangeText(cap))).toContain('(ladder · cap): empty; range ');
    expect(html).toContain('#3244699');
    expect(html).toContain('#6607225');
    expect(html).not.toMatch(/<button|IN RANGE|OUT OF RANGE/);
  });

  it('renders nothing when no position is empty, or while loading', () => {
    const holding = splitPositions<any>(F.positions).holding.map((h) => h.p);
    for (const positions of [holding, [], null, undefined]) {
      expect(renderToStaticMarkup(<EmptyPositionsCard positions={positions} />)).toBe('');
    }
  });
});

describe('the charts leave out what holds nothing (v0.10.0)', () => {
  it('the NOCK bracket chart draws only ranges with liquidity', () => {
    const rows = nockBracketRows(F.brackets, F.positions, 3000, parseFloat(F.spot));
    // The v4 price source and the three live bets; not the four emptied ladder rungs.
    expect(rows).toHaveLength(4);
    expect(rows.some((r) => /3244699|3244700|3244701|3249844/.test(r.positionId ?? ''))).toBe(false);
    // The three bets share one label: each is told apart by its NFT; the v4 name is unique.
    const named = distinctNames(rows, (r) => nftOfPositionId(r.positionId)).map((r) => r.name);
    expect(new Set(named).size).toBe(4);
    expect(named[0]).toBe(rows[0].name);
    expect(named.slice(1).map((n) => n.slice(n.lastIndexOf('#')))).toEqual(['#6543553', '#6556250', '#6565296']);
    expect(nftOfPositionId('aerodrome:base:0x770fe8fc9248c6382950a86e39a9391b41d59e0a')).toBeNull();
  });

  it('the emptied ETH/USDC range is neither drawn nor reported as missing a bracket', () => {
    expect(ethBracketRows(F.brackets, F.positions, 3000)).toEqual([]);
    expect(notDrawnRangesText(F.positions, [])).toBeNull();
  });

  it('the range list names the ranges that hold something and counts the rest', () => {
    const html = renderToStaticMarkup(<RangeSideList positions={F.positions} ladders={F.ladders} />);
    expect(html).toContain(emptyNotListedText(5));
    expect(html.match(/<span/g)).toHaveLength(4 + 1);
    expect(emptyNotListedText(0)).toBeNull();
    expect(emptyNotListedText(1)).toBe('1 empty range not listed (holding nothing)');
  });

  it('the velocity chart draws rows that earn, and counts the idle ones', () => {
    const rows = velocityRows(F.velocity);
    const { earning, idle } = splitVelocityRows(rows);
    expect(rows).toHaveLength(10);
    expect(earning.length + idle).toBe(10);
    // The v4 price source has $0.45 of fees; every emptied position earns nothing.
    expect(earning[0].name).toBe('Uniswap V4 (USDC/NOCK 3.00%, #3163450)');
    expect(earning.some((r) => /3244699|3244700|3244701|3249844|6607225/.test(r.name))).toBe(false);
    expect(idle).toBeGreaterThanOrEqual(5);
    expect(idleVelocityText(idle)).toBe(`${idle} positions with nothing to collect ($0.00 fees, no reward): not drawn`);
    expect(idleVelocityText(0)).toBeNull();
  });

  it('a stacked series that is zero across the window is not drawn', () => {
    const defs = [{ key: 'lp0' }, { key: 'lp1' }, { key: 'lp2' }];
    const rows = [
      { t: 1, lp0: 21479, lp1: 0, lp2: null },
      { t: 2, lp0: 21479, lp1: 0, lp2: 87 },
    ];
    // lp2 held NOCK earlier in the window, so its band stays; lp1 never did.
    expect(drawnSeriesDefs(defs, rows).map((d) => d.key)).toEqual(['lp0', 'lp2']);
    expect(drawnSeriesDefs(defs, [])).toEqual([]);
  });
});

describe('closed positions fold into one line, with one way out (v0.10.0)', () => {
  const closed = closedPositionsOf(data);

  it('sorts the closed entries by where they live', () => {
    expect(closed).toHaveLength(7);
    expect(untrackableClosed(closed).map((c) => c.nft_id)).toEqual([5070258, 5477100, 5560041, 5584842, 6306299, 6509593]);
    expect(configClosed(closed).map((c) => c.config_id)).toEqual(['aero-cl-weth-usdc']);
    expect(closedPositionsSummary(closed)).toBe('7 closed positions: not counted in any total');
    expect(untrackAllLabel(6)).toBe('UNTRACK ALL 6 CLOSED');
    expect(untrackAllLabel(1)).toBe('UNTRACK THE CLOSED ONE');
  });

  it('the card is folded, lists all seven behind the line, and offers the untrack', () => {
    const html = renderToStaticMarkup(<ClosedPositionsCard data={data} />);
    expect(html).toContain('<details data-testid="closed-positions"');
    expect(html).not.toMatch(/<details data-testid="closed-positions"[^>]* open/);
    expect(html).toContain('7 closed positions: not counted in any total');
    expect(html).toContain('closed: NFT #5560041 no longer exists');
    expect(html).toContain('UNTRACK ALL 6 CLOSED');
    expect(html).toContain('1 in config.yaml stays until the entry is removed there.');
    const lite = renderToStaticMarkup(<ClosedPositionsLiteCard data={data} />);
    expect(lite).toContain('<details>');
    expect(lite).toContain('7 closed positions: not counted in any total');
  });

  it('a closed price source is never folded away', () => {
    expect(closedNeedsAttention(closedPositionsOf(V4_SOURCE_DATA))).toBe(true);
    expect(closedNeedsAttention(closed)).toBe(false);
    expect(renderToStaticMarkup(<ClosedPositionsCard data={V4_SOURCE_DATA} />)).toMatch(/<details data-testid="closed-positions"[^>]* open/);
  });

  it('untracks the database rows in one request and leaves the config entry (#202)', async () => {
    const calls: string[][] = [];
    const r = await untrackAllClosed(closed, {
      untrackPositions: async (ids) => {
        calls.push(ids);
        return { status: 'untracked', untracked: ids.map((id) => ({ position_id: id, nft_id: null })), refused: [], note: '', cycle: 'ok' };
      },
    });
    expect(calls).toHaveLength(1);
    expect(calls[0]).toEqual(untrackableClosed(closed).map((c) => c.position_id));
    expect(calls[0]).not.toContain('aerodrome-cl:base:3449558');
    expect(r).toEqual({ ok: true, done: 6, text: 'Untracked 6 closed positions: no total changed.' });
  });

  it('names a refused row with the worker\'s reason, and a failed request untracks nothing', async () => {
    const ids = untrackableClosed(closed).map((c) => c.position_id as string);
    const partial = await untrackAllClosed(closed, {
      untrackPositions: async () => ({
        status: 'partial',
        untracked: ids.slice(1).map((id) => ({ position_id: id, nft_id: null })),
        refused: [{ position_id: ids[0], error: 'NOT_TRACKED', detail: `${ids[0]} is not a position tracked from the chain. Nothing changed.` }],
        note: '',
        cycle: 'ok',
      }),
    });
    expect(partial.ok).toBe(false);
    expect(partial.done).toBe(5);
    expect(partial.text).toMatch(/^Untracked 5 of 6; refused Aero CL #\d+ \(tracked-bet-\d+\): .* is not a position tracked from the chain\. Nothing changed\.$/);
    const failed = await untrackAllClosed(closed, { untrackPositions: async () => { throw new Error('SIGN_IN_REQUIRED'); } });
    expect(failed).toEqual({ ok: false, done: 0, text: 'Nothing was untracked: SIGN_IN_REQUIRED' });
  });
});

describe('empty ladder rungs share one folded line (v0.10.0)', () => {
  it('all four rungs are empty today: the card keeps its count and folds them', () => {
    const html = renderToStaticMarkup(<LaddersCard data={data} />);
    expect(html).toContain('data-testid="ladder-empty-rungs"');
    expect(html).toContain(emptyRungsSummary(4));
    expect(html).toContain('4 empty rungs: tracked NFTs holding no liquidity, ready to refill');
    // The rows are still there, behind the fold.
    expect(html.match(/data-testid="ladder-row"/g)).toHaveLength(4);
    expect(html.indexOf('data-testid="ladder-row"')).toBeGreaterThan(html.indexOf('data-testid="ladder-empty-rungs"'));
  });

  it('a rung that holds something stays above the fold', () => {
    const ladders = F.ladders.map((r: any, i: number) => (i === 0 ? { ...r, state: 'in_range' } : r));
    const html = renderToStaticMarkup(<LaddersCard data={{ ...data, ladders }} />);
    expect(html.indexOf('data-testid="ladder-row"')).toBeLessThan(html.indexOf('data-testid="ladder-empty-rungs"'));
    expect(html).toContain(emptyRungsSummary(3));
  });
});
