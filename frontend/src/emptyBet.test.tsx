/**
 * A bet emptied without burning its NFT (#216): #6991992 on the deployed worker's snapshot of
 * 2026-12-24 00:38 UTC, liquidity 0 and in_range true. The dashboard says it is empty, and
 * the suggestion it held back is at the top.
 */
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { betFieldPoint, betRanges, betSplit, noBetsHeld, ownPoolBets } from './betField';
import { betAtTop, betQuietLine } from './betSuggestion';
import { BetFieldLite, BetFieldSection } from './components/BetFieldSection';
import { BetSuggestionCard } from './components/BetSuggestionCard';
import { BET_FIELD_V3, BET_FIELD_V3_CARD, BET_FIELD_V3_ETH } from './betFieldV3.fixture';
import { EMPTY_BET, EMPTY_BET_CARD } from './emptyBet.fixture';
import { betSummaryClause } from './ladderTrack';
import { positionsSummary, rangeStatus } from './positions';
import { splitPositions } from './quietPositions';

const DATA = { derived_metrics: { bet_suggestion: EMPTY_BET_CARD, global_status: { eth_price_usd: EMPTY_BET.eth_price_usd } } };
const text = (html: string) => html.replace(/<[^>]+>/g, '').replace(/&#x27;/g, "'").replace(/&amp;/g, '&');
const FIELD_LINE = 'Bet field: no bets counted this cycle. 1 bet is empty (#6991992): withdrawn, holding nothing.';
const bet = EMPTY_BET.positions[3];
/** The empty bet beside the two Aero CL bets recorded on 2026-12-19. */
const MIXED = { ...BET_FIELD_V3_CARD, status: 'bet_in_range', bets: [...BET_FIELD_V3_CARD.bets.slice(1), EMPTY_BET_CARD.bets[0]] };

describe('a bet emptied without burning its NFT (#216)', () => {
  it('the fixture is the worker recording and its golden', () => {
    const at = (f: string) => new URL(`../../ingestion-worker/testdata/bets/${f}`, import.meta.url);
    if (!existsSync(at('golden_empty_bet.json'))) return;
    const golden = JSON.parse(readFileSync(at('golden_empty_bet.json'), 'utf8'));
    const rec = JSON.parse(readFileSync(at('live_empty_v3_bet_2026-12-23.json'), 'utf8'));
    expect(EMPTY_BET.bet_suggestion).toEqual(golden.bet_suggestion);
    expect(EMPTY_BET.events).toEqual(golden.events);
    expect(EMPTY_BET.positions).toEqual(rec.data.positions);
    expect(EMPTY_BET.eth_price_usd).toBe(rec.data.derived_metrics.global_status.eth_price_usd);
  });

  it('its badge says empty, and one with liquidity or none given keeps its own', () => {
    expect([bet.role, bet.in_range, bet.liquidity_amount]).toEqual(['bet', true, '0']);
    expect(rangeStatus(bet)).toEqual({ label: '● BET EMPTY', tone: 'neutral' });
    expect(rangeStatus({ in_range: true, role: 'bet' }).label).toBe('● BET IN RANGE');
    expect(rangeStatus({ ...bet, liquidity_amount: '1' }).label).toBe('● BET IN RANGE');
    expect(splitPositions(EMPTY_BET.positions).empty.map((e) => e.p.position_id)).toContain(bet.position_id);
  });

  it('the counts say empty, never in range or cashed out', () => {
    expect(betSummaryClause(EMPTY_BET.positions)).toBe(' +1 WETH/NOCK bet, measured only (0 in range, 0 cashed out, 1 empty).');
    // The other positions of that snapshot are empty too: none of them is in range.
    expect(positionsSummary(EMPTY_BET.positions)).toBe(
      '3 LP positions tracked live: 2 ranged (0 in range, 2 empty), 1 full range. +1 WETH/NOCK bet, measured only (0 in range, 0 cashed out, 1 empty).',
    );
    expect(betQuietLine(EMPTY_BET_CARD)).toContain('0 in range, 0 cashed out, 1 empty');
    expect(betQuietLine(BET_FIELD_V3_CARD)).not.toContain('empty');
  });

  it('the suggestion is at the top, and the card states the bet as empty with its fees', () => {
    expect(betAtTop(EMPTY_BET_CARD)).toBe(true);
    const t = text(renderToStaticMarkup(<BetSuggestionCard bet={EMPTY_BET_CARD} syncStatus="fresh" />));
    expect(t).toContain('No bet in range: 1 tracked, and it is empty (withdrawn).');
    expect(t).toContain('empty: its liquidity was withdrawn and its NFT still exists; $0.00 now; $0.000000 of swap fees uncollected');
    expect(t).not.toContain('A bet is in range');
  });

  it('with only empty bets the field is one quiet line', () => {
    expect(noBetsHeld(EMPTY_BET_CARD)).toBe(true);
    for (const html of [renderToStaticMarkup(<BetFieldSection data={DATA} />), renderToStaticMarkup(<BetFieldLite data={DATA} />)]) {
      expect(html).toContain('data-testid="bet-field-quiet"');
      expect(text(html)).toBe(FIELD_LINE);
    }
    expect(betFieldPoint(DATA, 1)).toMatchObject({ total: 0, bets: 0 });
  });

  it('beside bets that hold something it is named as not drawn and is no part of the split', () => {
    expect(noBetsHeld(MIXED)).toBe(false);
    const r = betRanges(MIXED);
    expect(r.bars.map((b) => b.nftId)).toEqual(['8301529', '8777750']);
    expect(r.notDrawn).toEqual(['#6991992: empty, holding nothing (its NFT still exists)']);
    const s = betSplit(MIXED, BET_FIELD_V3_ETH);
    expect([s.rows.length, s.notSplit]).toEqual([2, []]);
    expect(ownPoolBets(MIXED)).toEqual([]);
    expect(betFieldPoint({ derived_metrics: { bet_suggestion: MIXED, global_status: { eth_price_usd: BET_FIELD_V3.eth_price_usd } } }, 1)?.bets).toBe(2);
  });
});
