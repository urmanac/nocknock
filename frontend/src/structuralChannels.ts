/**
 * The structural channels chart, as data (#200, operator decision 2026-12-15).
 *
 * `derived_metrics.structural_channels` is NOCK's USD price on hourly closes with, per
 * channel, the mean of its last 20 closes and bands at 1 and 2 standard deviations. With
 * the operator's break rule on, a channel that broke is kept in the list (a ghost) and the
 * next one starts at the break close. This module turns the block into chart rows on ONE
 * axis, USD per NOCK: it is never drawn on a portfolio-value axis, and a block from before
 * the hourly-close channels (which was on total portfolio value) is not drawn at all.
 *
 * Pure: no React and no locale code, so vitest can reach it. Rules it keeps:
 * - Nothing is computed that the worker did not publish, with one exception that is
 *   display geometry: the band the rule tests when `band_sigma` is neither 1 nor 2, which
 *   is centre ± band_sigma × (upper 1σ − centre) at each tested point.
 * - An hour with no close is a gap: a break row with no series keys goes between two
 *   closes more than an hour apart, so every line breaks there. Gaps are never filled.
 * - A missing or non-numeric value is null, never 0.
 * - Times are UTC, because the closes are of UTC hours.
 */
import { derivedMetricsOf, finiteOrNull, timeMs, type GapRow } from './timeline.ts';
import type { LinePoint, RegressionChannel, StructuralChannels } from './types/snapshot';

/** `structural_channels.series` of the hourly-close channels. */
export const CHANNEL_SERIES = 'nock_usd_hourly_close';
/** The closes of one line point (structural_channels.rs `CHANNEL_CLOSES`). */
export const CHANNEL_CLOSES = 20;
export const HOUR_MS = 3_600_000;
/**
 * The least height of the price axis, as a share of the price at its middle. Without it a
 * price that sat still (19 closes within 0.2% on 2026-12-02) fills the plot and its one
 * small step looks like a cliff. A display constant: it changes no figure.
 */
export const MIN_AXIS_SPAN_SHARE = 0.02;

/**
 * What there is to show.
 * - absent: the snapshot has no such block.
 * - before_hourly_closes: a block from before #200's channels, on total portfolio value.
 * - unavailable: the stored history could not be read; no channel and no close.
 * - insufficient: fewer than 20 closes; no channel (the closes there are may be drawn).
 * - stored_row: a stored row, which keeps each channel's times without points or closes.
 * - measured: channels with their line points.
 */
export type ChannelViewKind = 'absent' | 'before_hourly_closes' | 'unavailable' | 'insufficient' | 'stored_row' | 'measured';

export function structuralChannelsOf(data: unknown): StructuralChannels | null {
  const block = derivedMetricsOf(data as any)?.structural_channels;
  return block && typeof block === 'object' && !Array.isArray(block) ? (block as StructuralChannels) : null;
}

function channelsOf(block: StructuralChannels | null): RegressionChannel[] {
  return Array.isArray(block?.channels) ? block!.channels.filter((c) => !!c && typeof c === 'object') : [];
}

function pointsOf(line: unknown): LinePoint[] {
  return Array.isArray(line) ? (line as LinePoint[]) : [];
}

/** Whether the rule compared closes with a band: only then is "none found" a finding. */
export function breakRuleIsOn(block: StructuralChannels | null): boolean {
  return block?.break_rule?.state === 'on';
}

/** The channels that ended at a break, oldest first. Empty unless the rule is on. */
export function endedChannels(block: StructuralChannels | null): RegressionChannel[] {
  if (!breakRuleIsOn(block)) return [];
  return channelsOf(block).filter((c) => c.is_active === false && timeMs(c.break_point) !== null);
}

/** The live channel: the last of the list when it has not ended. */
export function liveChannel(block: StructuralChannels | null): RegressionChannel | null {
  const all = channelsOf(block);
  const last = all[all.length - 1];
  return last && last.is_active !== false ? last : null;
}

export function channelViewKind(block: StructuralChannels | null): ChannelViewKind {
  if (!block) return 'absent';
  if (block.series !== CHANNEL_SERIES) return 'before_hourly_closes';
  if (block.status === 'unavailable') return 'unavailable';
  const channels = channelsOf(block);
  if (block.status === 'insufficient' || channels.length === 0) return 'insufficient';
  const drawn = channels.some((c) => pointsOf(c.center_line).length > 0);
  return drawn ? 'measured' : 'stored_row';
}

// ---------------------------------------------------------------------------
// Chart model
// ---------------------------------------------------------------------------

/** One channel's series on the chart. Its keys index into the rows. */
export interface ChannelSeriesDef {
  /** Index in `channels[]`. */
  index: number;
  /** False for a ghost: a channel that ended at a break. */
  live: boolean;
  meanKey: string;
  /** [lower, upper] of the 1σ band. */
  band1Key: string;
  /** [lower, upper] of the 2σ band. */
  band2Key: string;
  /** The band the rule tests, from the channel's 20th close; null when the rule is off. */
  ruleUpperKey: string | null;
  ruleLowerKey: string | null;
  /**
   * How many closes the point's mean is of: 20 from `tested_from` on; before it, one more
   * at each point of a channel that started at a break, and null (fewer than 20, the count
   * not published) for one that started before the published window.
   */
  heldKey: string;
  startT: number;
  /** Its last drawn point: the break close for a ghost. */
  endT: number;
  breakT: number | null;
  breakSide: 'above' | 'below' | null;
  testedFromT: number | null;
  startedBy: 'break' | 'window' | null;
  points: number;
}

export interface ChannelBreak {
  t: number;
  side: 'above' | 'below' | null;
  /** The close at the break, where the marker sits; null when that close is not published. */
  close: number | null;
  /** Index in `channels[]` of the channel that ended here. */
  channelIndex: number;
}

export interface ChannelChartRow {
  t: number;
  /** A close with no close an hour before or after it: drawn as a dot, or it would vanish. */
  isolated?: boolean;
  close: number | null;
  [seriesKey: string]: number | null | [number, number] | boolean | undefined;
}

export interface ChannelChartModel {
  rows: Array<ChannelChartRow | GapRow>;
  gaps: GapRow[];
  channels: ChannelSeriesDef[];
  breaks: ChannelBreak[];
  /** The rule's `band_sigma` when the rule is on, else null. */
  ruleSigma: number | null;
  xDomain: [number, number];
  xTicks: number[];
  /** The x tick step, which picks the tick label's form. */
  xStepMs: number;
  yDomain: [number, number];
  yTicks: number[];
  /** Decimals an axis label needs to tell two ticks apart (at least 4). */
  yDecimals: number;
  closeCount: number;
}

/** "N hours with no close" between two closes `dt` apart. */
export function gapText(dtMs: number): string {
  const missing = Math.max(1, Math.round(dtMs / HOUR_MS) - 1);
  return `${missing} ${missing === 1 ? 'hour' : 'hours'} with no close`;
}

/**
 * Axis ticks on a 1-2-5 step that cover [lo, hi], and the domain they span. A flat series
 * (lo = hi) gets a domain 1% either side, so its line is not on the frame.
 */
export function niceAxis(lo: number, hi: number, target = 5): { domain: [number, number]; ticks: number[]; decimals: number } {
  if (!Number.isFinite(lo) || !Number.isFinite(hi)) return { domain: [0, 1], ticks: [0, 1], decimals: 4 };
  if (hi < lo) [lo, hi] = [hi, lo];
  if (hi === lo) {
    const pad = Math.abs(lo) * 0.01 || 1;
    lo -= pad;
    hi += pad;
  }
  const raw = (hi - lo) / target;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const norm = raw / mag;
  const step = (norm < 1.5 ? 1 : norm < 3 ? 2 : norm < 7 ? 5 : 10) * mag;
  const decimals = Math.max(4, Math.ceil(-Math.log10(step) - 1e-9));
  const round = (v: number) => Number(v.toFixed(Math.min(12, decimals + 2)));
  const first = Math.floor(lo / step + 1e-9);
  const last = Math.ceil(hi / step - 1e-9);
  const ticks: number[] = [];
  for (let i = first; i <= last; i++) ticks.push(round(i * step));
  return { domain: [ticks[0], ticks[ticks.length - 1]], ticks, decimals };
}

/** Time ticks on whole UTC hours: every 2 h up to half a day, 6 h up to two days, daily up to ten, then every other day. */
export function timeTicks(from: number, to: number): { ticks: number[]; stepMs: number } {
  const span = to - from;
  const stepMs = span <= 12 * HOUR_MS ? 2 * HOUR_MS : span <= 48 * HOUR_MS ? 6 * HOUR_MS : span <= 240 * HOUR_MS ? 24 * HOUR_MS : 48 * HOUR_MS;
  const ticks: number[] = [];
  for (let t = Math.ceil(from / stepMs) * stepMs; t <= to; t += stepMs) ticks.push(t);
  return { ticks, stepMs };
}

/**
 * The chart's rows, series and marks, or null when there is no close to draw (the block is
 * absent, is from before the hourly-close channels, could not be read, or is a stored row).
 */
export function channelChartModel(block: StructuralChannels | null): ChannelChartModel | null {
  if (!block || block.series !== CHANNEL_SERIES || block.status === 'unavailable') return null;
  const byTime = new Map<number, ChannelChartRow>();
  const rowAt = (t: number): ChannelChartRow => {
    let row = byTime.get(t);
    if (!row) {
      row = { t, close: null };
      byTime.set(t, row);
    }
    return row;
  };
  for (const p of pointsOf(block.closes)) {
    const t = timeMs(p?.time);
    if (t !== null) rowAt(t).close = finiteOrNull(p?.value);
  }
  const closeCount = [...byTime.values()].filter((r) => r.close !== null).length;
  if (closeCount === 0) return null;

  const ruleOn = breakRuleIsOn(block);
  const sigma = ruleOn ? finiteOrNull(block.break_rule?.band_sigma) : null;
  const ruleSigma = sigma !== null && sigma > 0 ? sigma : null;
  const values: number[] = [];
  for (const r of byTime.values()) if (r.close !== null) values.push(r.close);

  const channels: ChannelSeriesDef[] = [];
  const breaks: ChannelBreak[] = [];
  channelsOf(block).forEach((ch, index) => {
    const center = pointsOf(ch.center_line);
    if (center.length === 0) return;
    const def: ChannelSeriesDef = {
      index,
      live: ch.is_active !== false,
      meanKey: `m${index}`,
      band1Key: `a${index}`,
      band2Key: `b${index}`,
      ruleUpperKey: ruleSigma !== null ? `ru${index}` : null,
      ruleLowerKey: ruleSigma !== null ? `rl${index}` : null,
      heldKey: `n${index}`,
      startT: NaN,
      endT: NaN,
      breakT: ruleOn && ch.is_active === false ? timeMs(ch.break_point) : null,
      breakSide: ch.break_side === 'above' || ch.break_side === 'below' ? ch.break_side : null,
      testedFromT: timeMs(ch.tested_from),
      startedBy: ch.started_by === 'break' || ch.started_by === 'window' ? ch.started_by : null,
      points: 0,
    };
    center.forEach((p, i) => {
      const t = timeMs(p?.time);
      if (t === null) return;
      const row = rowAt(t);
      const mean = finiteOrNull(p?.value);
      const u1 = finiteOrNull(pointsOf(ch.upper_1sd)[i]?.value);
      const l1 = finiteOrNull(pointsOf(ch.lower_1sd)[i]?.value);
      const u2 = finiteOrNull(pointsOf(ch.upper_2sd)[i]?.value);
      const l2 = finiteOrNull(pointsOf(ch.lower_2sd)[i]?.value);
      row[def.meanKey] = mean;
      const full = def.testedFromT !== null && t >= def.testedFromT;
      row[def.heldKey] = full ? CHANNEL_CLOSES : def.startedBy === 'break' ? Math.min(CHANNEL_CLOSES, i + 1) : null;
      if (u1 !== null && l1 !== null) row[def.band1Key] = [l1, u1];
      if (u2 !== null && l2 !== null) {
        row[def.band2Key] = [l2, u2];
        values.push(l2, u2);
      }
      if (ruleSigma !== null && full) {
        // 1 and 2 are the published lines themselves; any other sigma is drawn from them.
        const upper = ruleSigma === 2 ? u2 : ruleSigma === 1 ? u1 : mean !== null && u1 !== null ? mean + ruleSigma * (u1 - mean) : null;
        const lower = ruleSigma === 2 ? l2 : ruleSigma === 1 ? l1 : mean !== null && u1 !== null ? mean - ruleSigma * (u1 - mean) : null;
        row[def.ruleUpperKey!] = upper;
        row[def.ruleLowerKey!] = lower;
        if (upper !== null && lower !== null) values.push(lower, upper);
      }
      if (def.points === 0) def.startT = t;
      def.endT = t;
      def.points += 1;
    });
    if (def.points === 0) return;
    channels.push(def);
    if (def.breakT !== null) {
      breaks.push({ t: def.breakT, side: def.breakSide, close: byTime.get(def.breakT)?.close ?? null, channelIndex: index });
    }
  });

  const sorted = [...byTime.values()].sort((a, b) => a.t - b.t);
  const rows: Array<ChannelChartRow | GapRow> = [];
  const gaps: GapRow[] = [];
  sorted.forEach((row, i) => {
    const prev = sorted[i - 1];
    const next = sorted[i + 1];
    if (prev && row.t - prev.t > HOUR_MS) {
      const dt = row.t - prev.t;
      const gap: GapRow = { gap: true, t: prev.t + Math.floor(dt / 2), time: gapText(dt), gapStart: prev.t, gapEnd: row.t, gapMs: dt };
      gaps.push(gap);
      rows.push(gap);
    }
    row.isolated = !((prev !== undefined && row.t - prev.t <= HOUR_MS) || (next !== undefined && next.t - row.t <= HOUR_MS));
    rows.push(row);
  });

  const first = sorted[0].t;
  const last = sorted[sorted.length - 1].t;
  const { ticks: xTicks, stepMs: xStepMs } = timeTicks(first, last);
  let lo = Math.min(...values);
  let hi = Math.max(...values);
  const least = ((lo + hi) / 2) * MIN_AXIS_SPAN_SHARE;
  if (hi - lo < least) {
    const mid = (lo + hi) / 2;
    lo = mid - least / 2;
    hi = mid + least / 2;
  }
  const y = niceAxis(lo, hi);
  return {
    rows,
    gaps,
    channels,
    breaks,
    ruleSigma,
    xDomain: [first, last],
    xTicks,
    xStepMs,
    yDomain: y.domain,
    yTicks: y.ticks,
    yDecimals: y.decimals,
    closeCount,
  };
}

/** The row at a time, for the tooltip. Break rows are never returned. */
export function channelRowAt(model: ChannelChartModel, t: unknown): ChannelChartRow | null {
  const n = typeof t === 'number' ? t : Number(t);
  if (!Number.isFinite(n)) return null;
  const row = model.rows.find((r) => r.t === n && (r as GapRow).gap !== true);
  return row ? (row as ChannelChartRow) : null;
}
