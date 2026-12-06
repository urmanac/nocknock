import { describe, expect, it } from 'vitest';
import { existsSync, readFileSync } from 'node:fs';
import {
  betFieldPoint,
  betFieldSeries,
  betLegs,
  betRangeDomain,
  betRanges,
  betSplit,
  ethUsdOf,
  nftIdOf,
  nockPerWethAtTick,
  splitBasisText,
  splitText,
} from './betField';
import { BET_FIELD_GOLDEN, BET_FIELD_HISTORY, BET_FIELD_LIVE, BET_FIELD_LIVE_DATA, BET_FIELD_LIVE_GENERATED_AT } from './betField.fixture';
import type { BetLine, BetSuggestion } from './betSuggestion';
import { isGapRow } from './timeline';

const NEW_FIELDS = ['nock_per_weth_low', 'nock_per_weth_high', 'nock_usd', 'weth_usd'];
/** The live card as a worker before 2.14.0 served it: the four fields absent. */
const before214 = (): BetSuggestion => ({
  ...structuredClone(BET_FIELD_LIVE),
  bets: BET_FIELD_LIVE.bets.map((b) => Object.fromEntries(Object.entries(b).filter(([k]) => !NEW_FIELDS.includes(k))) as BetLine),
});
const ETH = 1455.68;

describe('the bet field (#196): the fixture', () => {
  it('is the worker golden file, and the live card carries its bets and pool', () => {
    const golden = new URL('../../ingestion-worker/testdata/bets/golden_bet_field.json', import.meta.url);
    if (existsSync(golden)) expect(BET_FIELD_GOLDEN).toEqual(JSON.parse(readFileSync(golden, 'utf8')));
    expect(BET_FIELD_LIVE.bets).toEqual(BET_FIELD_GOLDEN.bets);
    expect(BET_FIELD_LIVE.pool).toEqual(BET_FIELD_GOLDEN.pool);
    expect(ethUsdOf(BET_FIELD_LIVE_DATA)).toBe(ETH);
    expect(BET_FIELD_GOLDEN.eth_price_usd).toBe('1455.68');
  });
});

describe('graph 1: the ranges in NOCK per WETH', () => {
  it('the tick formula gives the pool its own price', () => {
    expect(Math.round(nockPerWethAtTick(72174, true))).toBe(136245);
    expect(BET_FIELD_LIVE.pool!.nock_per_weth).toBe('136245');
    expect(Math.round(nockPerWethAtTick(-72174, false))).toBe(136245);
    expect(nftIdOf('aerodrome-cl:base:6556250')).toBe('6556250');
  });

  it('one bar per live bet, labelled with its NFT id and value, the pool price as the line', () => {
    const r = betRanges(BET_FIELD_LIVE);
    expect(r.price).toBe(136245);
    expect(r.block).toBe(66916618);
    expect(r.notDrawn).toEqual([]);
    expect(r.bars.map((b) => [b.label, b.low, b.high, b.inRange])).toEqual([
      ['#6543553 · $39.12', 145046, 157126, false],
      ['#6556250 · $40.38', 128645, 139359, true],
      ['#6565296 · $37.68', 121154, 131244, false],
      ['#6727969 · $40.98', 136600, 147976, false],
    ]);
    expect(r.bars[1].text).toBe('128,645–139,359 NOCK per WETH · in range · $40.38');
    // The in-range bar is the one that holds the price.
    for (const b of r.bars) expect(b.low <= r.price! && r.price! < b.high).toBe(b.inRange);
    const [lo, hi] = betRangeDomain(r);
    expect(lo).toBeLessThanOrEqual(121154);
    expect(hi).toBeGreaterThanOrEqual(157126);
  });

  it('a snapshot before 2.14.0 draws the same bars from the ticks', () => {
    expect(betRanges(before214()).bars).toEqual(betRanges(BET_FIELD_LIVE).bars);
  });

  it('with no pool read and no worker range, a bet is not drawn and says why', () => {
    const b = { ...before214(), pool: null };
    const r = betRanges(b);
    expect(r.bars).toEqual([]);
    expect(r.price).toBeNull();
    expect(r.notDrawn[0]).toBe('#6543553: its range in NOCK per WETH is not known (no pool read this cycle)');
  });
});

describe('graph 2: the split between NOCK and WETH', () => {
  it('each live bet and the field, at the bet pool price', () => {
    const s = betSplit(BET_FIELD_LIVE, ETH);
    expect(s.notSplit).toEqual([]);
    expect(s.rows.map((r) => [r.name, r.nockUsd, r.wethUsd, r.totalUsd])).toEqual([
      ['#6543553', 0, 39.12, 39.12],
      ['#6556250', 29.72, 11.75, 41.47],
      ['#6565296', 39.11, 0, 39.11],
      ['#6727969', 0, 40.98, 40.98],
    ]);
    expect(s.field).toMatchObject({ nockUsd: 68.83, wethUsd: 91.85, totalUsd: 160.68 });
    expect(splitText(s.field!)).toBe('Field: 42.8% NOCK ($68.83), 57.2% WETH ($91.85), $160.68 in all.');
    expect(splitText(s.rows[1])).toBe('#6556250: 71.7% NOCK ($29.72), 28.3% WETH ($11.75), $41.47 in all.');
    expect(s.rows[0].nockPct! + s.rows[0].wethPct!).toBe(100);
  });

  it('states how it is priced and that the card values NOCK at another price', () => {
    expect(splitBasisText(BET_FIELD_LIVE, ETH)).toBe(
      "Valued at block 66916618: NOCK at the bet pool's $0.01068429, WETH at the cycle's ETH/USD $1,455.68. Each bet's own value on the card prices NOCK at the price source's spot, so the two totals can differ.",
    );
    // The worker's value_usd (NOCK at the price source's $0.0103) sums to less: both are stated.
    const card = BET_FIELD_LIVE.bets.reduce((t, b) => t + Number(b.value_usd), 0);
    expect(card.toFixed(2)).toBe('158.16');
  });

  it('before 2.14.0 the legs are worked out the worker way, to the cent', () => {
    const old = before214();
    for (let i = 0; i < old.bets.length; i++) {
      expect(betLegs(old.bets[i], old, ETH)).toEqual(betLegs(BET_FIELD_LIVE.bets[i], BET_FIELD_LIVE, ETH));
    }
    // Without ETH/USD they are not known, never zero.
    expect(betLegs(old.bets[1], old, null)).toBeNull();
  });

  it('a bet the worker could not value is left out of the field and named', () => {
    const b = structuredClone(BET_FIELD_LIVE);
    b.bets[1].nock_usd = null;
    b.bets[1].weth_usd = null;
    const s = betSplit(b, ETH);
    expect(s.rows.map((r) => r.name)).toEqual(['#6543553', '#6565296', '#6727969']);
    expect(s.notSplit).toEqual(["#6556250: its NOCK and WETH were not valued at the bet pool's price this cycle"]);
    expect(s.field).toMatchObject({ nockUsd: 39.11, wethUsd: 80.1 });
    // A partial sum is never drawn as the field over time.
    expect(betFieldPoint({ derived_metrics: { bet_suggestion: b, global_status: { eth_price_usd: '1455.68' } } }, 1)).toBeNull();
  });
});

describe('the field over time, from the history already loaded', () => {
  it('every recorded snapshot, valued at its own pool price and ETH/USD', () => {
    const s = betFieldSeries(BET_FIELD_HISTORY, BET_FIELD_LIVE_DATA, BET_FIELD_LIVE_GENERATED_AT, 300);
    expect(s.read).toBe(16);
    // The 16 stored rows and the live snapshot after them.
    expect(s.drawn).toBe(17);
    const pts = s.rows.filter((r) => !isGapRow(r)) as Array<{ t: number; nock: number; weth: number; total: number; bets: number; nockPct: number | null }>;
    // No bets counted is a field of 0, not a gap.
    const empty = pts.find((p) => new Date(p.t).toISOString().startsWith('2026-12-04T11:59'))!;
    expect([empty.bets, empty.total, empty.nockPct]).toEqual([0, 0, null]);
    const last = pts.find((p) => new Date(p.t).toISOString().startsWith('2026-12-05T11:52'))!;
    expect([last.bets, last.nock, last.weth, last.total]).toEqual([3, 51.35, 63.34, 114.69]);
    const dec3 = pts.find((p) => new Date(p.t).toISOString().startsWith('2026-12-03T11:59'))!;
    expect([dec3.nock, dec3.weth, dec3.total]).toEqual([118.79, 59.5, 178.29]);
    const live = pts[pts.length - 1];
    expect([live.t, live.nock, live.weth, live.total]).toEqual([Date.parse(BET_FIELD_LIVE_GENERATED_AT), 68.83, 91.85, 160.68]);
    // Rows hours apart are gaps at a 5-minute cadence: shown, never filled.
    expect(s.gaps.length).toBeGreaterThan(0);
  });

  it('the latest snapshot is not added twice, and rows without a card are skipped', () => {
    const rows = [...BET_FIELD_HISTORY, { meta: { generated_at: BET_FIELD_LIVE_GENERATED_AT }, data: BET_FIELD_LIVE_DATA }, { meta: { generated_at: '2026-11-20T00:00:00Z' }, data: { derived_metrics: {} } }];
    const s = betFieldSeries(rows, BET_FIELD_LIVE_DATA, BET_FIELD_LIVE_GENERATED_AT, 300);
    expect(s.read).toBe(18);
    expect(s.drawn).toBe(17);
  });
});
