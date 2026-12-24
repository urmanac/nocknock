/**
 * The structural channels chart as data and words (#200), on the worker's golden: every
 * stored NOCK price of 2026-12-02..23 through the worker's own code. Nothing here is typed
 * by hand except three overrides that are named where they are made.
 */
import { describe, expect, it } from 'vitest';
import { existsSync, readFileSync } from 'node:fs';
import { STRUCTURAL_CHANNELS_GOLDEN as G } from './structuralChannels.fixture';
import {
  CHANNEL_SERIES,
  HOUR_MS,
  channelChartModel,
  channelRowAt,
  channelViewKind,
  endedChannels,
  gapText,
  liveChannel,
  niceAxis,
  structuralChannelsOf,
  timeTicks,
  type ChannelChartRow,
} from './structuralChannels';
import {
  CHANNEL_CAPTION,
  CHANNEL_MEASUREMENT_LINE,
  CHANNEL_PANEL_TITLE,
  channelBreakGlyph,
  channelBreakList,
  channelCountLine,
  channelGapCaption,
  channelLegend,
  channelRuleLine,
  channelSettledLine,
  channelStatusLine,
  channelBreakCheckLine,
  channelTickLabel,
  channelTooltipLines,
  nockUsd,
  utcStamp,
} from './channelWording';
import { isGapRow } from './timeline';
import type { StructuralChannels } from './types/snapshot';

const ON = G.rule_on_2_2;
const OFF = G.rule_off;
const STORED = G.stored_row_rule_on_2_2;
const FEW = G.insufficient_19_closes;
const UNREAD = G.unavailable;
const GAP = G.with_gap_through_2026_12_14;
const at = (s: string) => Date.parse(s);

/** A block from before #200's channels: three points of total portfolio value (2026-12-06, the old golden). */
const BEFORE: StructuralChannels = {
  channels: [
    {
      start_time: '2026-12-06T11:40:00Z',
      end_time: null,
      center_line: [{ time: '2026-12-06T11:40:00Z', value: '2411.88' }, { time: '2026-12-06T11:45:00Z', value: '2413.12' }, { time: '2026-12-06T11:50:00Z', value: '2414.38' }],
      upper_1sd: [{ time: '2026-12-06T11:40:00Z', value: '2419.09' }, { time: '2026-12-06T11:45:00Z', value: '2420.32' }, { time: '2026-12-06T11:50:00Z', value: '2421.59' }],
      lower_1sd: [{ time: '2026-12-06T11:40:00Z', value: '2404.67' }, { time: '2026-12-06T11:45:00Z', value: '2405.92' }, { time: '2026-12-06T11:50:00Z', value: '2407.17' }],
      upper_2sd: [{ time: '2026-12-06T11:40:00Z', value: '2426.30' }, { time: '2026-12-06T11:45:00Z', value: '2427.52' }, { time: '2026-12-06T11:50:00Z', value: '2428.80' }],
      lower_2sd: [{ time: '2026-12-06T11:40:00Z', value: '2397.46' }, { time: '2026-12-06T11:45:00Z', value: '2398.72' }, { time: '2026-12-06T11:50:00Z', value: '2399.96' }],
      is_active: true,
      break_point: '2026-12-06T11:50:00Z',
    },
  ],
};

const realRows = (block: StructuralChannels) => channelChartModel(block)!.rows.filter((r) => !isGapRow(r)) as ChannelChartRow[];

describe('the fixture is the worker\'s golden', () => {
  it('equals ingestion-worker/testdata/structural_channels/golden_channels.json', () => {
    const golden = new URL('../../ingestion-worker/testdata/structural_channels/golden_channels.json', import.meta.url);
    if (!existsSync(golden)) return;
    expect(G).toEqual(JSON.parse(readFileSync(golden, 'utf8')));
  });

  it('is NOCK hourly closes in every state, with the rule stated', () => {
    for (const block of [ON, OFF, STORED, FEW, UNREAD, GAP]) expect(block.series).toBe(CHANNEL_SERIES);
    expect([ON, OFF, STORED, FEW, UNREAD, GAP].map((b) => b.status)).toEqual(['measured', 'measured', 'measured', 'insufficient', 'unavailable', 'measured']);
    expect([ON, OFF, STORED, FEW, UNREAD, GAP].map((b) => b.break_rule?.state)).toEqual(['on', 'off', 'on', 'on', 'on', 'on']);
    expect(ON.break_rule).toMatchObject({ band_sigma: 2, closes_outside: 2 });
    expect(OFF.break_rule).toMatchObject({ band_sigma: null, closes_outside: null });
    expect(ON.window).toMatchObject({ loaded_hours: 336, published_hours: 168, closes_published: 168, settled: true });
    expect(OFF.window?.settled).toBeNull();
    expect(structuralChannelsOf({ derived_metrics: { structural_channels: ON } })).toBe(ON);
    expect(structuralChannelsOf({ structural_channels: OFF })).toBe(OFF);
    expect(structuralChannelsOf({ derived_metrics: {} })).toBeNull();
    expect(structuralChannelsOf(null)).toBeNull();
  });
});

describe('what there is to show', () => {
  it('tells the six states apart', () => {
    expect(channelViewKind(ON)).toBe('measured');
    expect(channelViewKind(OFF)).toBe('measured');
    expect(channelViewKind(GAP)).toBe('measured');
    expect(channelViewKind(STORED)).toBe('stored_row');
    expect(channelViewKind(FEW)).toBe('insufficient');
    expect(channelViewKind(UNREAD)).toBe('unavailable');
    expect(channelViewKind(BEFORE)).toBe('before_hourly_closes');
    expect(channelViewKind({ channels: [] })).toBe('before_hourly_closes');
    expect(channelViewKind(null)).toBe('absent');
  });

  it('"no break measured" is not "measured, none found"', () => {
    // Rule off: nothing ended, and nothing was tested.
    expect(endedChannels(OFF)).toEqual([]);
    expect(OFF.channels).toHaveLength(1);
    expect(channelCountLine(OFF)).toBe('So the one channel never ends. That is not a finding that no break happened: nothing was tested.');
    // Rule on, one channel that did not end: a finding. The live channel of the golden,
    // alone, is such a block (an override: the golden's own week has five breaks).
    const quiet: StructuralChannels = { ...ON, channels: [ON.channels[5]] };
    expect(endedChannels(quiet)).toEqual([]);
    expect(channelCountLine(quiet)).toBe(
      'Measured, none found: no channel ended in the 168 hours published. The live channel holds 8 closes and is not tested until it holds 20.',
    );
    // A break_point is read only with the rule on: an old block carries a time there every cycle.
    expect(endedChannels(BEFORE)).toEqual([]);
    expect(endedChannels({ ...OFF, channels: [{ ...OFF.channels[0], is_active: false, break_point: '2026-12-20T00:00:00+00:00' }] })).toEqual([]);
  });

  it('the ended channels and the live one, rule on', () => {
    expect(endedChannels(ON).map((c) => [c.break_point, c.break_side])).toEqual([
      ['2026-12-17T20:00:00+00:00', 'above'],
      ['2026-12-19T16:00:00+00:00', 'above'],
      ['2026-12-20T22:00:00+00:00', 'above'],
      ['2026-12-22T22:00:00+00:00', 'above'],
      ['2026-12-23T17:00:00+00:00', 'below'],
    ]);
    expect(liveChannel(ON)).toBe(ON.channels[5]);
    expect(liveChannel(OFF)).toBe(OFF.channels[0]);
    expect(liveChannel(UNREAD)).toBeNull();
    // A stored row keeps the times, so the breaks are still named.
    expect(endedChannels(STORED)).toHaveLength(5);
  });
});

describe('the chart model: one axis, USD per NOCK', () => {
  it('rule on: 168 closes, six channels, each ghost ending at its break close', () => {
    const m = channelChartModel(ON)!;
    expect(m.closeCount).toBe(168);
    expect(m.rows).toHaveLength(168);
    expect(m.gaps).toEqual([]);
    expect(m.ruleSigma).toBe(2);
    expect(m.channels.map((c) => [c.live, c.points, c.startedBy])).toEqual([
      [false, 20, 'window'],
      [false, 45, 'break'],
      [false, 31, 'break'],
      [false, 49, 'break'],
      [false, 20, 'break'],
      [true, 8, 'break'],
    ]);
    // A ghost stops at its break; the next channel starts at that same close.
    m.channels.slice(0, 5).forEach((c, i) => {
      expect(c.endT).toBe(c.breakT);
      expect(m.channels[i + 1].startT).toBe(c.breakT);
    });
    expect(m.channels[5].breakT).toBeNull();
    expect(m.breaks.map((b) => [utcStamp(b.t), b.side, b.close])).toEqual([
      ['Dec 17 20:00', 'above', 0.011642],
      ['Dec 19 16:00', 'above', 0.010453],
      ['Dec 20 22:00', 'above', 0.011315],
      ['Dec 22 22:00', 'above', 0.010437],
      ['Dec 23 17:00', 'below', 0.010203],
    ]);
    // Each marker sits on the published close of that hour.
    for (const b of m.breaks) {
      expect(b.close).toBe(Number(ON.closes!.find((c) => at(c.time) === b.t)!.value));
    }
  });

  it('at a break close the row holds both channels: the one that ends and the one that starts', () => {
    const m = channelChartModel(ON)!;
    const row = channelRowAt(m, at('2026-12-19T16:00:00Z'))!;
    const [ending, starting] = [m.channels[1], m.channels[2]];
    expect(row.close).toBe(0.010453);
    expect(row[ending.meanKey]).toBe(0.0101475);
    expect(row[ending.band2Key]).toEqual([0.00997073, 0.01032427]);
    // The close is above the band it is tested against, which is why the channel ends.
    expect(row.close as number).toBeGreaterThan(row[ending.ruleUpperKey!] as number);
    // The new channel is the mean of one close: no width.
    expect(row[starting.meanKey]).toBe(0.010453);
    expect(row[starting.band1Key]).toEqual([0.010453, 0.010453]);
    expect(row[starting.band2Key]).toEqual([0.010453, 0.010453]);
    expect(row[starting.heldKey]).toBe(1);
    expect(row[ending.heldKey]).toBe(20);
    // An hour later only the new channel has a point.
    const next = channelRowAt(m, at('2026-12-19T17:00:00Z'))!;
    expect(next[ending.meanKey]).toBeUndefined();
    expect(next[starting.heldKey]).toBe(2);
  });

  it('the band the rule tests is drawn only from a channel\'s 20th close', () => {
    const m = channelChartModel(ON)!;
    const rows = realRows(ON);
    for (const c of m.channels) {
      const tested = rows.filter((r) => typeof r[c.ruleUpperKey!] === 'number');
      if (c.testedFromT === null) {
        // The live channel holds 8 closes: nothing of it is tested yet.
        expect(c.live).toBe(true);
        expect(tested).toHaveLength(0);
        continue;
      }
      expect(tested[0].t).toBe(c.testedFromT);
      expect(tested[tested.length - 1].t).toBe(c.endT);
      for (const r of tested) {
        // At 2 sigma it is the published 2 sigma band itself.
        expect([r[c.ruleLowerKey!], r[c.ruleUpperKey!]]).toEqual(r[c.band2Key]);
        expect(r[c.heldKey]).toBe(20);
      }
    }
    // A channel that started at a break is tested from its 20th point.
    expect(m.channels[1].testedFromT).toBe(m.channels[1].startT + 19 * HOUR_MS);
  });

  it('a sigma that is neither 1 nor 2 is drawn from the published lines (an override of the rule\'s echo)', () => {
    // The golden is the operator's 2 and 2. Only the echoed band_sigma is changed here, to
    // see the drawn band move: the channels are still those of 2 sigma.
    const m15 = channelChartModel({ ...ON, break_rule: { ...ON.break_rule!, band_sigma: 1.5 } })!;
    const m1 = channelChartModel({ ...ON, break_rule: { ...ON.break_rule!, band_sigma: 1 } })!;
    const c = m15.channels[1];
    const row = channelRowAt(m15, c.endT)!;
    const mean = row[c.meanKey] as number;
    const [l1, u1] = row[c.band1Key] as [number, number];
    expect(row[c.ruleUpperKey!]).toBeCloseTo(mean + 1.5 * (u1 - mean), 12);
    expect(row[c.ruleLowerKey!]).toBeCloseTo(mean - 1.5 * (u1 - mean), 12);
    const row1 = channelRowAt(m1, c.endT)!;
    expect([row1[c.ruleLowerKey!], row1[c.ruleUpperKey!]]).toEqual([l1, u1]);
    expect(channelLegend(m15).find((i) => i.id === 'rule')?.text).toBe("Band the rule tests (±1.5σ), from a channel's 20th close");
  });

  it('rule off: one channel over every close, no break, no tested band', () => {
    const m = channelChartModel(OFF)!;
    expect(m.channels).toHaveLength(1);
    expect(m.channels[0]).toMatchObject({ live: true, points: 168, breakT: null, ruleUpperKey: null, ruleLowerKey: null });
    expect(m.breaks).toEqual([]);
    expect(m.ruleSigma).toBeNull();
    expect(realRows(OFF).every((r) => typeof r.m0 === 'number' && Array.isArray(r.b0))).toBe(true);
    // The same closes either way.
    expect(realRows(OFF).map((r) => r.close)).toEqual(realRows(ON).map((r) => r.close));
  });

  it('the axis is the NOCK price: ticks on a 1-2-5 step that hold every close and band', () => {
    for (const block of [ON, OFF]) {
      const m = channelChartModel(block)!;
      expect(m.yDomain).toEqual([0.0095, 0.012]);
      expect(m.yTicks).toEqual([0.0095, 0.01, 0.0105, 0.011, 0.0115, 0.012]);
      expect(m.yDecimals).toBe(4);
      for (const r of realRows(block)) {
        expect(r.close as number).toBeGreaterThanOrEqual(m.yDomain[0]);
        expect(r.close as number).toBeLessThanOrEqual(m.yDomain[1]);
        for (const c of m.channels) {
          const band = r[c.band2Key] as [number, number] | undefined;
          if (!band) continue;
          expect(band[0]).toBeGreaterThanOrEqual(m.yDomain[0]);
          expect(band[1]).toBeLessThanOrEqual(m.yDomain[1]);
        }
      }
    }
    expect(niceAxis(0.009736, 0.011642)).toEqual({ domain: [0.0095, 0.012], ticks: [0.0095, 0.01, 0.0105, 0.011, 0.0115, 0.012], decimals: 4 });
    expect(niceAxis(0.0113, 0.0149).ticks).toEqual([0.011, 0.012, 0.013, 0.014, 0.015]);
    // A flat series is not drawn on the frame, and its labels still differ.
    const flat = niceAxis(0.01, 0.01);
    expect(flat.domain[0]).toBeLessThan(0.01);
    expect(flat.domain[1]).toBeGreaterThan(0.01);
    expect(flat.decimals).toBe(5);
    expect(new Set(flat.ticks.map((t) => t.toFixed(flat.decimals))).size).toBe(flat.ticks.length);
    expect(niceAxis(NaN, 1).ticks).toEqual([0, 1]);
  });

  it('the axis holds the bands where they reach past every close (the gap week), with or without a tested band', () => {
    // 2026-12-07..14: the closes run from $0.011252 to $0.013526, and the 2σ bands from
    // $0.01022138 (a channel's 6th close, before it is tested) to $0.01452354. The closes
    // alone would be an axis from $0.011 to $0.014.
    const closes = realRows(GAP).map((r) => r.close as number);
    expect([Math.min(...closes), Math.max(...closes)]).toEqual([0.011252, 0.013526]);
    expect(niceAxis(Math.min(...closes), Math.max(...closes)).domain).toEqual([0.011, 0.014]);
    // The same week with the rule's echo off (set on the golden): no tested band is drawn,
    // so the 2σ wash alone has to hold the axis open.
    const ruleOff: StructuralChannels = { ...GAP, break_rule: OFF.break_rule };
    for (const block of [GAP, ruleOff]) {
      const m = channelChartModel(block)!;
      expect(m.yDomain).toEqual([0.01, 0.015]);
      const bands = realRows(block).flatMap((r) => m.channels.flatMap((c) => (Array.isArray(r[c.band2Key]) ? (r[c.band2Key] as number[]) : [])));
      expect([Math.min(...bands), Math.max(...bands)]).toEqual([0.01022138, 0.01452354]);
    }
  });

  it('with the rule off the model marks no break, whatever the channels carry', () => {
    // The gap week's four channels with the rule's echo off (set on the golden): three of
    // them still say is_active false and carry a break_point. Nothing was measured, so
    // the model has no break mark, no break time on a channel and no tested band.
    const ruleOff: StructuralChannels = { ...GAP, break_rule: OFF.break_rule };
    expect(ruleOff.channels.filter((c) => c.is_active === false && c.break_point !== null)).toHaveLength(3);
    const m = channelChartModel(ruleOff)!;
    expect(m.channels).toHaveLength(4);
    expect(m.breaks).toEqual([]);
    expect(m.channels.map((c) => c.breakT)).toEqual([null, null, null, null]);
    expect(m.channels.every((c) => c.ruleUpperKey === null && c.ruleLowerKey === null)).toBe(true);
    expect(m.ruleSigma).toBeNull();
    expect(channelLegend(m).map((i) => i.id)).not.toContain('break');
    expect(channelBreakCheckLine(ruleOff)).toBeNull();
    // The same channels with the rule on mark all three.
    expect(channelChartModel(GAP)!.breaks).toHaveLength(3);
  });

  it('a price that sat still does not fill the plot: the axis is at least 2% of the price high', () => {
    // 2026-12-02: 19 closes between $0.014146 and $0.014176, 0.2% apart.
    const m = channelChartModel(FEW)!;
    const closes = realRows(FEW).map((r) => r.close as number);
    expect([Math.min(...closes), Math.max(...closes)]).toEqual([0.014146, 0.014176]);
    expect(m.yDomain).toEqual([0.014, 0.01435]);
    expect(m.yDecimals).toBe(5);
    expect((m.yDomain[1] - m.yDomain[0]) / 0.014161).toBeGreaterThanOrEqual(0.02);
  });

  it('time ticks are whole UTC hours: a day apart over a week', () => {
    const m = channelChartModel(ON)!;
    expect(m.xDomain).toEqual([at('2026-12-17T01:00:00Z'), at('2026-12-24T00:00:00Z')]);
    expect(m.xTicks.map((t) => channelTickLabel(t, m.xStepMs))).toEqual(['Dec 18', 'Dec 19', 'Dec 20', 'Dec 21', 'Dec 22', 'Dec 23', 'Dec 24']);
    expect(m.xStepMs).toBe(24 * HOUR_MS);
    // 19 closes: every six hours, and the first tick says which day it is.
    const few = channelChartModel(FEW)!;
    expect(few.xTicks.map((t, i) => channelTickLabel(t, few.xStepMs, i === 0))).toEqual(['Dec 2 06:00', '12:00', '18:00']);
    expect(timeTicks(at('2026-12-02T01:00:00Z'), at('2026-12-02T09:00:00Z')).stepMs).toBe(2 * HOUR_MS);
    expect(timeTicks(0, 20 * 24 * HOUR_MS).stepMs).toBe(48 * HOUR_MS);
    expect(channelTickLabel(at('2026-12-03T00:00:00Z'), 6 * HOUR_MS)).toBe('Dec 3');
  });
});

describe('gaps are shown, never filled', () => {
  it('the recording\'s one gap: 18 hours with no close break every line', () => {
    const m = channelChartModel(GAP)!;
    expect(m.closeCount).toBe(150);
    expect(m.gaps).toHaveLength(1);
    const gap = m.gaps[0];
    expect([utcStamp(gap.gapStart), utcStamp(gap.gapEnd), gap.time]).toEqual(['Dec 10 19:00', 'Dec 11 14:00', '18 hours with no close']);
    // The break row has no series key, so no line is drawn across it.
    const i = m.rows.indexOf(gap);
    expect(Object.keys(gap).sort()).toEqual(['gap', 'gapEnd', 'gapMs', 'gapStart', 't', 'time']);
    expect((m.rows[i - 1] as ChannelChartRow).t).toBe(gap.gapStart);
    expect((m.rows[i + 1] as ChannelChartRow).t).toBe(gap.gapEnd);
    expect(realRows(GAP).some((r) => r.isolated)).toBe(false);
    expect(channelGapCaption(m.gaps)).toBe(
      'Shaded: 18 hours with no close (Dec 10 19:00 – Dec 11 14:00). An hour with no stored reading has no close; gaps are shown, never filled.',
    );
    expect(channelGapCaption([])).toBeNull();
    expect(gapText(2 * HOUR_MS)).toBe('1 hour with no close');
  });

  it('a channel that started before the window says its mean is of fewer than 20 closes', () => {
    // The gap week's first channel started at a break before the first published close.
    const m = channelChartModel(GAP)!;
    const first = m.channels[0];
    expect(first).toMatchObject({ startedBy: 'window', live: false });
    expect(first.testedFromT).toBe(first.startT + 10 * HOUR_MS);
    const early = channelRowAt(m, first.startT)!;
    expect(early[first.heldKey]).toBeNull();
    expect(early[first.ruleUpperKey!]).toBeUndefined();
    expect(channelTooltipLines(m, early, 2)).toEqual([
      'Close $0.011732',
      'Ended channel: mean of fewer than 20 closes $0.011411',
      '±1σ $0.010816 – $0.012006 · ±2σ $0.010221 – $0.012601',
      'Not tested yet: it holds fewer than 20 closes.',
    ]);
  });

  it('a close with no close an hour either side is marked, so it can be drawn as a dot (closes removed from the golden)', () => {
    // The golden's week has no gap. Two of its real closes are removed here, around a third.
    const closes = OFF.closes!.filter((c) => !['2026-12-20T03:00:00+00:00', '2026-12-20T05:00:00+00:00'].includes(c.time));
    const m = channelChartModel({ ...OFF, channels: [], closes })!;
    expect(m.gaps.map((g) => g.time)).toEqual(['1 hour with no close', '1 hour with no close']);
    const alone = channelRowAt(m, at('2026-12-20T04:00:00Z'))!;
    expect(alone.isolated).toBe(true);
    expect(m.rows.filter((r) => !isGapRow(r) && (r as ChannelChartRow).isolated)).toHaveLength(1);
    // A gap row is never a tooltip row.
    expect(channelRowAt(m, m.gaps[0].t)).toBeNull();
    expect(channelRowAt(m, 'x')).toBeNull();
  });
});

describe('nothing is drawn that was not measured', () => {
  it('19 closes: the closes alone, no channel', () => {
    const m = channelChartModel(FEW)!;
    expect(m.closeCount).toBe(19);
    expect(m.channels).toEqual([]);
    expect(m.breaks).toEqual([]);
    expect(channelLegend(m)).toEqual([{ id: 'close', text: 'NOCK hourly close' }]);
  });

  it('an unreadable history, a stored row and an old block give no chart', () => {
    expect(channelChartModel(UNREAD)).toBeNull();
    expect(channelChartModel(STORED)).toBeNull();
    expect(channelChartModel(null)).toBeNull();
    // Total portfolio value ($2,411.88) is never put on the NOCK price axis.
    expect(channelChartModel(BEFORE)).toBeNull();
    // Even if such a block carried closes, its series is not NOCK's hourly closes.
    expect(channelChartModel({ ...BEFORE, closes: ON.closes })).toBeNull();
    expect(channelChartModel({ ...ON, series: 'total_portfolio_usd_stored_rows' })).toBeNull();
  });

  it('a value that does not parse is null, never 0', () => {
    const closes = ON.closes!.map((c, i) => (i === 3 ? { ...c, value: '' } : c));
    const m = channelChartModel({ ...ON, closes })!;
    expect(channelRowAt(m, at(closes[3].time))!.close).toBeNull();
    expect(m.closeCount).toBe(167);
    expect(nockUsd(null)).toBe('—');
  });
});

describe('the words', () => {
  it('the title and the caption say what the series is, with no forecast', () => {
    expect(CHANNEL_PANEL_TITLE).toBe('Structural Channels (NOCK Hourly Closes, 20-Close Mean, 1 and 2 Sigma Bands)');
    // The panel title is set in capitals: a σ would be shown as Σ.
    expect(CHANNEL_PANEL_TITLE).not.toContain('σ');
    expect(CHANNEL_CAPTION).toBe(
      "NOCK's USD price on hourly closes: the last stored reading of each completed UTC hour, drawn at the end of that hour. Each channel is the mean of its last 20 closes (of its closes since it started, when it holds fewer) with bands at 1σ and 2σ of the same closes. No regression is fitted. Times are UTC.",
    );
    expect(CHANNEL_MEASUREMENT_LINE).toBe('A measurement only: it never changes the directive, an amount or an event, and it sends no push.');
  });

  it('rule on: the rule with its two values, the count and the times', () => {
    expect(channelRuleLine(ON)).toBe(ON.break_rule!.reason);
    expect(channelRuleLine(ON)).toContain('2 hourly closes in a row');
    expect(channelRuleLine(ON)).toContain('2 sigma band');
    expect(channelBreakList(ON)).toEqual([
      'Dec 17 20:00 (above the band)',
      'Dec 19 16:00 (above the band)',
      'Dec 20 22:00 (above the band)',
      'Dec 22 22:00 (above the band)',
      'Dec 23 17:00 (below the band)',
    ]);
    expect(channelCountLine(ON)).toBe(
      '5 channels ended in the 168 hours published, each at the first close of its run: Dec 17 20:00 (above the band), Dec 19 16:00 (above the band), Dec 20 22:00 (above the band), Dec 22 22:00 (above the band), Dec 23 17:00 (below the band). The live channel holds 8 closes and is not tested until it holds 20.',
    );
    expect(channelCountLine(GAP)).toBe(
      '3 channels ended in the 168 hours published, each at the first close of its run: Dec 8 06:00 (below the band), Dec 9 09:00 (above the band), Dec 10 11:00 (below the band).',
    );
    // One ended channel is "1 channel".
    expect(channelCountLine({ ...ON, channels: ON.channels.slice(4) })).toMatch(/^1 channel ended in the 168 hours published/);
    // A stored row has the times without the points: the count of closes held is not known.
    expect(channelCountLine(STORED)).toMatch(/Dec 23 17:00 \(below the band\)\. The live channel holds fewer than 20 closes and is not tested until it holds 20\.$/);
  });

  it('says which close of a run can be checked against what is drawn, only when a channel ended', () => {
    expect(channelBreakCheckLine(ON)).toBe(
      "Only the first close of a run is drawn against the band it left, at the ended channel's last point. The closes after it were tested against the band of the 20 closes ending at each, which spans the break and is not drawn: the band drawn there is the new channel's, made of its own few closes.",
    );
    expect(channelBreakCheckLine(STORED)).toBe(channelBreakCheckLine(ON));
    for (const block of [OFF, FEW, UNREAD, BEFORE, null]) expect(channelBreakCheckLine(block)).toBeNull();
    // It is so on the golden. Break of Dec 17 20:00, above: the ended channel's last point
    // has the close over its 2σ line. The close that confirmed it, 21:00, lies inside the
    // only band drawn there, the new channel's two closes.
    const m = channelChartModel(ON)!;
    const rows = realRows(ON);
    const [ended, next] = m.channels;
    const first = rows.find((r) => r.t === at('2026-12-17T20:00:00Z'))!;
    const second = rows.find((r) => r.t === at('2026-12-17T21:00:00Z'))!;
    expect(first.close as number).toBeGreaterThan((first[ended.band2Key] as number[])[1]);
    expect(second[ended.band2Key]).toBeUndefined();
    expect([second.close, second[next.band2Key]]).toEqual([0.011572, [0.011537, 0.011677]]);
  });

  it('rule off: no break is measured, and the setting that turns it on is named, with no default', () => {
    const line = channelRuleLine(OFF)!;
    expect(line).toBe(OFF.break_rule!.reason);
    expect(line).toContain('operator_profile.structural_channels.band_sigma');
    expect(line).toContain('operator_profile.structural_channels.closes_outside');
    expect(line).toContain('There is no default.');
    expect(line).toContain('no break is measured');
    expect(channelBreakList(OFF)).toEqual([]);
  });

  it('says the same when the worker sends no sentence (the echo of the rule alone)', () => {
    const bare = (rule: Partial<NonNullable<StructuralChannels['break_rule']>>): StructuralChannels => ({ ...OFF, break_rule: { state: 'off', reason: '', band_sigma: null, closes_outside: null, ...rule } });
    expect(channelRuleLine(bare({}))).toBe(
      'The break rule is off until operator_profile.structural_channels is set. There is no default. No close is compared with a band, so no break is measured.',
    );
    expect(channelRuleLine(bare({ state: 'invalid', band_sigma: -1, closes_outside: 2 }))).toBe(
      'The break rule is off: a value in operator_profile.structural_channels is out of range. No close is compared with a band, so no break is measured.',
    );
    expect(channelRuleLine(bare({ state: 'on', band_sigma: 2, closes_outside: 2 }))).toBe(
      'The break rule is on: a channel ends when 2 closes in a row are outside the 2 sigma band, on the same side.',
    );
    expect(channelRuleLine(bare({ state: 'on', band_sigma: 1.5, closes_outside: 1 }))).toContain('1 close in a row are outside the 1.5 sigma band');
    // An invalid rule measures nothing either.
    expect(channelCountLine(bare({ state: 'invalid' }))).toBe('So the one channel never ends. That is not a finding that no break happened: nothing was tested.');
    expect(channelRuleLine({ channels: [] })).toBeNull();
    expect(channelCountLine({ channels: [] })).toBeNull();
  });

  it('each state that is not a chart of channels says why', () => {
    expect(channelStatusLine('insufficient', FEW)).toBe('No channel yet: 19 hourly closes in the 336 hours loaded; 20 are needed. A channel is the mean of 20 closes.');
    expect(channelStatusLine('unavailable', UNREAD)).toBe('No channel and no close is drawn: the stored history could not be read this cycle. Nothing is filled in.');
    expect(channelStatusLine('stored_row', STORED)).toContain('it keeps each channel\'s times without the line points and the closes');
    expect(channelStatusLine('before_hourly_closes', BEFORE)).toContain('It is not drawn on a NOCK price axis.');
    expect(channelStatusLine('measured', ON)).toBeNull();
    expect(channelStatusLine('absent', null)).toBeNull();
    expect(channelCountLine(FEW)).toBe('Nothing is tested yet: there is no channel.');
    expect(channelCountLine({ ...FEW, break_rule: OFF.break_rule })).toBe('Nothing is tested, so no break is measured.');
    // The hourly read failed and the last closes read are carried: the worker's own words
    // (structural_channels.rs HISTORY_CARRIED), set here on the golden block.
    const carried = 'the stored history could not be read this cycle; the last hourly closes read are used';
    expect(channelStatusLine('measured', { ...ON, reason: carried })).toBe(carried);
  });

  it('says when a published break could still move, and only then', () => {
    expect(channelSettledLine(ON.window)).toBeNull();
    expect(channelSettledLine(OFF.window)).toBeNull();
    expect(channelSettledLine(null)).toBeNull();
    // The worker's settled: false, set here on the golden's window (it does not occur on the stored prices).
    expect(channelSettledLine({ ...ON.window!, settled: false })).toBe(
      'Not settled this hour: the channels are counted from the first close of the 336 hours loaded, not from the first close stored, and no stretch of 19 closes that start no run lies before the first close published, so a break near the left edge can still move or leave as the window slides.',
    );
  });

  it('the legend names every mark that is drawn, and no mark that is not', () => {
    expect(channelLegend(channelChartModel(ON)!).map((i) => i.id)).toEqual(['close', 'mean', 'band1', 'band2', 'rule', 'ghost', 'break']);
    expect(channelLegend(channelChartModel(OFF)!).map((i) => i.id)).toEqual(['close', 'mean', 'band1', 'band2']);
    expect(channelLegend(channelChartModel(ON)!).find((i) => i.id === 'rule')?.text).toBe("Band the rule tests (±2σ), from a channel's 20th close");
    expect([channelBreakGlyph('above'), channelBreakGlyph('below'), channelBreakGlyph(null)]).toEqual(['▲', '▼', '◆']);
  });

  it('the tooltip at a break names the channel that ends and the one that starts', () => {
    const m = channelChartModel(ON)!;
    expect(channelTooltipLines(m, channelRowAt(m, at('2026-12-19T16:00:00Z'))!, 2)).toEqual([
      'Close $0.010453',
      'Ended channel: mean of 20 closes $0.010148',
      '±1σ $0.010059 – $0.010236 · ±2σ $0.009971 – $0.010324',
      'Break: the first of 2 closes above the ±2σ band. This channel ends here.',
      'Ended channel (starts here): mean of 1 close $0.010453',
      '±1σ $0.010453 – $0.010453 · ±2σ $0.010453 – $0.010453',
      'Not tested yet: it holds fewer than 20 closes.',
    ]);
    // The live channel, eight closes in.
    expect(channelTooltipLines(m, channelRowAt(m, at('2026-12-24T00:00:00Z'))!, 2)).toEqual([
      'Close $0.010042',
      'Live channel: mean of 8 closes $0.010088',
      '±1σ $0.010044 – $0.010133 · ±2σ $0.009999 – $0.010178',
      'Not tested yet: it holds fewer than 20 closes.',
    ]);
    // Rule off: the one channel, and no word about a test.
    const off = channelChartModel(OFF)!;
    expect(channelTooltipLines(off, channelRowAt(off, at('2026-12-23T00:00:00Z'))!)).toEqual([
      'Close $0.011137',
      'Live channel: mean of 20 closes $0.010144',
      '±1σ $0.009873 – $0.010416 · ±2σ $0.009602 – $0.010687',
    ]);
  });

  it('nothing in the wording forecasts or instructs', () => {
    const all = [
      CHANNEL_PANEL_TITLE,
      CHANNEL_CAPTION,
      CHANNEL_MEASUREMENT_LINE,
      ...[ON, OFF, STORED, FEW, UNREAD, GAP].flatMap((b) => [channelCountLine(b) ?? '', channelStatusLine(channelViewKind(b), b) ?? '']),
      channelSettledLine({ ...ON.window!, settled: false }) ?? '',
      channelBreakCheckLine(ON) ?? '',
      ...channelLegend(channelChartModel(ON)!).map((i) => i.text),
    ].join(' ');
    expect(all).not.toMatch(/\b(breakout|squeeze|expansion|precede|predict|forecast|signal|expect|likely|will|should|recommend|buy|sell|trend|support|resistance)\b/i);
    expect(all).not.toContain('portfolio');
  });
});
