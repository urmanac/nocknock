/**
 * Static render of the bet field (#196). Recharts draws nothing without a measured width,
 * so this checks the text the section states beside its graphs, on the live snapshot.
 */
import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { BetFieldLite, BetFieldSection, overTimeText } from './BetFieldSection';
import { BET_FIELD_HISTORY, BET_FIELD_LIVE, BET_FIELD_LIVE_DATA, BET_FIELD_LIVE_GENERATED_AT } from '../betField.fixture';

const NO_INPUT = /<input|<form|<select|<textarea|<button/;
// Measurements only: no advice. The heavy-side levels (#196) are stated by the worker,
// never as an instruction (betFieldHeavy.render.test.tsx).
const NOT_A_CALL = /\b(should|recommend|best|rebalance|you must|consider|withdraw|swap|liquidate|sell)\b/i;
const noBets = { derived_metrics: { bet_suggestion: { ...BET_FIELD_LIVE, bets: [] }, global_status: { eth_price_usd: '1455.68' } } };

describe('BetFieldSection (#196)', () => {
  it('the live field: ranges, split and history, as text beside the graphs', () => {
    const html = renderToStaticMarkup(
      <BetFieldSection data={BET_FIELD_LIVE_DATA} history={BET_FIELD_HISTORY} generatedAt={BET_FIELD_LIVE_GENERATED_AT} syncWindowSeconds={300} />,
    );
    expect(html).toContain('BET FIELD (WETH/NOCK BETS)');
    expect(html).toContain('#6556250: 128,645–139,359 NOCK per WETH · in range · $40.38');
    expect(html).toContain('#6543553: 145,046–157,126 NOCK per WETH · out of range · $39.12');
    expect(html).toContain('Pool price 136,245 NOCK per WETH at block 66916618 (the line).');
    expect(html).toContain('Field: 42.8% NOCK ($68.83), 57.2% WETH ($91.85), $160.68 in all.');
    expect(html).toContain('#6565296: 100.0% NOCK ($39.11), 0.0% WETH ($0.00), $39.11 in all.');
    expect(html).toContain("NOCK at the bet pool&#x27;s $0.01068429");
    expect(html).toContain('From the 16 stored snapshots the dashboard already loads for its charts, with no request of its own: 17 drawn;');
    expect(html).not.toMatch(NO_INPUT);
    expect(html).not.toMatch(NOT_A_CALL);
    expect(html).not.toContain('USD per NOCK');
  });

  it('with no bets it is one quiet line; without a bet card it is absent', () => {
    const html = renderToStaticMarkup(<BetFieldSection data={noBets} />);
    expect(html).toBe('<div id="bet-field" data-testid="bet-field-quiet" style="color:#8b949e;font-size:0.78rem;overflow-wrap:anywhere;min-width:0;margin:6px 0">Bet field: no bets counted this cycle.</div>');
    expect(renderToStaticMarkup(<BetFieldSection data={{ derived_metrics: {} }} />)).toBe('');
    expect(renderToStaticMarkup(<BetFieldLite data={noBets} />)).toContain('Bet field: no bets counted this cycle.');
    expect(renderToStaticMarkup(<BetFieldLite data={{ derived_metrics: {} }} />)).toBe('');
  });

  it('with no history it says nothing is drawn over time', () => {
    const html = renderToStaticMarkup(<BetFieldSection data={BET_FIELD_LIVE_DATA} generatedAt={BET_FIELD_LIVE_GENERATED_AT} />);
    expect(html).toContain('From the 0 stored snapshots the dashboard already loads for its charts, with no request of its own: fewer than two hold a bet field that can be valued, so nothing is drawn.');
    expect(overTimeText(1, 2, 1)).toContain('2 drawn; 1 gap with no snapshots.');
  });

  it('the phone: the field split as one compact bar and its line', () => {
    const html = renderToStaticMarkup(<BetFieldLite data={BET_FIELD_LIVE_DATA} />);
    expect(html).toContain('BET FIELD');
    expect(html).toContain('width:42.8');
    expect(html).toContain('Field: 42.8% NOCK ($68.83), 57.2% WETH ($91.85), $160.68 in all.');
    expect(html).not.toContain('NOCK per WETH');
    expect(html).not.toMatch(NO_INPUT);
    expect(html).not.toMatch(NOT_A_CALL);
  });
});
