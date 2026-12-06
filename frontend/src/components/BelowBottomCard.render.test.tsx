/**
 * Static renders of the below-the-ladder-bottom card (#198) and the ×k label on the
 * REBUILD LP TRANCHES card, from the worker's block for 2026-12-06T05:50:06Z.
 */
import { describe, it, expect } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { BelowBottomCard } from './BelowBottomCard';
import { AccumulationPlanPanel } from './AccumulationPlanPanel';
import { BELOW_BOTTOM_2026_12_06, LP_REBUILD_2026_12_06 } from '../belowBottom.fixture';
import type { BelowBottom } from '../belowBottom';

const text = (html: string) =>
  html.replace(/<[^>]+>/g, '').replace(/&#x27;/g, "'").replace(/&amp;/g, '&').replace(/&quot;/g, '"');

describe('BelowBottomCard', () => {
  it('states the stretch, the double, the buy and the signals', () => {
    const t = text(renderToStaticMarkup(<BelowBottomCard belowBottom={BELOW_BOTTOM_2026_12_06} />));
    expect(t).toContain('BELOW THE LADDER BOTTOM');
    expect(t).toContain('NOCK $0.009598 is below your $0.010000 ladder bottom');
    expect(t).toContain('LP tranches: ×2 of the usual ($1287.22 of deposits instead of $643.60).');
    expect(t).toContain('Buy NOCK with the USDC saved: $47.52, about 4951 NOCK at $0.009598.');
    expect(t).toContain('Saved by waiting: $47.52.');
    expect(t).toContain('A statement of the rule; NockNock signs nothing.');
    expect(t).toContain('Signals: NOCK $0.009598: no new 72 h low for 11 h');
    expect(t).toContain('never change an amount or the directive');
    expect(t).not.toContain('Signals: Signals:');
  });

  it('says why nothing is sized when the standing reserve is invalid', () => {
    const invalid: BelowBottom = structuredClone(BELOW_BOTTOM_2026_12_06);
    invalid.double = {
      ...invalid.double!,
      status: 'reserve_invalid',
      label: null,
      text: 'The double is not sized: operator_profile.cash_reserve_usdc must be zero or positive. The usual LP tranche suggestion stands as the usual rule sizes it; only the doubled part and the buy with the USDC saved wait until the reserve is valid (an invalid reserve is never read as no reserve).',
    };
    invalid.buy = null;
    const t = text(renderToStaticMarkup(<BelowBottomCard belowBottom={invalid} />));
    expect(t).toContain('LP tranches: The double is not sized: operator_profile.cash_reserve_usdc must be zero or positive. The usual LP tranche suggestion stands');
    expect(t).not.toContain('×2');
    expect(t).not.toContain('Buy NOCK with the USDC saved');
  });

  it('renders nothing without the block, and names a missing setting', () => {
    expect(renderToStaticMarkup(<BelowBottomCard belowBottom={null} />)).toBe('');
    const off: BelowBottom = {
      ...structuredClone(BELOW_BOTTOM_2026_12_06),
      below: false,
      alert: null,
      double: null,
      buy: null,
      signals: null,
      rules: [
        {
          rule: 'alert',
          status: 'off',
          missing: ['operator_profile.below_bottom.rearm_hours_above'],
          invalid: [],
          text: 'The alert rule is off until set: operator_profile.below_bottom.rearm_hours_above.',
        },
      ],
    };
    const t = text(renderToStaticMarkup(<BelowBottomCard belowBottom={off} />));
    expect(t).toContain('operator_profile.below_bottom.rearm_hours_above');
    expect(t).not.toContain('LP tranches');
  });

  it('labels REBUILD LP TRANCHES with the multiple, and only when the double sized it', () => {
    const t = text(
      renderToStaticMarkup(<AccumulationPlanPanel plan={null} lpRebuild={LP_REBUILD_2026_12_06} belowBottom={BELOW_BOTTOM_2026_12_06} />),
    );
    expect(t).toContain('REBUILD LP TRANCHES · ×2 of the usual');
    expect(t.indexOf('BELOW THE LADDER BOTTOM')).toBeLessThan(t.indexOf('REBUILD LP TRANCHES'));
    const plain = text(renderToStaticMarkup(<AccumulationPlanPanel plan={null} lpRebuild={LP_REBUILD_2026_12_06} />));
    expect(plain).toContain('REBUILD LP TRANCHES');
    expect(plain).not.toContain('×2');
    expect(plain).not.toContain('BELOW THE LADDER BOTTOM');
  });
});
