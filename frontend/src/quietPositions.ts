/**
 * Keeping the page quiet as the history grows (v0.10.0, operator decision 2026-12-05: the
 * web UI had become too noisy).
 *
 * A tracked position that holds nothing (an emptied ladder NFT that can be refilled, a
 * withdrawn range, an emptied full-range pool since #193) stays tracked: the structure is kept. It is only folded into one
 * line with the list behind it, and left off the charts, where it drew a zero.
 * Nothing here changes a total: an empty position's value is already 0.00.
 */
import { isEmptyRangedPosition } from './aeroCl';
import { positionLabel } from './positions';
import type { VelocityRow } from './rewards';

const isZero = (v: unknown): boolean => typeof v === 'string' && v.trim() !== '' && Number(v) === 0;

/**
 * A full-range pool position that holds nothing (#193): the LP token balance the worker
 * read is 0, both amounts read 0, and its gauge holds no reward. The Aero basic pool has
 * no NFT and no range, so the ranged rule never saw it and its $0.00 card stayed up after
 * the pool was emptied. Anything missing or not read is not "empty": a balance that was
 * not given, an amount that does not parse, a reward that could not be read. A reward
 * still to collect keeps the card, because that card is where it is shown.
 */
export function isEmptyFullRangePool(p: any): boolean {
  if (!p || typeof p !== 'object' || p.full_range !== true) return false;
  if (typeof p.liquidity_amount !== 'string' || !/^0+$/.test(p.liquidity_amount.trim())) return false;
  if (!isZero(p.amount0) || !isZero(p.amount1)) return false;
  const reward = p.collectible_reward;
  if (reward && typeof reward === 'object') return reward.status === 'read' && isZero(reward.amount);
  return p.unclaimed_aero === undefined || p.unclaimed_aero === null || isZero(p.unclaimed_aero);
}

/** True for a tracked position that holds nothing: a ranged one with no liquidity, or a
 *  full-range pool with a zero balance and nothing to collect. */
export function isEmptyPosition(p: unknown): boolean {
  return !!p && typeof p === 'object' && (isEmptyRangedPosition(p as Parameters<typeof isEmptyRangedPosition>[0]) || isEmptyFullRangePool(p));
}

/** The tracked positions in two groups, each keeping its index in the snapshot's list
 *  (contract_fees and pool_mechanics are index-aligned with it). */
export function splitPositions<T>(positions: T[] | null | undefined): {
  holding: Array<{ p: T; index: number }>;
  empty: Array<{ p: T; index: number }>;
} {
  const holding: Array<{ p: T; index: number }> = [];
  const empty: Array<{ p: T; index: number }> = [];
  (positions ?? []).forEach((p, index) => (isEmptyPosition(p) ? empty : holding).push({ p, index }));
  return { holding, empty };
}

/** "TRACKED POSITIONS (5 holding, 5 empty)"; the plain count when none is empty. */
export function trackedPositionsHeader(positions: unknown[] | null | undefined): string {
  const { holding, empty } = splitPositions(positions);
  return empty.length === 0
    ? `TRACKED POSITIONS (${holding.length})`
    : `TRACKED POSITIONS (${holding.length} holding, ${empty.length} empty)`;
}

/** "5 empty positions: still tracked, holding nothing". */
export function emptyPositionsSummary(n: number): string {
  return `${n} empty position${n === 1 ? '' : 's'}: still tracked, holding nothing`;
}

/** What the fold says once: why they are kept and what they are left out of. */
export const EMPTY_POSITIONS_NOTE =
  'Each NFT or pool is still tracked and can be refilled. They hold $0.00, so no total changes; they are left off the charts until they hold something again.';

/** One empty position as one line: what it is, its NFT (two rungs can share a label), its
 *  role, and the range it would cover ("full range" for a pool that has none). */
export function emptyPositionLine(p: any, rangeText: string): string {
  const role = p?.role === 'ladder' ? `ladder${p?.rung ? ` · ${p.rung}` : ''}` : p?.role === 'bet' ? 'bet' : null;
  const nft = Number.isFinite(p?.nft_id) && p.nft_id > 0 ? ` #${p.nft_id}` : '';
  // A full-range pool has no range to state (and, for the Aero basic pool, no NFT).
  return `${positionLabel(p)}${nft}${role ? ` (${role})` : ''}: empty; ${p?.full_range ? 'full range' : `range ${rangeText}`}`;
}

/** "5 empty ranges not listed" under a per-position list, or null. */
export function emptyNotListedText(n: number): string | null {
  return n > 0 ? `${n} empty range${n === 1 ? '' : 's'} not listed (holding nothing)` : null;
}

/** A velocity row with something to say: a fee or a reward above zero. */
export function velocityRowEarns(r: VelocityRow): boolean {
  return (Number.isFinite(r.claimable) && r.claimable > 0) || (r.reward !== null && r.reward > 0);
}

/** The velocity rows that earn something, and how many earn nothing. */
export function splitVelocityRows(rows: VelocityRow[]): { earning: VelocityRow[]; idle: number } {
  const earning = rows.filter(velocityRowEarns);
  return { earning, idle: rows.length - earning.length };
}

/** "6 positions with nothing to collect ($0.00 fees, no reward)", or null. */
export function idleVelocityText(n: number): string | null {
  return n > 0 ? `${n} position${n === 1 ? '' : 's'} with nothing to collect ($0.00 fees, no reward): not drawn` : null;
}

/**
 * The stacked series that draw something in the charted window: one whose every value
 * is 0 or missing (an emptied ladder) would only add a legend entry.
 */
export function drawnSeriesDefs<D extends { key: string }>(defs: D[], rows: Array<Record<string, unknown>>): D[] {
  return defs.filter((d) => rows.some((r) => {
    const v = r[d.key];
    return typeof v === 'number' && Number.isFinite(v) && v !== 0;
  }));
}

/** "4 empty rungs: tracked NFTs holding no liquidity, ready to refill". */
export function emptyRungsSummary(n: number): string {
  return `${n} empty rung${n === 1 ? '' : 's'}: tracked NFT${n === 1 ? '' : 's'} holding no liquidity, ready to refill`;
}

/**
 * Names that tell rows apart: when two rows share a label (three bets in one pool all
 * read "WETH/NOCK Aero CL200 · 0.97%"), each gets its NFT number. A name used once is
 * left as it is.
 */
export function distinctNames<R extends { name: string }>(rows: R[], nftOf: (r: R) => string | number | null | undefined): R[] {
  const count = new Map<string, number>();
  for (const r of rows) count.set(r.name, (count.get(r.name) ?? 0) + 1);
  return rows.map((r) => {
    const nft = nftOf(r);
    return (count.get(r.name) ?? 0) > 1 && nft != null && nft !== '' ? { ...r, name: `${r.name} #${nft}` } : r;
  });
}

/** The NFT number at the end of a position id ("aerodrome-cl:base:6543553"), or null. */
export function nftOfPositionId(id: string | null | undefined): string | null {
  const m = /:(\d+)$/.exec(id ?? '');
  return m ? m[1] : null;
}
