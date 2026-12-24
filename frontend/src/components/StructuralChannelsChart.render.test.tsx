/**
 * Pins what the structural channels panel draws and says (#200), by static rendering on
 * the worker's golden (every stored NOCK price of 2026-12-02..23, the worker's own code).
 *
 * Recharts draws nothing inside ResponsiveContainer without a measured width, so the panel
 * tests check its words and the chart tests render `ChannelChartSvg` at a given size, as
 * costBasis.render.test.tsx does.
 */
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { renderToStaticMarkup } from 'react-dom/server';
import { CHANNEL_CHART_MAX_WIDTH, ChannelChartSvg, StructuralChannelsChart } from './StructuralChannelsChart';
import { channelChartModel } from '../structuralChannels';
import { STRUCTURAL_CHANNELS_GOLDEN as G } from '../structuralChannels.fixture';
import type { StructuralChannels } from '../types/snapshot';

const panel = (block: unknown) => renderToStaticMarkup(<StructuralChannelsChart data={{ derived_metrics: { structural_channels: block } }} />);
const chart = (block: StructuralChannels, width = 800) =>
  renderToStaticMarkup(<ChannelChartSvg model={channelChartModel(block)!} closesOutside={block.break_rule?.closes_outside} width={width} height={280} />);

/** The `d` of every curve inside the layers of one class, in document order. */
const curves = (html: string, cls: string) =>
  [...html.matchAll(new RegExp(`<g class="recharts-layer recharts-(?:line|area) ${cls}">(?:<g class="recharts-layer">)?<path[^>]* d="([^"]*)"`, 'g'))].map((m) => m[1]);
/** The x of each vertex of a line path. */
const xs = (d: string) => [...d.matchAll(/[ML]([\d.]+),/g)].map((m) => Number(m[1]));
const count = (html: string, re: RegExp) => (html.match(re) || []).length;
const axisLabels = (html: string) => [...html.matchAll(/<tspan[^>]*>([^<]*)<\/tspan>/g)].map((m) => m[1]);

const NO_INPUT = /<input|<form|<select|<textarea|<button/;
// A measurement: nothing that reads as a forecast or an instruction.
const NOT_A_CALL = /\b(breakout|squeeze|expansion|predict|forecast|signal|likely|should|recommend|buy|sell|trend|support|resistance)\b/i;

describe('rule off: one channel, and no break is measured', () => {
  it('the panel says the rule is off, which setting turns it on, and that nothing was tested', () => {
    const html = panel(G.rule_off);
    expect(html).toContain('data-state="measured"');
    expect(html).toContain('data-rule="off"');
    expect(html).toContain(
      'The break rule is off until set: operator_profile.structural_channels.band_sigma, operator_profile.structural_channels.closes_outside. There is no default. No close is compared with a band, so no break is measured.',
    );
    expect(html).toContain('So the one channel never ends. That is not a finding that no break happened: nothing was tested.');
    expect(html).toContain('NOCK&#x27;s USD price on hourly closes: the last stored reading of each completed UTC hour');
    expect(html).toContain('A measurement only: it never changes the directive, an amount or an event, and it sends no push.');
    // The legend has no ghost, no tested band and no break mark.
    expect(html).toContain('NOCK hourly close');
    expect(html).toContain('Mean of the last 20 closes');
    expect(html).not.toContain('Ended channel');
    expect(html).not.toContain('Break:');
    expect(html).not.toContain('Band the rule tests');
    expect(html).not.toContain('Measured, none found');
    expect(html).not.toMatch(NO_INPUT);
    expect(html).not.toMatch(NOT_A_CALL);
  });

  it('the chart: the close line, one mean, two bands, no ghost and no mark', () => {
    const html = chart(G.rule_off);
    const [close] = curves(html, 'channel-close');
    expect(xs(close)).toHaveLength(168);
    expect(count(close, /M/g)).toBe(1);
    expect(curves(html, 'channel-live channel-mean')).toHaveLength(1);
    expect(xs(curves(html, 'channel-live channel-mean')[0])).toHaveLength(168);
    expect(curves(html, 'channel-live channel-band2')).toHaveLength(1);
    expect(curves(html, 'channel-live channel-band1')).toHaveLength(1);
    expect(html).not.toContain('channel-ghost');
    expect(html).not.toContain('channel-rule-band');
    expect(html).not.toContain('recharts-reference-line');
    expect(html).not.toContain('recharts-reference-dot');
    expect(html).not.toMatch(/[▲▼◆]/);
  });
});

describe('rule on: ended channels are ghosts that stop at their break', () => {
  it('the panel states the rule with its two values, the count and each break', () => {
    const html = panel(G.rule_on_2_2);
    expect(html).toContain('data-rule="on"');
    expect(html).toContain(
      'The break rule is on: a channel ends when 2 hourly closes in a row, each one hour after the one before, are outside the 2 sigma band of the 20 closes ending at that close, on the same side.',
    );
    expect(html).toContain(
      '5 channels ended in the 168 hours published, each at the first close of its run: Dec 17 20:00 (above the band), Dec 19 16:00 (above the band), Dec 20 22:00 (above the band), Dec 22 22:00 (above the band), Dec 23 17:00 (below the band). The live channel holds 8 closes and is not tested until it holds 20.',
    );
    expect(html).toContain('A measurement only: it never changes the directive, an amount or an event, and it sends no push.');
    expect(html).toContain('Ended channel (dimmer)');
    expect(html).toContain('▲ ▼ Break: first close of a run above / below the band');
    expect(html).toContain('Band the rule tests (±2σ), from a channel&#x27;s 20th close');
    expect(html).not.toContain('structural-channels-status');
    expect(html).not.toContain('structural-channels-settled');
    expect(html).not.toMatch(NO_INPUT);
    expect(html).not.toMatch(NOT_A_CALL);
    // The chart stops growing at the width the other hand-sized charts use.
    expect(CHANNEL_CHART_MAX_WIDTH).toBe(800);
    expect(html).toContain('max-width:800px');
  });

  it('five ghosts and the live channel; each ghost ends where its break is marked', () => {
    const html = chart(G.rule_on_2_2);
    const ghosts = curves(html, 'channel-ghost channel-mean');
    const live = curves(html, 'channel-live channel-mean');
    expect(ghosts.map((d) => xs(d).length)).toEqual([20, 45, 31, 49, 20]);
    expect(live.map((d) => xs(d).length)).toEqual([8]);
    // The break lines, left to right, and the side each run closed on.
    const breaks = [...html.matchAll(/<g class="recharts-layer recharts-reference-line channel-break channel-break-(above|below)"><line[^>]* x1="([\d.]+)"[^>]*><\/line><text[^>]*><tspan[^>]*>([▲▼])<\/tspan>/g)].map((m) => ({
      side: m[1],
      x: Number(m[2]),
      glyph: m[3],
    }));
    expect(breaks.map((b) => [b.side, b.glyph])).toEqual([['above', '▲'], ['above', '▲'], ['above', '▲'], ['above', '▲'], ['below', '▼']]);
    ghosts.forEach((d, i) => {
      const x = xs(d);
      // A ghost's last point is at its break, and the next channel's first point is there too.
      expect(x[x.length - 1]).toBeCloseTo(breaks[i].x, 6);
      const next = i + 1 < ghosts.length ? xs(ghosts[i + 1]) : xs(live[0]);
      expect(next[0]).toBeCloseTo(breaks[i].x, 6);
    });
    // The live channel runs to the last close, at the right edge of the plot.
    const closeX = xs(curves(html, 'channel-close')[0]);
    expect(xs(live[0]).at(-1)).toBe(closeX.at(-1));
    // Every break has its marker on the close line.
    const dots = [...html.matchAll(/<circle class="recharts-dot recharts-reference-dot-dot"[^>]*>/g)].map((m) => Number(m[0].match(/ cx="([\d.]+)"/)?.[1]));
    expect(dots).toHaveLength(5);
    dots.forEach((cx, i) => expect(cx).toBeCloseTo(breaks[i].x, 6));
  });

  it('a ghost is the same marks, dimmer and dashed; the live channel is solid', () => {
    const html = chart(G.rule_on_2_2);
    const mean = (cls: string) => html.match(new RegExp(`<g class="recharts-layer recharts-line ${cls} channel-mean"><path[^>]*>`))![0];
    expect(mean('channel-ghost')).toContain('stroke-opacity="0.55"');
    expect(mean('channel-ghost')).toContain('stroke-dasharray="5 4"');
    expect(mean('channel-live')).toContain('stroke-opacity="1"');
    expect(mean('channel-live')).not.toContain('stroke-dasharray');
    expect(count(html, /channel-ghost channel-band2"><g class="recharts-layer"><path[^>]*fill-opacity="0.09"/g)).toBe(5);
    expect(count(html, /channel-live channel-band2"><g class="recharts-layer"><path[^>]*fill-opacity="0.16"/g)).toBe(1);
    // The tested band is drawn for the five channels that reached 20 closes, both edges; the
    // live one holds 8 closes and has none.
    expect(curves(html, 'channel-ghost channel-rule-band')).toHaveLength(10);
    expect(curves(html, 'channel-live channel-rule-band').every((d) => d === '')).toBe(true);
    // A channel that started at a break is tested from its 20th close: 45 points, 26 tested.
    expect(xs(curves(html, 'channel-ghost channel-rule-band')[2])).toHaveLength(26);
  });

  it('the axis is USD per NOCK on UTC days, never portfolio dollars', () => {
    for (const block of [G.rule_on_2_2, G.rule_off]) {
      const labels = axisLabels(chart(block));
      expect(labels.slice(0, 13)).toEqual(['Dec 18', 'Dec 19', 'Dec 20', 'Dec 21', 'Dec 22', 'Dec 23', 'Dec 24', '$0.0095', '$0.0100', '$0.0105', '$0.0110', '$0.0115', '$0.0120']);
    }
    expect(chart(G.rule_on_2_2)).not.toMatch(/\$\d{1,3},\d{3}|\$\d{3,}/);
  });

  it('a narrow panel keeps every break mark and both axes', () => {
    const html = chart(G.rule_on_2_2, 420);
    expect(count(html, /recharts-reference-line channel-break/g)).toBe(5);
    expect(count(html, /[▲▼]/g)).toBe(5);
    expect(axisLabels(html)).toContain('$0.0100');
    expect(axisLabels(html).some((l) => l.startsWith('Dec '))).toBe(true);
  });

  it('a break that could still move is said to be unsettled (settled: false set on the golden)', () => {
    const html = panel({ ...G.rule_on_2_2, window: { ...G.rule_on_2_2.window!, settled: false } });
    expect(html).toContain('data-testid="structural-channels-settled"');
    expect(html).toContain('Not settled this hour: a close left the 336 hours loaded');
  });
});

describe('fewer than 20 closes', () => {
  it('says there is no channel yet and draws the closes there are', () => {
    const html = panel(G.insufficient_19_closes);
    expect(html).toContain('data-state="insufficient"');
    expect(html).toContain('No channel yet: 19 hourly closes in the 336 hours loaded; 20 are needed. A channel is the mean of 20 closes.');
    expect(html).toContain('Nothing is tested yet: there is no channel.');
    expect(html).toContain('NOCK hourly close');
    expect(html).not.toContain('Mean of the last 20 closes');
    expect(html).not.toContain('channels ended');
    expect(html).not.toContain('Measured, none found');
    expect(html).not.toMatch(NOT_A_CALL);

    const svg = chart(G.insufficient_19_closes);
    expect(xs(curves(svg, 'channel-close')[0])).toHaveLength(19);
    expect(svg).not.toContain('channel-mean');
    expect(svg).not.toContain('channel-band');
    expect(svg).not.toContain('recharts-reference-line');
    // 19 closes within 0.2% of each other: the axis does not turn that into a cliff.
    expect(axisLabels(svg)).toEqual(['Dec 2 06:00', '12:00', '18:00', '$0.01400', '$0.01405', '$0.01410', '$0.01415', '$0.01420', '$0.01425', '$0.01430', '$0.01435']);
  });
});

describe('history not readable', () => {
  it('says so, draws nothing and fills nothing in', () => {
    const html = panel(G.unavailable);
    expect(html).toContain('data-state="unavailable"');
    expect(html).toContain('No channel and no close is drawn: the stored history could not be read this cycle. Nothing is filled in.');
    expect(html).toContain('The break rule is on:');
    expect(html).toContain('Nothing is tested yet: there is no channel.');
    expect(html).not.toContain('recharts');
    expect(html).not.toContain('structural-channels-legend');
    expect(html).not.toContain('channels ended');
    expect(html).not.toContain('$0.0');
  });

  it('a read that failed with the last closes carried is drawn, and says it is carried (the worker\'s reason, set on the golden)', () => {
    const carried = 'the stored history could not be read this cycle; the last hourly closes read are used';
    const html = panel({ ...G.rule_on_2_2, reason: carried });
    expect(html).toContain(`data-testid="structural-channels-status" style="margin-top:0;font-size:0.75rem;color:#f59e0b`);
    expect(html).toContain(carried);
    expect(html).toContain('recharts-responsive-container');
    expect(html).toContain('5 channels ended in the 168 hours published');
  });
});

describe('the other states', () => {
  it('a stored row keeps the breaks in words and draws nothing', () => {
    const html = panel(G.stored_row_rule_on_2_2);
    expect(html).toContain('data-state="stored_row"');
    expect(html).toContain('This is a stored row, served until the first cycle after a restart');
    expect(html).toContain('5 channels ended in the 168 hours published');
    expect(html).toContain('The live channel holds fewer than 20 closes and is not tested until it holds 20.');
    expect(html).not.toContain('recharts');
  });

  it('a block from before the hourly-close channels is not drawn on a NOCK price axis', () => {
    const point = (value: string) => [{ time: '2026-12-06T11:50:00Z', value }];
    const before = {
      channels: [{
        start_time: '2026-12-06T11:50:00Z', end_time: null, is_active: true, break_point: '2026-12-06T11:50:00Z',
        center_line: point('2414.38'), upper_1sd: point('2421.59'), lower_1sd: point('2407.17'), upper_2sd: point('2428.80'), lower_2sd: point('2399.96'),
      }],
    };
    const html = panel(before);
    expect(html).toContain('data-state="before_hourly_closes"');
    expect(html).toContain('This snapshot&#x27;s channel is on the stored total portfolio value');
    expect(html).toContain('It is not drawn on a NOCK price axis.');
    expect(html).not.toContain('recharts');
    expect(html).not.toContain('2414');
    // No rule line and no count: that block measured no break and has no rule.
    expect(html).not.toContain('structural-channels-rule');
    expect(html).not.toContain('structural-channels-count');
  });

  it('with no such block the panel renders nothing', () => {
    expect(panel(undefined)).toBe('');
    expect(panel(null)).toBe('');
    expect(renderToStaticMarkup(<StructuralChannelsChart data={null} />)).toBe('');
  });

  it('the week with the gap: the 18 hours are shaded and named, and no line crosses them', () => {
    const html = chart(G.with_gap_through_2026_12_14);
    expect(count(html, /recharts-reference-area-rect/g)).toBe(1);
    expect(html).toContain('18 hours with no close');
    // The close line lifts the pen once, at the gap.
    expect(count(curves(html, 'channel-close')[0], /M/g)).toBe(2);
    // So does the live channel's mean, which spans it.
    expect(count(curves(html, 'channel-live channel-mean')[0], /M/g)).toBe(2);
    expect(panel(G.with_gap_through_2026_12_14)).toContain(
      'Shaded: 18 hours with no close (Dec 10 19:00 – Dec 11 14:00). An hour with no stored reading has no close; gaps are shown, never filled.',
    );
  });
});

describe('where it is mounted', () => {
  const app = readFileSync(new URL('../App.tsx', import.meta.url), 'utf8');

  it('App.tsx mounts the panel on the snapshot, in the old channel panel\'s place, and draws no channel itself', () => {
    expect(app).toContain('<StructuralChannelsChart data={rawData} />');
    expect(app).toContain('<CanvasPanel title={CHANNEL_PANEL_TITLE}>');
    const gas = app.indexOf('Velocity Gas Sandbox');
    const channels = app.indexOf('<StructuralChannelsChart');
    const cost = app.indexOf('<AverageCostPanel');
    expect(gas).toBeGreaterThan(0);
    expect(channels).toBeGreaterThan(gas);
    expect(cost).toBeGreaterThan(channels);
    // The five lines of portfolio value are gone from the page and from the timeline builder.
    for (const gone of ['channelSeries', 'dataKey="upper2"', 'SMA(20) Center', 'CHANNEL_CAPTION']) expect(app, gone).not.toContain(gone);
    const timeline = readFileSync(new URL('../timeline.ts', import.meta.url), 'utf8');
    expect(timeline).not.toContain('channelRows');
  });

  it('the phone cockpit never showed the channel and still does not', () => {
    for (const file of ['./LiteCockpit.tsx', './LitePhoneCards.tsx']) {
      const source = readFileSync(new URL(file, import.meta.url), 'utf8');
      expect(source).not.toMatch(/structural_channels|StructuralChannels|channelWording/);
    }
  });
});
