/**
 * What the volatility readouts are, in words that match the code (#193, the wording audit
 * of 2026-12-06; #200, the hourly-close channels and the operator's break rule).
 *
 * The channel chart is `derived_metrics.structural_channels` (structural_channels.rs):
 * NOCK's USD price on hourly closes, and per channel the mean of its last 20 closes with
 * 1σ and 2σ bands. No regression is fitted. The break rule is the operator's
 * (`operator_profile.structural_channels` {band_sigma, closes_outside}, no default): off
 * until both are set, and then no close is compared with a band. These lines say which of
 * the two it is, because "no break measured" and "measured, none found" are not the same.
 *
 * It is a measurement: it never changes the directive, an amount or an event and sends no
 * push. Nothing here says what a break is followed by: the #193 audit found that band
 * behaviour does not predict NOCK's hourly closes, and nothing in the repo tests that a
 * break does.
 *
 * The second chip is RSI(14) over stored rows, not over 5-minute candles.
 */
import { HOUR_MS, breakRuleIsOn, endedChannels, liveChannel, CHANNEL_CLOSES, type ChannelChartModel, type ChannelChartRow, type ChannelViewKind } from './structuralChannels.ts';
import { timeMs, type GapRow } from './timeline.ts';
import type { ChannelWindow, StructuralChannels } from './types/snapshot';

/** No σ here: the panel title is set in capitals, which turns σ into Σ, a sum sign. */
export const CHANNEL_PANEL_TITLE = 'Structural Channels (NOCK Hourly Closes, 20-Close Mean, 1 and 2 Sigma Bands)';

export const CHANNEL_CAPTION =
  "NOCK's USD price on hourly closes: the last stored reading of each completed UTC hour, drawn at the end of that hour. Each channel is the mean of its last 20 closes (of its closes since it started, when it holds fewer) with bands at 1σ and 2σ of the same closes. No regression is fitted. Times are UTC.";

export const CHANNEL_MEASUREMENT_LINE =
  'A measurement only: it never changes the directive, an amount or an event, and it sends no push.';

/** The key the break rule is set under. It has no default. */
export const CHANNEL_SETTING = 'operator_profile.structural_channels';

export const RSI_ROWS_LABEL = 'RSI(14 ROWS)';

export const RSI_ROWS_TITLE = 'RSI(14) over the last stored rows, which are 5 to 30 minutes apart. Not 5-minute candles.';

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const two = (n: number) => String(n).padStart(2, '0');

/** "Dec 17" (UTC). */
export function utcDay(t: number): string {
  const d = new Date(t);
  return `${MONTHS[d.getUTCMonth()]} ${d.getUTCDate()}`;
}

/** "Dec 17 20:00" (UTC). */
export function utcStamp(t: number): string {
  const d = new Date(t);
  return `${utcDay(t)} ${two(d.getUTCHours())}:${two(d.getUTCMinutes())}`;
}

/**
 * An x tick: the day on a daily axis or at midnight, else the hour. The first tick of an
 * hourly axis carries its day too, so the axis always says which day it is.
 */
export function channelTickLabel(t: number, stepMs: number, first = false): string {
  const d = new Date(t);
  if (stepMs >= 24 * HOUR_MS || (d.getUTCHours() === 0 && d.getUTCMinutes() === 0)) return utcDay(t);
  return first ? utcStamp(t) : `${two(d.getUTCHours())}:${two(d.getUTCMinutes())}`;
}

/** USD per NOCK for a readout: six decimals, because a quiet band is narrower than the fifth. */
export function nockUsd(v: number | null | undefined): string {
  return typeof v === 'number' && Number.isFinite(v) ? `$${v.toFixed(6)}` : '—';
}

/** A sigma as written: 2, 1.5. */
export function sigmaText(s: number | null | undefined): string {
  return typeof s === 'number' && Number.isFinite(s) ? String(s) : '?';
}

/** "2 closes", "1 close". */
function closesText(n: number): string {
  return `${n} ${n === 1 ? 'close' : 'closes'}`;
}

/**
 * The rule as it runs, or why it does not. The worker's own sentence when it sends one
 * (`break_rule.reason`); the same facts in the dashboard's words when it does not.
 */
export function channelRuleLine(block: StructuralChannels | null): string | null {
  const rule = block?.break_rule;
  if (!rule) return null;
  if (typeof rule.reason === 'string' && rule.reason.trim() !== '') return rule.reason;
  if (rule.state === 'on') {
    return `The break rule is on: a channel ends when ${closesText(Number(rule.closes_outside))} in a row are outside the ${sigmaText(rule.band_sigma)} sigma band, on the same side.`;
  }
  if (rule.state === 'invalid') {
    return `The break rule is off: a value in ${CHANNEL_SETTING} is out of range. No close is compared with a band, so no break is measured.`;
  }
  return `The break rule is off until ${CHANNEL_SETTING} is set. There is no default. No close is compared with a band, so no break is measured.`;
}

/** "Dec 17 20:00 (above the band)" for each ended channel, oldest first. */
export function channelBreakList(block: StructuralChannels | null): string[] {
  return endedChannels(block).map((c) => {
    const t = timeMs(c.break_point)!;
    const side = c.break_side === 'above' || c.break_side === 'below' ? ` (${c.break_side} the band)` : '';
    return `${utcStamp(t)}${side}`;
  });
}

/**
 * How many channels ended in the window drawn, and when. With the rule off it says that
 * nothing was measured, never that nothing was found.
 */
export function channelCountLine(block: StructuralChannels | null): string | null {
  if (!block?.break_rule) return null;
  const hours = block.window?.published_hours;
  const span = typeof hours === 'number' && Number.isFinite(hours) ? `the ${hours} hours published` : 'the hours published';
  const some = Array.isArray(block.channels) && block.channels.length > 0;
  if (!breakRuleIsOn(block)) {
    // The rule line above names the setting. This one keeps the two readings apart.
    return some
      ? 'So the one channel never ends. That is not a finding that no break happened: nothing was tested.'
      : 'Nothing is tested, so no break is measured.';
  }
  if (!some) return 'Nothing is tested yet: there is no channel.';
  const breaks = channelBreakList(block);
  const live = liveChannel(block);
  // A stored row has the times without the points, so the count is then not known.
  const held = live && live.started_by === 'break' && Array.isArray(live.center_line) ? live.center_line.length : 0;
  const warming =
    live && !live.tested_from
      ? ` The live channel holds ${held > 0 ? closesText(held) : `fewer than ${CHANNEL_CLOSES} closes`} and is not tested until it holds ${CHANNEL_CLOSES}.`
      : '';
  if (breaks.length === 0) {
    return `Measured, none found: no channel ended in ${span}.${warming}`;
  }
  return `${breaks.length} ${breaks.length === 1 ? 'channel' : 'channels'} ended in ${span}, each at the first close of its run: ${breaks.join(', ')}.${warming}`;
}

/**
 * Said when a channel ended: which close of a run can be checked against what is drawn.
 * The ended channel's lines stop at the run's first close. The closes after it were each
 * tested against the band of the 20 closes ending at them, which no line publishes; the
 * band drawn at those times is the next channel's, and such a close lies inside it.
 */
export function channelBreakCheckLine(block: StructuralChannels | null): string | null {
  if (endedChannels(block).length === 0) return null;
  return 'Only the first close of a run is drawn against the band it left, at the ended channel\'s last point. The closes after it were tested against the band of the 20 closes ending at each, which spans the break and is not drawn: the band drawn there is the new channel\'s, made of its own few closes.';
}

/** What is said in place of a chart, or beside one, when the block is not a measured set of channels. */
export function channelStatusLine(kind: ChannelViewKind, block: StructuralChannels | null): string | null {
  const reason = typeof block?.reason === 'string' && block.reason.trim() !== '' ? block.reason : null;
  switch (kind) {
    case 'before_hourly_closes':
      return "This snapshot's channel is on the stored total portfolio value: it comes from a worker, or a stored row, from before the hourly-close channels. It is not drawn on a NOCK price axis. The next cycle of a current worker publishes NOCK's hourly closes.";
    case 'unavailable':
      return `No channel and no close is drawn: ${reason ?? 'the stored history could not be read this cycle'}. Nothing is filled in.`;
    case 'insufficient':
      return `No channel yet: ${reason ?? `fewer than ${CHANNEL_CLOSES} hourly closes are stored`}. A channel is the mean of ${CHANNEL_CLOSES} closes.`;
    case 'stored_row':
      return 'This is a stored row, served until the first cycle after a restart: it keeps each channel\'s times without the line points and the closes, so nothing is drawn until the next cycle.';
    case 'measured':
      // The hourly read failed and the last closes read are carried: the worker says so.
      return reason;
    default:
      return null;
  }
}

/**
 * Said only when the worker could not show that a published break stays where it is:
 * rows are stored from before the loaded window (or the read could not tell) and no quiet
 * stretch lies before the first published close.
 */
export function channelSettledLine(window: ChannelWindow | null | undefined): string | null {
  if (!window || window.settled !== false) return null;
  return `Not settled this hour: the channels are counted from the first close of the ${window.loaded_hours} hours loaded, not from the first close stored, and no stretch of 19 closes that start no run lies before the first close published, so a break near the left edge can still move or leave as the window slides.`;
}

/** Text under the chart naming each gap, since the tooltip hides inside one. */
export function channelGapCaption(gaps: GapRow[]): string | null {
  if (gaps.length === 0) return null;
  const shown = gaps.slice(-3);
  const earlier = gaps.length > shown.length ? `; and ${gaps.length - shown.length} earlier` : '';
  return `Shaded: ${shown.map((g) => `${g.time} (${utcStamp(g.gapStart)} – ${utcStamp(g.gapEnd)})`).join('; ')}${earlier}. An hour with no stored reading has no close; gaps are shown, never filled.`;
}

/** The glyph at a break: the side of the band the run closed on. */
export function channelBreakGlyph(side: 'above' | 'below' | null): string {
  return side === 'above' ? '▲' : side === 'below' ? '▼' : '◆';
}

/** One line of the legend, in the order it is drawn. */
export interface ChannelLegendItem {
  id: 'close' | 'mean' | 'band1' | 'band2' | 'rule' | 'ghost' | 'break';
  text: string;
}

export function channelLegend(model: ChannelChartModel): ChannelLegendItem[] {
  const items: ChannelLegendItem[] = [{ id: 'close', text: 'NOCK hourly close' }];
  if (model.channels.length === 0) return items;
  items.push({ id: 'mean', text: 'Mean of the last 20 closes' }, { id: 'band1', text: '±1σ' }, { id: 'band2', text: '±2σ' });
  if (model.ruleSigma !== null) {
    items.push({ id: 'rule', text: `Band the rule tests (±${sigmaText(model.ruleSigma)}σ), from a channel's 20th close` });
  }
  if (model.channels.some((c) => !c.live)) items.push({ id: 'ghost', text: 'Ended channel (dimmer)' });
  if (model.breaks.length > 0) items.push({ id: 'break', text: '▲ ▼ Break: first close of a run above / below the band' });
  return items;
}

/** "$0.01015 – $0.01032" */
function bandText(band: unknown): string | null {
  if (!Array.isArray(band) || band.length !== 2) return null;
  return `${nockUsd(band[0] as number)} – ${nockUsd(band[1] as number)}`;
}

/**
 * The tooltip's lines at one close: the close, then each channel with a point there (two
 * at a break: the one that ends and the one that starts). Values lead, in the worker's
 * own figures.
 */
export function channelTooltipLines(model: ChannelChartModel, row: ChannelChartRow, closesOutside?: number | null): string[] {
  const lines: string[] = [`Close ${nockUsd(row.close)}`];
  const here = model.channels.filter((c) => typeof row[c.meanKey] === 'number');
  for (const c of here) {
    const held = row[c.heldKey];
    const of = typeof held === 'number' ? closesText(held) : `fewer than ${CHANNEL_CLOSES} closes`;
    const ends = c.breakT === row.t;
    const starts = here.length > 1 && c.startT === row.t && !ends;
    const who = c.live ? 'Live channel' : 'Ended channel';
    lines.push(`${who}${starts ? ' (starts here)' : ''}: mean of ${of} ${nockUsd(row[c.meanKey] as number)}`);
    const b1 = bandText(row[c.band1Key]);
    const b2 = bandText(row[c.band2Key]);
    if (b1 && b2) lines.push(`±1σ ${b1} · ±2σ ${b2}`);
    if (ends) {
      const run = typeof closesOutside === 'number' && closesOutside > 0 ? closesText(closesOutside) : 'the closes';
      const side = c.breakSide ? `${c.breakSide} the` : 'outside the';
      lines.push(`Break: the first of ${run} ${side} ±${sigmaText(model.ruleSigma)}σ band. This channel ends here.`);
    } else if (model.ruleSigma !== null && c.ruleUpperKey && typeof row[c.ruleUpperKey] !== 'number') {
      lines.push(`Not tested yet: it holds fewer than ${CHANNEL_CLOSES} closes.`);
    }
  }
  return lines;
}
