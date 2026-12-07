/**
 * Static renders of the below-the-ladder-bottom card (#198) and the ×k label on the
 * REBUILD LP TRANCHES card, from the worker's block for 2026-12-06T05:50:06Z.
 */
import { describe, it, expect } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { BelowBottomCard } from './BelowBottomCard';
import { AccumulationPlanPanel } from './AccumulationPlanPanel';
import {
  BELOW_BOTTOM_2026_12_06,
  BELOW_BOTTOM_REANCHORED_0006,
  LP_REBUILD_2026_12_06,
  LP_REBUILD_REANCHORED_0006,
} from '../belowBottom.fixture';
import { LpRebuildSteps } from './LpRebuildSteps';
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

  it('states each range’s room below spot, and that no range is re-anchored while the setting is unset', () => {
    const t = text(renderToStaticMarkup(<BelowBottomCard belowBottom={BELOW_BOTTOM_2026_12_06} />));
    expect(t).toContain('room below spot 42.7% · USDC 32.0% at spot');
    expect(t).toContain('operator_profile.below_bottom.min_room_below_pct is not set, so no range is re-anchored');
    expect(t).toContain('The reanchor rule is off until set: operator_profile.below_bottom.min_room_below_pct.');
    expect(t).not.toContain('OPEN NEW POSITION');
  });

  it('shows the re-anchored range at $0.006 with min_room_below_pct 20, with its new-position link', () => {
    const html = renderToStaticMarkup(<BelowBottomCard belowBottom={BELOW_BOTTOM_REANCHORED_0006} />);
    const t = text(html);
    expect(t).toContain('room below spot 8.3% · USDC 6.4% at spot');
    expect(t).toContain('opens a new position instead: ticks 267300 to 287700 (tick spacing 300), $0.00320607 to $0.02465409');
    expect(t).toContain('It opens a new position (a new NFT); NockNock signs nothing and picks the new position up from the chain afterwards.');
    expect(t).toContain('OPEN NEW POSITION IN UNISWAP WEB APP ↗');
    expect(html).toContain('href="https://app.uniswap.org/positions/add/new?');
    expect(t).toContain('new v4 USDC/NOCK 3.00% position, ticks 267300 to 287700 (re-anchored from #3163450): 49428 NOCK needs $590.46 USDC at the bottom');
  });

  it('lists the re-anchored deposit as a new position, never as the old NFT', () => {
    const html = renderToStaticMarkup(<LpRebuildSteps lp={LP_REBUILD_REANCHORED_0006} />);
    const t = text(html);
    expect(t).toContain('new v4 USDC/NOCK 3.00% position, ticks 267300 to 287700 (re-anchored from #3163450)');
    expect(t).toContain('Add 157.45 USDC + 49,428 NOCK ($454.02');
    expect(t).toContain('Opens a new position (a new NFT).');
    expect(t).toContain('OPEN NEW POSITION IN UNISWAP WEB APP ↗');
    expect(html).not.toContain('positions/v4/base/3163450');
    // A suggestion with no link shows none.
    const noLink = structuredClone(LP_REBUILD_REANCHORED_0006);
    noLink.suggestions![0].url = '';
    const t2 = text(renderToStaticMarkup(<LpRebuildSteps lp={noLink} />));
    expect(t2).not.toContain('OPEN NEW POSITION');
    // The usual suggestion keeps its own link.
    expect(text(renderToStaticMarkup(<LpRebuildSteps lp={LP_REBUILD_2026_12_06} />))).toContain('OPEN POSITION IN UNISWAP WEB APP ↗');
  });
});
