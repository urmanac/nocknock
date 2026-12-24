/**
 * The bet field (#196): the WETH/NOCK bets as one picture, from
 * `derived_metrics.bet_suggestion` alone. Two graphs and one series:
 *
 * - the ranges: one bar per bet across a NOCK-per-WETH axis, the pool's price as a line;
 * - the split: each bet's value, and the field's, held as NOCK and as WETH at the bet
 *   pool's price, as shares of 100%, with the USD amounts;
 * - the field over time, from the stored snapshots the dashboard already loads for its
 *   charts (no request of its own).
 *
 * Measurements only. The worker states each bet's range in NOCK per WETH and its two USD
 * legs (snapshot 2.16.0), and the field's split against the operator's heavy-side levels
 * (`heavy_side`, #196): the dashboard shows its sentence and draws the levels, and decides
 * nothing itself. No action is named.
 * A snapshot stored before 2.16.0 has neither, so the same formulas are applied here to
 * the fields it does hold (ticks, nock, weth, the pool's usd_per_nock and the cycle's
 * ETH/USD); a figure that cannot be worked out is left out and said, never zero.
 */
import { betSuggestionOf, isEmptyBet, type BetLine, type BetSuggestion } from './betSuggestion';
import { timeMs, toChartSeries, type ChartSeries, type HistoryEntry } from './timeline';

/** WETH on Base. The pool's token0 decides which way its ticks read. */
export const WETH_BASE = '0x4200000000000000000000000000000000000006';

const num = (v: unknown): number | null => {
  if (v === null || v === undefined || v === '') return null;
  const n = typeof v === 'number' ? v : Number(v);
  return Number.isFinite(n) ? n : null;
};

export const usd2 = (v: number): string => '$' + v.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
export const whole = (v: number): string => Math.round(v).toLocaleString('en-US');
export const pct1 = (v: number): string => `${v.toFixed(1)}%`;

/** "aerodrome-cl:base:6556250" → "6556250". */
export function nftIdOf(positionId: string): string {
  const tail = positionId.split(':').pop() ?? positionId;
  return tail;
}

/** NOCK per WETH at a pool tick (WETH 18 decimals, NOCK 16): the worker's formula. */
export function nockPerWethAtTick(tick: number, wethIsToken0: boolean, d0 = wethIsToken0 ? 18 : 16, d1 = wethIsToken0 ? 16 : 18): number {
  const raw = Math.pow(1.0001, tick) * Math.pow(10, d0 - d1);
  return wethIsToken0 ? raw : 1 / raw;
}

/** " · Uniswap v3 1.00%" for a bet that is not an Aero CL bet (#211); "" otherwise. */
export function venueTag(l: BetLine): string {
  return l.earns === 'swap_fees' && typeof l.venue === 'string' ? ` · ${l.venue}` : '';
}

/** The bets of the card valued at their own pool's price, not the bet pool's (#211). An
 *  empty bet (#216) has nothing to value. */
export function ownPoolBets(b: BetSuggestion): BetLine[] {
  return b.bets.filter((l) => l.price_from === 'own_pool' && !isEmptyBet(l));
}

/** What the split's legend says the field is priced at. */
export function fieldPricedAt(b: BetSuggestion): string {
  return ownPoolBets(b).length > 0 ? "each bet at its own pool's price" : "at the bet pool's price";
}

function wethIsToken0(b: BetSuggestion): boolean | null {
  const t0 = b.pool?.token0;
  if (typeof t0 !== 'string') return null;
  return t0.toLowerCase() === WETH_BASE;
}

// ---------------------------------------------------------------------------
// Graph 1: the ranges
// ---------------------------------------------------------------------------

export interface BetRangeBar {
  positionId: string;
  nftId: string;
  low: number;
  high: number;
  inRange: boolean;
  valueUsd: string;
  /** "#6556250 · $40.38" */
  label: string;
  /** "128,645–139,359 NOCK per WETH · in range · $40.38" */
  text: string;
}

export interface BetRanges {
  bars: BetRangeBar[];
  /** The pool's NOCK per WETH this cycle, or null when the pool was not read. */
  price: number | null;
  block: number | null;
  /** Bets not drawn, each with why: no range known, or empty (#216). */
  notDrawn: string[];
}

function rangeOf(l: BetLine, b: BetSuggestion): [number, number] | null {
  const lo = num(l.nock_per_weth_low);
  const hi = num(l.nock_per_weth_high);
  if (lo !== null && hi !== null) return [lo, hi];
  // Before 2.16.0: the same formula on the ticks, when the pool says which token is first.
  const w0 = wethIsToken0(b);
  if (w0 === null || !Number.isFinite(l.tick_lower) || !Number.isFinite(l.tick_upper)) return null;
  const a = nockPerWethAtTick(l.tick_lower, w0);
  const c = nockPerWethAtTick(l.tick_upper, w0);
  return [Math.round(Math.min(a, c)), Math.round(Math.max(a, c))];
}

export function betRanges(b: BetSuggestion): BetRanges {
  const bars: BetRangeBar[] = [];
  const notDrawn: string[] = [];
  for (const l of b.bets) {
    const id = nftIdOf(l.position_id);
    if (isEmptyBet(l)) {
      notDrawn.push(`#${id}: empty, its liquidity was withdrawn (its NFT still exists)`);
      continue;
    }
    const r = rangeOf(l, b);
    if (!r) {
      notDrawn.push(`#${id}: its range in NOCK per WETH is not known (no pool read this cycle)`);
      continue;
    }
    const inRange = l.status === 'in_range';
    const label = `#${id}${venueTag(l)} · $${l.value_usd}`;
    bars.push({
      positionId: l.position_id,
      nftId: id,
      low: r[0],
      high: r[1],
      inRange,
      valueUsd: l.value_usd,
      label,
      text: `${whole(r[0])}–${whole(r[1])} NOCK per WETH · ${inRange ? 'in range' : 'out of range'} · $${l.value_usd}${l.earns === 'swap_fees' ? `${venueTag(l)}, earns the pool's fees, not AERO` : ''}`,
    });
  }
  return { bars, price: num(b.pool?.nock_per_weth), block: num(b.pool?.block), notDrawn };
}

/** The x domain: every edge and the price, with 5% of the span either side. */
export function betRangeDomain(r: BetRanges): [number, number] {
  const values = r.bars.flatMap((x) => [x.low, x.high]);
  if (r.price !== null) values.push(r.price);
  if (values.length === 0) return [0, 1];
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  const pad = (hi - lo) * 0.05 || hi * 0.05;
  return [Math.max(0, Math.floor((lo - pad) / 1000) * 1000), Math.ceil((hi + pad) / 1000) * 1000];
}

// ---------------------------------------------------------------------------
// Graph 2: the split between NOCK and WETH
// ---------------------------------------------------------------------------

export interface BetSplitRow {
  key: string;
  name: string;
  nockUsd: number;
  wethUsd: number;
  totalUsd: number;
  /** Shares of the row's total, or null for a row worth nothing. */
  nockPct: number | null;
  wethPct: number | null;
  inRange: boolean | null;
}

/** One bet's two legs in USD at the bet pool's price. The worker's figures from 2.16.0;
 *  before it, nock × pool.usd_per_nock and weth × the cycle's ETH/USD. Null when not
 *  known (no pool price, no ETH/USD, or a bet outside the bet pool). */
export function betLegs(l: BetLine, b: BetSuggestion, ethUsd: number | null): { nockUsd: number; wethUsd: number } | null {
  if ('nock_usd' in l || 'weth_usd' in l) {
    const n = num(l.nock_usd);
    const w = num(l.weth_usd);
    return n !== null && w !== null ? { nockUsd: n, wethUsd: w } : null;
  }
  if (l.in_bet_pool === false) return null;
  const u = num(b.pool?.usd_per_nock);
  const nock = num(l.nock);
  const weth = num(l.weth);
  if (u === null || ethUsd === null || nock === null || weth === null) return null;
  // To the cent, as the worker states them.
  return { nockUsd: Math.round(nock * u * 100) / 100, wethUsd: Math.round(weth * ethUsd * 100) / 100 };
}

function splitRow(key: string, name: string, nockUsd: number, wethUsd: number, inRange: boolean | null): BetSplitRow {
  const total = Math.round((nockUsd + wethUsd) * 100) / 100;
  const share = (v: number) => (total > 0 ? (v / total) * 100 : null);
  return { key, name, nockUsd, wethUsd, totalUsd: total, nockPct: share(nockUsd), wethPct: share(wethUsd), inRange };
}

export interface BetSplit {
  rows: BetSplitRow[];
  /** The sum of every bet whose legs are known; null without one. */
  field: BetSplitRow | null;
  /** Bets left out of the split, each with why. */
  notSplit: string[];
}

export function betSplit(b: BetSuggestion, ethUsd: number | null): BetSplit {
  const rows: BetSplitRow[] = [];
  const notSplit: string[] = [];
  for (const l of b.bets) {
    // An empty bet (#216) is no part of the field, and not a figure that is missing.
    if (isEmptyBet(l)) continue;
    const id = nftIdOf(l.position_id);
    const legs = betLegs(l, b, ethUsd);
    if (!legs) {
      notSplit.push(`#${id}: its NOCK and WETH were not valued at ${l.in_bet_pool === false ? "its own pool's" : "the bet pool's"} price this cycle`);
      continue;
    }
    rows.push(splitRow(l.position_id, `#${id}`, legs.nockUsd, legs.wethUsd, l.status === 'in_range'));
  }
  if (rows.length === 0) return { rows, field: null, notSplit };
  const n = Math.round(rows.reduce((t, r) => t + r.nockUsd, 0) * 100) / 100;
  const w = Math.round(rows.reduce((t, r) => t + r.wethUsd, 0) * 100) / 100;
  return { rows, field: splitRow('field', 'Field', n, w, null), notSplit };
}

/** "Field: 42.8% NOCK ($68.83), 57.2% WETH ($91.85), $160.68 in all." */
export function splitText(r: BetSplitRow): string {
  if (r.nockPct === null || r.wethPct === null) return `${r.name}: worth $0.00 at the bet pool's price.`;
  return `${r.name}: ${pct1(r.nockPct)} NOCK (${usd2(r.nockUsd)}), ${pct1(r.wethPct)} WETH (${usd2(r.wethUsd)}), ${usd2(r.totalUsd)} in all.`;
}

/** The ETH/USD of a snapshot's own cycle. */
export function ethUsdOf(data: any): number | null {
  const v = num(data?.derived_metrics?.global_status?.eth_price_usd);
  return v !== null && v > 0 ? v : null;
}

/** How the split is priced, stated once under it. */
export function splitBasisText(b: BetSuggestion, ethUsd: number | null): string {
  const u = num(b.pool?.usd_per_nock);
  const block = num(b.pool?.block);
  const at = block !== null ? ` at block ${block}` : '';
  const nock = u !== null ? `NOCK at the bet pool's $${u.toFixed(8).replace(/0+$/, '')}` : "NOCK at the bet pool's price";
  const weth = ethUsd !== null ? `WETH at the cycle's ETH/USD ${usd2(ethUsd)}` : "WETH at the cycle's ETH/USD";
  const own = ownPoolBets(b);
  const ownText =
    own.length > 0
      ? ` Not in the bet pool, so valued at ${own.length === 1 ? "its own pool's price" : "their own pools' prices"}: ${own
          .map((l) => `#${nftIdOf(l.position_id)}${typeof l.venue === 'string' ? ` (${l.venue})` : ''}`)
          .join(', ')}.`
      : '';
  return `Valued${at}: ${nock}, ${weth}.${ownText} Each bet's own value on the card prices NOCK at the price source's spot, so the two totals can differ.`;
}

// ---------------------------------------------------------------------------
// The field over time
// ---------------------------------------------------------------------------

export interface BetFieldPoint {
  t: number;
  nock: number;
  weth: number;
  total: number;
  /** The field's NOCK share, or null when it was worth nothing. */
  nockPct: number | null;
  bets: number;
  isolated?: boolean;
}

/** One stored snapshot's field, or null when it has no bet card or a bet's legs are not
 *  known (a partial sum is never drawn as the field). No bets counted is a field of 0. */
export function betFieldPoint(data: any, t: number): BetFieldPoint | null {
  const b = betSuggestionOf(data);
  if (!b) return null;
  const s = betSplit(b, ethUsdOf(data));
  if (s.notSplit.length > 0) return null;
  const nock = s.field?.nockUsd ?? 0;
  const weth = s.field?.wethUsd ?? 0;
  return { t, nock, weth, total: Math.round((nock + weth) * 100) / 100, nockPct: s.field?.nockPct ?? null, bets: s.rows.length };
}

export interface BetFieldSeries extends ChartSeries<BetFieldPoint> {
  /** Stored snapshots read; how many had a field that could be drawn. */
  read: number;
  drawn: number;
}

/** The field over the history the dashboard already holds, plus the latest snapshot when
 *  it is newer than the last stored row. */
export function betFieldSeries(history: HistoryEntry[], latestData: any, latestGeneratedAt: string | null | undefined, syncWindowSeconds?: number | null): BetFieldSeries {
  const points: BetFieldPoint[] = [];
  let read = 0;
  for (const h of history) {
    const t = timeMs(h?.meta?.generated_at);
    if (t === null) continue;
    read += 1;
    const p = betFieldPoint(h?.data, t);
    if (p) points.push(p);
  }
  const tl = timeMs(latestGeneratedAt);
  if (tl !== null && latestData && !points.some((p) => p.t >= tl)) {
    const p = betFieldPoint(latestData, tl);
    if (p) points.push(p);
  }
  const series = toChartSeries(points, syncWindowSeconds);
  return { ...series, read, drawn: points.length };
}

/** True when no bet holds anything: none tracked, or every one empty (#216). */
export function noBetsHeld(b: BetSuggestion): boolean {
  return b.bets.every(isEmptyBet);
}

/** With no bets counted, the section is one quiet line. */
export function betFieldQuietLine(): string {
  return 'Bet field: no bets counted this cycle.';
}

// ---------------------------------------------------------------------------
// The heavy-side levels (#196): the worker's `bet_suggestion.heavy_side`
// ---------------------------------------------------------------------------

export interface HeavySideCrossing {
  side: 'NOCK' | 'WETH';
  level_pct: string;
  direction: 'rose' | 'fell';
  now_pct: string;
  was_pct: string;
  count: number;
  levels_crossed: Array<{ side: string; level_pct: string; direction: string }>;
  push: string;
}

export interface HeavySide {
  setting_key: string;
  levels_pct: string[] | null;
  invalid: string | null;
  status: 'no_bets' | 'not_valued' | 'no_setting' | 'invalid' | 'previous_unknown' | 'in_band' | 'crossed' | string;
  block: number | null;
  nock_pct: string | null;
  weth_pct: string | null;
  bets_counted: number;
  bets_left_out: number;
  crossing: HeavySideCrossing | null;
  heavy_bets: Array<{ position_id: string; nft_id: string; side_usd: string; nock_usd: string; weth_usd: string; total_usd: string; [key: string]: unknown }>;
  anchor: string;
  text: string;
  field_only_note: string;
  statement: string;
  [key: string]: unknown;
}

/** The card's heavy-side block, or null (a snapshot stored before it, or none attached). */
export function heavySideOf(b: BetSuggestion | null | undefined): HeavySide | null {
  const h = (b as any)?.heavy_side;
  return h && typeof h === 'object' && typeof h.text === 'string' ? (h as HeavySide) : null;
}

/** The levels to draw on the split graph: only a valid list the worker read. Each level is
 *  drawn on both sides, at L% NOCK and at L% WETH (100 − L on the NOCK axis). */
export function heavyLevels(h: HeavySide | null): number[] {
  if (!h || h.invalid || !Array.isArray(h.levels_pct)) return [];
  return h.levels_pct.map((v) => Number(v)).filter((v) => Number.isFinite(v) && v > 50 && v <= 100);
}

/** "Levels 60, 65, 70, 75 and 80% of either side (the dashed lines)." or null. */
export function heavyLevelsText(levels: number[]): string | null {
  if (levels.length === 0) return null;
  const names = levels.map((v) => String(v));
  const list = names.length === 1 ? names[0] : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`;
  return `Your heavy-side level${levels.length === 1 ? '' : 's'} ${list}% of either side (the dashed lines).`;
}
