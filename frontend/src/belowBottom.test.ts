import { describe, it, expect } from 'vitest';
import {
  belowBottomOf,
  belowBottomVisible,
  buyLine,
  doubleLabel,
  limitedByText,
  roomFigures,
  roomRows,
  rulesOff,
  savedLine,
  type BelowBottom,
} from './belowBottom';
import { BELOW_BOTTOM_2026_12_06, BELOW_BOTTOM_EVENTS_2026_12_06, BELOW_BOTTOM_REANCHORED_0006 } from './belowBottom.fixture';
import { stripRenders, tierTone } from './events';

const real = BELOW_BOTTOM_2026_12_06;
const copy = (over: Partial<BelowBottom> = {}): BelowBottom => ({ ...structuredClone(real), ...over });

describe('below the ladder bottom (#198)', () => {
  it('reads the block only when the worker published one', () => {
    expect(belowBottomOf({ derived_metrics: { below_bottom: real } })).toBe(real);
    expect(belowBottomOf({ derived_metrics: {} })).toBeNull();
    expect(belowBottomOf(null)).toBeNull();
  });

  it('labels the doubled tranches with the worker’s own words', () => {
    expect(doubleLabel(real)).toBe('×2 of the usual');
    const limited = copy();
    limited.double = { ...limited.double!, label: '×1.3: limited by USDC', limited_by: 'usdc' };
    expect(doubleLabel(limited)).toBe('×1.3: limited by USDC');
    const above = copy({ below: false });
    above.double = { ...above.double!, status: 'not_below', label: null };
    expect(doubleLabel(above)).toBeNull();
    expect(limitedByText('usdc')).toBe('USDC');
    expect(limitedByText('nock')).toBe('NOCK above the floor');
    expect(limitedByText('usdc_and_nock')).toBe('USDC and NOCK above the floor');
    expect(limitedByText(null)).toBeNull();
  });

  it('states the buy with the USDC saved, from the worker’s figures', () => {
    expect(buyLine(real)).toBe('Buy NOCK with the USDC saved: $47.52, about 4951 NOCK at $0.009598.');
    expect(savedLine(real.buy!.ranges[0])).toBe(
      'v4 USDC/NOCK 3.00% #3163450: 45609 NOCK needs $232.59 USDC at the bottom, $205.86 at spot: $26.73 saved.',
    );
    const saved = real.buy!.ranges.reduce((s, r) => s + parseFloat(r.saved_usdc ?? '0'), 0);
    expect(saved.toFixed(2)).toBe(real.buy!.saved_usdc);
    const capped = copy();
    capped.buy = { ...capped.buy!, limited_by: 'usdc_left', buy_usdc: '10.00', usdc_left_after_tranches: '10.00' };
    expect(buyLine(capped)).toContain('(capped by the $10.00 left after the deposits)');
    expect(buyLine(copy({ buy: null }))).toBeNull();
  });

  it('shows nothing above the bottom with every rule on and no episode open', () => {
    expect(belowBottomVisible(real)).toBe(true);
    // The recorded block leaves the reanchor rule off (min_room_below_pct unset): that alone
    // keeps the card up, naming the setting.
    const waiting = copy({ below: false, alert: { ...real.alert!, active: false, armed: true, episode_started_at: null } });
    expect(belowBottomVisible(waiting)).toBe(true);
    const quiet = { ...waiting, rules: waiting.rules.map((r) => ({ ...r, status: 'on', missing: [] })) };
    expect(belowBottomVisible(quiet)).toBe(false);
    expect(belowBottomVisible(null)).toBe(false);
  });

  it('names the setting a rule waits on', () => {
    const off = copy();
    off.rules = off.rules.map((r) =>
      r.rule === 'signals'
        ? {
            ...r,
            status: 'off',
            missing: ['operator_profile.below_bottom.lookback_hours'],
            text: 'The signals rule is off until set: operator_profile.below_bottom.lookback_hours.',
          }
        : r,
    );
    expect(rulesOff(off).map((r) => r.missing)).toEqual([
      ['operator_profile.below_bottom.min_room_below_pct'],
      ['operator_profile.below_bottom.lookback_hours'],
    ]);
    expect(belowBottomVisible({ ...off, below: false, alert: { ...real.alert!, armed: true } })).toBe(true);
    expect(rulesOff(real).map((r) => [r.rule, r.missing])).toEqual([['reanchor', ['operator_profile.below_bottom.min_room_below_pct']]]);
  });

  it('puts the alert at the top of the page, on the accumulation plan card', () => {
    const e = BELOW_BOTTOM_EVENTS_2026_12_06.find((x) => x.id === 'below_bottom')!;
    expect(e.tier).toBe('top');
    expect(e.card).toBe('accumulation_plan');
    expect(stripRenders(e)).toBe(true);
    expect(tierTone(e)).toBe('maintenance');
    expect(e.text).toContain('LP tranches: ×2 of the usual');
  });

  it('reads each range’s room below spot from the worker, only while the double sized the deposits', () => {
    expect(roomRows(real).map((r) => [r.room_below_pct, r.usdc_share_pct, r.status])).toEqual([['42.7', '32.0', 'kept']]);
    expect(roomFigures(roomRows(real)[0])).toBe('room below spot 42.7% · USDC 32.0% at spot');
    const re = roomRows(BELOW_BOTTOM_REANCHORED_0006)[0];
    expect(re.status).toBe('reanchored');
    expect([re.reanchor?.tick_lower, re.reanchor?.tick_upper, re.reanchor?.lower_multiple, re.reanchor?.upper_multiple]).toEqual([
      267300, 287700, '0.550148', '4.105518',
    ]);
    expect(BELOW_BOTTOM_REANCHORED_0006.double?.min_room_below_pct).toBe('20');
    expect(roomFigures({ ...re, in_range: false, room_below_pct: '0.0', usdc_share_pct: null })).toBe(
      'room below spot 0.0% · USDC share not priced · out of range',
    );
    const above = copy();
    above.double = { ...above.double!, status: 'not_below' };
    expect(roomRows(above)).toEqual([]);
    expect(roomRows(null)).toEqual([]);
  });
});
