/**
 * The structural channels (#200, operator decision 2026-12-15): NOCK's USD price on hourly
 * closes with, per channel, the mean of its last 20 closes and its 1σ and 2σ bands.
 *
 * One axis, USD per NOCK. Before #200's channels the lines were a moving average of total
 * portfolio value on a dollar axis; nothing of that is drawn here. The price is the one
 * coloured series (the dashboard's NOCK price blue). The channel is neutral: a grey wash
 * for each band and a light line for the mean, so the eye follows the price against its
 * band. A channel that ended at a break is a ghost: the same marks, dimmer, stopping at
 * its break close, where a dashed line and a ▲ or ▼ say which side of the band the run
 * closed on. With the break rule off there is one channel and no such mark, and the
 * caption says that nothing was measured.
 *
 * The worker computes every figure (`derived_metrics.structural_channels`). All display
 * logic is in ../structuralChannels.ts and the words in ../channelWording.ts, which have
 * the tests. A measurement: it never changes the directive and nothing here is an input.
 */
import type { CSSProperties } from 'react';
import { Area, CartesianGrid, ComposedChart, Line, ReferenceArea, ReferenceDot, ReferenceLine, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import {
  CHANNEL_CAPTION,
  CHANNEL_MEASUREMENT_LINE,
  channelBreakCheckLine,
  channelBreakGlyph,
  channelCountLine,
  channelGapCaption,
  channelLegend,
  channelRuleLine,
  channelSettledLine,
  channelStatusLine,
  channelTickLabel,
  channelTooltipLines,
  utcStamp,
  type ChannelLegendItem,
} from '../channelWording';
import { channelChartModel, channelRowAt, channelViewKind, structuralChannelsOf, type ChannelChartModel } from '../structuralChannels';

/** The dashboard's NOCK price colour (the cost chart's spot line, the baseline chart's price line). */
const CLOSE_COLOR = '#38bdf8';
const MEAN_COLOR = '#e2e8f0';
const BAND_COLOR = '#94a3b8';
const MARK_COLOR = '#cbd5e1';
const SURFACE = '#111317';
const MUTED = '#8b949e';

/** Wider than this the chart stops growing, as the ladder shape chart does. */
export const CHANNEL_CHART_MAX_WIDTH = 800;

/** A ghost is the same marks at reduced strength. */
const GHOST = { band: 0.09, mean: 0.55, rule: 0.5 } as const;
const LIVE = { band: 0.16, mean: 1, rule: 0.9 } as const;

/** Draw only closes with no close an hour either side: a line needs two points. */
function isolatedCloseDot(props: any) {
  const { key, cx, cy, payload } = props ?? {};
  if (!payload?.isolated || !Number.isFinite(cx) || !Number.isFinite(cy)) return <g key={key} />;
  return <circle key={key} className="channel-close-isolated" cx={cx} cy={cy} r={2.5} fill={CLOSE_COLOR} stroke={CLOSE_COLOR} />;
}

function ChannelTooltip({ active, label, model, closesOutside }: { active?: boolean; label?: unknown; model: ChannelChartModel; closesOutside?: number | null }) {
  if (!active) return null;
  const row = channelRowAt(model, label);
  if (!row) return null;
  const [close, ...rest] = channelTooltipLines(model, row, closesOutside);
  const local = new Date(row.t).toLocaleDateString([], { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });
  return (
    <div style={{ background: '#161b22', border: '1px solid #30363d', borderRadius: 6, color: '#f0f6fc', padding: '8px 10px', fontSize: '0.78rem', maxWidth: 320 }}>
      <div style={{ fontWeight: 700, marginBottom: 4 }}>
        {utcStamp(row.t)} UTC <span style={{ color: MUTED, fontWeight: 400 }}>· {local} here</span>
      </div>
      <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontWeight: 700 }}>
        <span style={{ width: 12, height: 2, background: CLOSE_COLOR, display: 'inline-block' }} />
        {close}
      </div>
      {rest.map((line) => (
        <div key={line} style={{ color: '#e6edf3', marginTop: 2 }}>{line}</div>
      ))}
    </div>
  );
}

/**
 * The chart itself: one row per close on a numeric time axis, each channel under its own
 * keys so a ghost stops at its break and the next channel starts there. `width`/`height`
 * are supplied by ResponsiveContainer (or by a test).
 */
export function ChannelChartSvg({ model, closesOutside, width, height }: { model: ChannelChartModel; closesOutside?: number | null; width?: number; height?: number }) {
  // Ghosts first, so the live channel is drawn over them where two meet at a break.
  const ordered = [...model.channels].sort((a, b) => Number(a.live) - Number(b.live));
  return (
    <ComposedChart data={model.rows} width={width} height={height} margin={{ top: 22, right: 24, left: 8, bottom: 0 }}>
      <XAxis
        dataKey="t"
        type="number"
        scale="time"
        domain={model.xDomain}
        ticks={model.xTicks}
        tickFormatter={(t: number) => channelTickLabel(t, model.xStepMs, t === model.xTicks[0])}
        stroke="#334155"
        tick={{ fill: '#94a3b8', fontSize: 11 }}
        tickLine={false}
      />
      <YAxis
        stroke="#334155"
        tick={{ fill: '#94a3b8', fontSize: 11 }}
        domain={model.yDomain}
        ticks={model.yTicks}
        tickFormatter={(v: number) => `$${Number(v).toFixed(model.yDecimals)}`}
        width={model.yDecimals > 4 ? 76 : 66}
      />
      <CartesianGrid strokeDasharray="3 3" stroke="#222" />
      <Tooltip content={<ChannelTooltip model={model} closesOutside={closesOutside} />} cursor={{ stroke: '#475569', strokeWidth: 1 }} isAnimationActive={false} />
      {model.gaps.map((g) => (
        <ReferenceArea
          key={`gap-${g.gapStart}`}
          x1={g.gapStart}
          x2={g.gapEnd}
          fill="#64748b"
          fillOpacity={0.15}
          strokeOpacity={0}
          label={{ value: g.time, fill: '#94a3b8', fontSize: 10, position: 'insideTop' }}
        />
      ))}
      {ordered.flatMap((c) => {
        const s = c.live ? LIVE : GHOST;
        const cls = c.live ? 'channel-live' : 'channel-ghost';
        const marks = [
          <Area key={c.band2Key} className={`${cls} channel-band2`} dataKey={c.band2Key} type="linear" stroke="none" fill={BAND_COLOR} fillOpacity={s.band} connectNulls={false} activeDot={false} isAnimationActive={false} legendType="none" />,
          <Area key={c.band1Key} className={`${cls} channel-band1`} dataKey={c.band1Key} type="linear" stroke="none" fill={BAND_COLOR} fillOpacity={s.band} connectNulls={false} activeDot={false} isAnimationActive={false} legendType="none" />,
        ];
        if (c.ruleUpperKey && c.ruleLowerKey) {
          for (const key of [c.ruleUpperKey, c.ruleLowerKey]) {
            marks.push(
              <Line key={key} className={`${cls} channel-rule-band`} dataKey={key} type="linear" stroke={BAND_COLOR} strokeWidth={1} strokeOpacity={s.rule} dot={false} activeDot={false} connectNulls={false} isAnimationActive={false} legendType="none" />,
            );
          }
        }
        marks.push(
          <Line key={c.meanKey} className={`${cls} channel-mean`} dataKey={c.meanKey} type="linear" stroke={MEAN_COLOR} strokeWidth={1.5} strokeOpacity={s.mean} strokeDasharray={c.live ? undefined : '5 4'} dot={false} activeDot={false} connectNulls={false} isAnimationActive={false} legendType="none" />,
        );
        return marks;
      })}
      {model.breaks.map((b) => (
        <ReferenceLine
          key={`break-${b.t}`}
          className={`channel-break channel-break-${b.side ?? 'unknown'}`}
          x={b.t}
          stroke={BAND_COLOR}
          strokeWidth={1}
          strokeDasharray="6 4"
          strokeOpacity={0.8}
          label={{ value: channelBreakGlyph(b.side), position: 'top', fill: MARK_COLOR, fontSize: 11 }}
        />
      ))}
      <Line
        className="channel-close"
        dataKey="close"
        name="NOCK hourly close"
        type="linear"
        stroke={CLOSE_COLOR}
        strokeWidth={2}
        strokeLinejoin="round"
        strokeLinecap="round"
        dot={isolatedCloseDot}
        activeDot={{ r: 4, fill: CLOSE_COLOR, stroke: SURFACE, strokeWidth: 2 }}
        connectNulls={false}
        isAnimationActive={false}
      />
      {model.breaks
        .filter((b) => b.close !== null)
        .map((b) => (
          <ReferenceDot key={`break-dot-${b.t}`} className="channel-break-close" x={b.t} y={b.close as number} r={4} fill={CLOSE_COLOR} stroke={SURFACE} strokeWidth={2} isFront />
        ))}
    </ComposedChart>
  );
}

function LegendKey({ id }: { id: ChannelLegendItem['id'] }) {
  const box: CSSProperties = { display: 'inline-block', width: 16, verticalAlign: 'middle', marginRight: 6 };
  switch (id) {
    case 'close':
      return <span style={{ ...box, height: 2, background: CLOSE_COLOR }} />;
    case 'mean':
      return <span style={{ ...box, height: 2, background: MEAN_COLOR }} />;
    case 'band1':
      return <span style={{ ...box, height: 10, background: BAND_COLOR, opacity: 0.3 }} />;
    case 'band2':
      return <span style={{ ...box, height: 10, background: BAND_COLOR, opacity: LIVE.band }} />;
    case 'rule':
      return <span style={{ ...box, height: 1, background: BAND_COLOR }} />;
    case 'ghost':
      return <span style={{ ...box, height: 0, borderTop: `2px dashed ${MEAN_COLOR}`, opacity: 0.5 }} />;
    case 'break':
      return <span style={{ ...box, width: 0, height: 12, borderLeft: `1px dashed ${BAND_COLOR}` }} />;
  }
}

/**
 * The panel's content: the chart when there are closes to draw, and in every state the
 * words for what is and is not measured. Renders nothing when the snapshot has no such
 * block.
 */
export function StructuralChannelsChart({ data }: { data: unknown }) {
  const block = structuralChannelsOf(data);
  const kind = channelViewKind(block);
  if (kind === 'absent' || !block) return null;
  const model = channelChartModel(block);
  const small: CSSProperties = { marginTop: 6, fontSize: '0.75rem', color: MUTED, textAlign: 'center', overflowWrap: 'anywhere' };
  const status = channelStatusLine(kind, block);
  const hourly = kind !== 'before_hourly_closes';
  const settled = channelSettledLine(block.window);
  const breakCheck = channelBreakCheckLine(block);
  const gapCaption = model ? channelGapCaption(model.gaps) : null;
  return (
    <div data-testid="structural-channels" data-state={kind} data-rule={block.break_rule?.state ?? 'none'} style={{ minWidth: 0 }}>
      {status && (
        <div data-testid="structural-channels-status" style={{ ...small, marginTop: 0, marginBottom: 8, color: kind === 'measured' || kind === 'unavailable' ? '#f59e0b' : '#cbd5e1' }}>
          {status}
        </div>
      )}
      {model && (
        <>
          <div style={{ maxWidth: CHANNEL_CHART_MAX_WIDTH, margin: '0 auto' }}>
            <ResponsiveContainer width="100%" height={280}>
              <ChannelChartSvg model={model} closesOutside={block.break_rule?.closes_outside} />
            </ResponsiveContainer>
          </div>
          <div data-testid="structural-channels-legend" style={{ ...small, color: '#cbd5e1', display: 'flex', flexWrap: 'wrap', justifyContent: 'center', gap: '4px 16px' }}>
            {channelLegend(model).map((item) => (
              <span key={item.id}>
                <LegendKey id={item.id} />
                {item.text}
              </span>
            ))}
          </div>
          {gapCaption && <div style={small}>{gapCaption}</div>}
        </>
      )}
      {hourly && (
        <>
          <div data-testid="structural-channels-rule" style={{ ...small, color: '#cbd5e1' }}>{channelRuleLine(block)}</div>
          <div data-testid="structural-channels-count" style={{ ...small, color: '#cbd5e1' }}>{channelCountLine(block)}</div>
          {breakCheck && <div data-testid="structural-channels-break-check" style={small}>{breakCheck}</div>}
          {settled && <div data-testid="structural-channels-settled" style={{ ...small, color: '#f59e0b' }}>{settled}</div>}
          <div style={small}>{CHANNEL_CAPTION}</div>
          <div style={small}>{CHANNEL_MEASUREMENT_LINE}</div>
        </>
      )}
    </div>
  );
}
