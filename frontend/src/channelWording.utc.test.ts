/**
 * The channel chart's time labels are UTC wherever the page is read (#200).
 *
 * This file moves the test process off UTC before any date is made, so that a label built
 * from local time fails here on a UTC machine too (CI runs in UTC, where local time and
 * UTC are the same and such a mistake cannot show). The first test checks that the move
 * took: if the runtime ever ignores it, that test fails instead of the others passing
 * for nothing.
 */
import { describe, expect, it } from 'vitest';

// The project has no @types/node; Vitest runs in Node.
declare const process: { env: Record<string, string | undefined> };

process.env.TZ = 'Pacific/Kiritimati'; // UTC+14, no daylight saving: the local day is ahead of UTC from 10:00Z on.

const { channelBreakList, channelGapCaption, channelTickLabel, utcDay, utcStamp } = await import('./channelWording');
const { channelChartModel, HOUR_MS } = await import('./structuralChannels');
const { STRUCTURAL_CHANNELS_GOLDEN: G } = await import('./structuralChannels.fixture');

const at = (s: string) => Date.parse(s);

describe('the channel labels are UTC, tested 14 hours east of it', () => {
  it('this process is not in UTC', () => {
    const t = new Date(at('2026-12-17T20:00:00Z'));
    expect(t.getTimezoneOffset()).toBe(-14 * 60);
    expect([t.getDate(), t.getHours()]).toEqual([18, 10]);
    expect([t.getUTCDate(), t.getUTCHours()]).toEqual([17, 20]);
  });

  it('a day and a stamp are the UTC day and hour', () => {
    expect(utcDay(at('2026-12-17T20:00:00Z'))).toBe('Dec 17');
    expect(utcStamp(at('2026-12-17T20:00:00Z'))).toBe('Dec 17 20:00');
    expect(utcStamp(at('2026-12-31T23:00:00Z'))).toBe('Dec 31 23:00');
    expect(utcDay(at('2027-01-01T00:00:00Z'))).toBe('Jan 1');
  });

  it('an axis tick is a UTC day at UTC midnight and a UTC hour otherwise', () => {
    expect(channelTickLabel(at('2026-12-18T00:00:00Z'), 24 * HOUR_MS)).toBe('Dec 18');
    expect(channelTickLabel(at('2026-12-03T00:00:00Z'), 6 * HOUR_MS)).toBe('Dec 3');
    expect(channelTickLabel(at('2026-12-02T12:00:00Z'), 6 * HOUR_MS)).toBe('12:00');
    expect(channelTickLabel(at('2026-12-02T06:00:00Z'), 6 * HOUR_MS, true)).toBe('Dec 2 06:00');
    // 10:00Z is local midnight here: still an hour, not a day.
    expect(channelTickLabel(at('2026-12-02T10:00:00Z'), 2 * HOUR_MS)).toBe('10:00');
    const m = channelChartModel(G.rule_on_2_2)!;
    expect(m.xTicks.map((t) => channelTickLabel(t, m.xStepMs))).toEqual(['Dec 18', 'Dec 19', 'Dec 20', 'Dec 21', 'Dec 22', 'Dec 23', 'Dec 24']);
  });

  it('the breaks and the gap are named in UTC', () => {
    expect(channelBreakList(G.rule_on_2_2)).toEqual([
      'Dec 17 20:00 (above the band)',
      'Dec 19 16:00 (above the band)',
      'Dec 20 22:00 (above the band)',
      'Dec 22 22:00 (above the band)',
      'Dec 23 17:00 (below the band)',
    ]);
    const gap = channelChartModel(G.with_gap_through_2026_12_14)!.gaps;
    expect(channelGapCaption(gap)).toContain('(Dec 10 19:00 – Dec 11 14:00)');
  });
});
