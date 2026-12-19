/**
 * A Uniswap v3 WETH/NOCK bet on the field (#211), on the deployed worker's snapshot of
 * 2026-12-19: #6991992 in the 1% pool beside two Aero CL bets.
 */
import { describe, expect, it } from 'vitest';
import { existsSync, readFileSync } from 'node:fs';
import { betRanges, betSplit, fieldPricedAt, ownPoolBets, splitBasisText, splitText, venueTag } from './betField';
import { BET_FIELD_LIVE } from './betField.fixture';
import { BET_FIELD_V3, BET_FIELD_V3_CARD, BET_FIELD_V3_ETH } from './betFieldV3.fixture';

describe('a Uniswap v3 bet on the field (#211)', () => {
  it('the fixture is the worker recording, less its positions and pool rows', () => {
    const file = new URL('../../ingestion-worker/testdata/bets/live_v3_bet_2026-12-19.json', import.meta.url);
    if (!existsSync(file)) return;
    const rec = JSON.parse(readFileSync(file, 'utf8'));
    delete rec.positions;
    delete rec.pool_mechanics;
    expect(BET_FIELD_V3).toEqual(rec);
  });

  it('it is drawn with the others and says where it is and what it earns', () => {
    const r = betRanges(BET_FIELD_V3_CARD);
    expect(r.notDrawn).toEqual([]);
    expect(r.bars.map((b) => b.label)).toEqual(['#6991992 · Uniswap v3 1.00% · $226.38', '#8301529 · $42.14', '#8777750 · $43.68']);
    expect(r.bars[0].text).toBe("114,099–166,841 NOCK per WETH · in range · $226.38 · Uniswap v3 1.00%, earns the pool's fees, not AERO");
    expect(r.bars[1].text).not.toContain('Uniswap');
    // Its range holds the bet pool's price, as the worker says it is in range.
    expect(r.bars[0].low <= r.price! && r.price! < r.bars[0].high).toBe(true);
  });

  it('it is counted in the split, at the legs the worker valued at its own pool', () => {
    const s = betSplit(BET_FIELD_V3_CARD, BET_FIELD_V3_ETH);
    expect(s.notSplit).toEqual([]);
    expect(s.rows.map((x) => [x.name, x.nockUsd, x.wethUsd])).toEqual([
      ['#6991992', 105.79, 120.88],
      ['#8301529', 42.25, 0],
      ['#8777750', 9.39, 34.31],
    ]);
    expect(splitText(s.field!)).toBe('Field: 50.4% NOCK ($157.43), 49.6% WETH ($155.19), $312.62 in all.');
    // The same figures the worker states for the field.
    const h = BET_FIELD_V3.bet_suggestion.heavy_side;
    expect([s.field!.nockUsd.toFixed(2), s.field!.wethUsd.toFixed(2), s.field!.totalUsd.toFixed(2)]).toEqual([h.nock_usd, h.weth_usd, h.total_usd]);
  });

  it('the pricing line names the bet valued at its own pool', () => {
    expect(ownPoolBets(BET_FIELD_V3_CARD).map((l) => l.position_id)).toEqual(['uniswap-v3:base:6991992']);
    expect(fieldPricedAt(BET_FIELD_V3_CARD)).toBe("each bet at its own pool's price");
    expect(splitBasisText(BET_FIELD_V3_CARD, BET_FIELD_V3_ETH)).toContain(
      " Not in the bet pool, so valued at its own pool's price: #6991992 (Uniswap v3 1.00%). Each bet's own value on the card",
    );
    // A field of Aero CL bets only is worded as before.
    expect(fieldPricedAt(BET_FIELD_LIVE)).toBe("at the bet pool's price");
    expect(splitBasisText(BET_FIELD_LIVE, 1455.68)).not.toContain('Not in the bet pool');
    expect(BET_FIELD_LIVE.bets.map(venueTag)).toEqual(['', '', '', '']);
  });

  it('when its own pool was not read it is left out and says whose price was missing', () => {
    const b = structuredClone(BET_FIELD_V3_CARD);
    b.bets[0].nock_usd = null;
    b.bets[0].weth_usd = null;
    b.bets[0].price_from = null;
    const s = betSplit(b, BET_FIELD_V3_ETH);
    expect(s.notSplit).toEqual(["#6991992: its NOCK and WETH were not valued at its own pool's price this cycle"]);
    expect(s.rows.map((x) => x.name)).toEqual(['#8301529', '#8777750']);
    expect(fieldPricedAt(b)).toBe("at the bet pool's price");
  });
});
