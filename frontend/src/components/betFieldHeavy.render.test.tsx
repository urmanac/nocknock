/**
 * The bet field's heavy-side levels (#196) on real data: the worker's states copied in
 * betFieldHeavy.fixture.ts. The crossing is a top-of-page event for one cycle; every other
 * state is the section's quiet line. No state's text says what to do.
 */
import { describe, expect, it } from 'vitest';
import { existsSync, readFileSync } from 'node:fs';
import { renderToStaticMarkup } from 'react-dom/server';
import { BetFieldLite, BetFieldSection } from './BetFieldSection';
import { TopOfPageEvents, TopOfPageLiteEvents } from './TopOfPage';
import { EventAnchors } from './EventAnchors';
import { BET_FIELD_HEAVY_GOLDEN, heavyState, type HeavySideState } from '../betFieldHeavy.fixture';
import { BET_FIELD_LIVE } from '../betField.fixture';
import { heavyLevels, heavyLevelsText, heavySideOf } from '../betField';
import { EVENT_CARDS, anchorId, stripRenders, type SnapshotEvent } from '../events';

const ADVICE_WORDS = /\b(should|recommend|best|liquidate|sell|consider|withdraw|swap|rebalance|you must|pull now)\b/i;
/** The worker's sentences: no advice word and no exclamation mark. */
const ADVICE = /\b(should|recommend|best|liquidate|sell|consider|withdraw|swap|rebalance|you must|pull now)\b|!/i;
const NO_INPUT = /<input|<form|<select|<textarea|<button/;

/** The live snapshot with one state's heavy-side block on its card. */
function dataWith(s: HeavySideState) {
  return { derived_metrics: { bet_suggestion: { ...BET_FIELD_LIVE, heavy_side: s.heavy_side }, global_status: { eth_price_usd: '1455.68' } } };
}

/** The event as events_block finishes it: its anchor and since. */
function finished(e: SnapshotEvent): SnapshotEvent {
  const slug = e.id.replace(/[^A-Za-z0-9]/g, '-').toLowerCase();
  return { ...e, deep_link: `#event-${slug}`, since: '2026-12-06T16:15:10Z' };
}

describe('the heavy-side levels (#196): the fixture', () => {
  it('is the worker golden file', () => {
    const golden = new URL('../../../ingestion-worker/testdata/bets/golden_bet_field_heavy_side.json', import.meta.url);
    if (existsSync(golden)) expect(BET_FIELD_HEAVY_GOLDEN).toEqual(JSON.parse(readFileSync(golden, 'utf8')));
    expect(BET_FIELD_HEAVY_GOLDEN.states.length).toBe(7);
  });

  it('reads the levels only from a valid list', () => {
    expect(heavyLevels(heavyState('live after 2026-12-05 11:52, the operator').heavy_side)).toEqual([60, 65, 70, 75, 80]);
    expect(heavyLevels(heavyState('live, levels [50]').heavy_side)).toEqual([]);
    expect(heavyLevels(heavyState('live, no levels set').heavy_side)).toEqual([]);
    expect(heavyLevelsText([60, 65, 70, 75, 80])).toBe('Your heavy-side levels 60, 65, 70, 75 and 80% of either side (the dashed lines).');
    expect(heavyLevelsText([56])).toBe('Your heavy-side level 56% of either side (the dashed lines).');
    expect(heavySideOf(BET_FIELD_LIVE)).toBeNull();
  });
});

describe('the quiet line in the bet field section', () => {
  it('in a band: the split and the next levels, no event at the top', () => {
    const s = heavyState('live after 2026-12-05 11:52, the operator');
    const html = renderToStaticMarkup(<BetFieldSection data={dataWith(s)} />);
    expect(html).toContain('id="bet-field"');
    expect(html).toContain('data-status="in_band"');
    expect(html).toContain('Bet field: 42.8% NOCK, 57.2% WETH; next levels 60% WETH (up) and 60% NOCK (the other side).');
    expect(html).toContain('Your heavy-side levels 60, 65, 70, 75 and 80% of either side (the dashed lines).');
    expect(html).toContain('always 100% one side');
    expect(s.event!.tier).toBe('quiet');
    expect(renderToStaticMarkup(<TopOfPageEvents data={{ derived_metrics: { events: [finished(s.event!)] } }} syncStatus="fresh" />)).toBe('');
  });

  it('with no levels set, it says none is configured', () => {
    const html = renderToStaticMarkup(<BetFieldSection data={dataWith(heavyState('live, no levels set'))} />);
    expect(html).toContain('Bet field: 42.8% NOCK, 57.2% WETH; no heavy-side levels are configured (operator_profile.nock_bets.heavy_side_levels_pct).');
    expect(html).not.toContain('dashed lines');
  });

  it('an invalid list is stated and draws no level', () => {
    const html = renderToStaticMarkup(<BetFieldSection data={dataWith(heavyState('live, levels [50]'))} />);
    expect(html).toContain('must list levels above 50 and at most 100; got 50 in [50], so no heavy-side rule applies.');
    expect(html).not.toContain('dashed lines');
  });

  it('with the previous share unknown, it says why', () => {
    const html = renderToStaticMarkup(<BetFieldSection data={dataWith(heavyState('2026-12-04 11:59 to 17:59'))} />);
    expect(html).toContain('no crossing is measured this cycle: the previous snapshot counted no bets.');
  });

  it('the phone shows the same sentence under its bar', () => {
    const html = renderToStaticMarkup(<BetFieldLite data={dataWith(heavyState('live after 2026-12-05 11:52, the operator'))} />);
    expect(html).toContain('id="bet-field"');
    expect(html).toContain('next levels 60% WETH (up) and 60% NOCK (the other side).');
    expect(html).not.toMatch(NO_INPUT);
  });
});

describe('a crossing: a top-of-page event for one cycle', () => {
  it('a rise, at the top with the bets holding the side and an in-page link to the bet field', () => {
    const s = heavyState('live after 2026-12-05 11:52, a level at 56');
    const e = finished(s.event!);
    expect(e.tier).toBe('top');
    expect(stripRenders(e)).toBe(true);
    expect(e.push).toBe('Bet field rose past 56% WETH: now 57.2% WETH ($91.85 WETH, $68.83 NOCK) at block 66916618; it was 55.2% at block 66405877.');
    const html = renderToStaticMarkup(<TopOfPageEvents data={{ derived_metrics: { events: [e] } }} syncStatus="fresh" />);
    expect(html).toContain('id="event-bet-field-rose-weth-56"');
    expect(html).toContain('BET FIELD');
    expect(html).toContain('Bets holding WETH: #6543553 $39.12 WETH of $39.12; #6556250 $11.75 WETH of $41.47; #6727969 $40.98 WETH of $40.98.');
    // The link stays on the page, to the section.
    expect(html).toContain('<a href="#bet-field" style=');
    expect(html).not.toContain('href="#bet-field" target');
    expect(html).not.toContain('Would sign');
    const lite = renderToStaticMarkup(<TopOfPageLiteEvents data={{ derived_metrics: { events: [e] } }} syncStatus="fresh" />);
    expect(lite).toContain('TOP OF PAGE');
    expect(lite).toContain('Bet field rose past 56% WETH');
    // The section shows the crossing in amber.
    const section = renderToStaticMarkup(<BetFieldSection data={dataWith(s)} />);
    expect(section).toContain('data-status="crossed"');
    expect(section).toContain('Bet field rose past 56% WETH');
  });

  it('several levels, and a fall', () => {
    expect(heavyState('2026-12-02 to 2026-12-03').event!.push).toBe(
      'Bet field rose past 65% NOCK: now 66.6% NOCK ($118.79 NOCK, $59.50 WETH) at block 65543889; it was 40.1% at block 65110994. 2 levels crossed: 60% and 65% NOCK.',
    );
    expect(heavyState('2026-12-04 19:09 to 20:59').event!.push).toBe(
      'Bet field fell back below 70% NOCK: now 69.9% NOCK ($27.46 NOCK, $11.80 WETH) at block 66137888; it was 100.0% at block 66104889. 3 levels crossed: 80%, 75% and 70% NOCK.',
    );
  });

  it('every event lands on one element, and the quiet ones beside the bet field', () => {
    for (const s of BET_FIELD_HEAVY_GOLDEN.states) {
      if (!s.event) continue;
      const e = finished(s.event);
      expect(EVENT_CARDS as readonly string[]).toContain(e.card);
      const page = [
        renderToStaticMarkup(<TopOfPageEvents data={{ derived_metrics: { events: [e] } }} syncStatus="fresh" />),
        ...EVENT_CARDS.map((c) => renderToStaticMarkup(<EventAnchors events={[e]} card={c} />)),
      ].join('');
      expect(page.split(`id="${anchorId(e)}"`).length - 1, e.id).toBe(1);
    }
  });
});

describe('no state says what to do', () => {
  it('in any state, on the dashboard, the phone and the top of the page', () => {
    for (const s of BET_FIELD_HEAVY_GOLDEN.states) {
      const texts = [s.heavy_side.text, s.heavy_side.statement, s.heavy_side.field_only_note, s.event?.text ?? '', s.event?.what_changed ?? '', s.event?.push ?? ''];
      for (const t of texts) expect(t, s.name).not.toMatch(ADVICE);
      const html =
        renderToStaticMarkup(<BetFieldSection data={dataWith(s)} />) +
        renderToStaticMarkup(<BetFieldLite data={dataWith(s)} />) +
        (s.event ? renderToStaticMarkup(<TopOfPageEvents data={{ derived_metrics: { events: [finished(s.event)] } }} syncStatus="fresh" />) : '');
      expect(html, s.name).not.toMatch(ADVICE_WORDS);
      expect(html, s.name).not.toMatch(NO_INPUT);
    }
  });
});
