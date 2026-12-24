/**
 * The bet field (#196): the WETH/NOCK bets on their own, near the bet card.
 *
 * 1. The ranges: one bar per bet across a NOCK-per-WETH axis, in range or out of range, each
 *    labelled with its NFT id and its value; the pool's price is the vertical line. Bets
 *    only: no other position and no USD axis.
 * 2. The split: each bet and the field as 100% bars, NOCK beside WETH, valued at the bet
 *    pool's price, with the USD amounts in the labels and on hover.
 * 3. The field over time, from the stored snapshots the dashboard already loads.
 *
 * 4. The heavy-side levels (#196): the worker's sentence on the field's split against the
 *    operator's levels (a crossing since the previous snapshot, or the quiet line with the
 *    next levels), and the levels as dashed lines on the split graph.
 *
 * Measurements only: nothing is asked of the operator. With no bets, or only empty ones (#216), the
 * section is one quiet line; without a bet card it is absent. No input. The section is the `#bet-field` anchor
 * the heavy-side event links to.
 */
import type { CSSProperties } from 'react';
import { Area, AreaChart, Bar, BarChart, CartesianGrid, Cell, LabelList, Legend, ReferenceLine, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import { betSuggestionOf } from '../betSuggestion';
import {
  betFieldQuietLine,
  betFieldSeries,
  betRangeDomain,
  betRanges,
  betSplit,
  ethUsdOf,
  heavyLevels,
  heavyLevelsText,
  heavySideOf,
  noBetsHeld,
  pct1,
  splitBasisText,
  splitText,
  fieldPricedAt,
  usd2,
  whole,
  type BetSplitRow,
} from '../betField';
import type { HistoryEntry } from '../timeline';

const MUTED = '#8b949e';
const TEXT = '#c9d1d9';
const IN_RANGE = '#10b981';
const OUT_OF_RANGE = '#f59e0b';
const NOCK = '#c084fc';
const WETH = '#60a5fa';
const PRICE = '#e2b714';
const LEVEL = '#64748b';
const WRAP: CSSProperties = { overflowWrap: 'anywhere', minWidth: 0 };
const TOOLTIP = {
  contentStyle: { background: '#161b22', border: '1px solid #30363d', borderRadius: 6, color: '#f0f6fc' },
  itemStyle: { color: '#e6edf3', fontSize: '0.85rem' },
  labelStyle: { color: '#f0f6fc', fontWeight: 700, marginBottom: 4 },
};

const timeLabel = (t: number) => new Date(t).toLocaleDateString([], { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });

export function BetFieldSection({
  data,
  history = [],
  generatedAt,
  syncWindowSeconds,
}: {
  data: any;
  history?: HistoryEntry[];
  generatedAt?: string | null;
  syncWindowSeconds?: number | null;
}) {
  const b = betSuggestionOf(data);
  if (!b) return null;
  const small: CSSProperties = { color: MUTED, fontSize: '0.72rem', ...WRAP };
  const heavy = heavySideOf(b);
  if (noBetsHeld(b)) {
    return (
      <div id="bet-field" data-testid="bet-field-quiet" style={{ ...small, fontSize: '0.78rem', margin: '6px 0' }}>
        {heavy?.text ?? betFieldQuietLine()}
      </div>
    );
  }
  const levels = heavyLevels(heavy);
  const levelsText = heavyLevelsText(levels);
  const ethUsd = ethUsdOf(data);
  const ranges = betRanges(b);
  const split = betSplit(b, ethUsd);
  const splitRows: BetSplitRow[] = split.field ? [...split.rows, split.field] : split.rows;
  const over = betFieldSeries(history, data, generatedAt, syncWindowSeconds);
  const rangeData = ranges.bars.map((r) => ({ ...r, span: [r.low, r.high] as [number, number] }));
  return (
    <section id="bet-field" data-testid="bet-field" style={{ margin: '12px 0', padding: '12px 14px', border: '1px solid #30363d', borderRadius: 10, background: '#0d111766', color: TEXT, ...WRAP }}>
      <div style={{ fontSize: '0.7rem', letterSpacing: 2, color: MUTED, marginBottom: 6 }}>BET FIELD (WETH/NOCK BETS)</div>

      {/* 1. The ranges */}
      <div style={{ fontSize: '0.8rem', fontWeight: 600 }}>Ranges, NOCK per WETH</div>
      {ranges.bars.length > 0 && (
        <ResponsiveContainer width="100%" height={60 + ranges.bars.length * 38}>
          <BarChart data={rangeData} layout="vertical" margin={{ top: 18, right: 130, left: 24, bottom: 0 }}>
            <XAxis type="number" domain={betRangeDomain(ranges)} tickFormatter={(v) => whole(v)} stroke="#334155" tick={{ fill: '#94a3b8', fontSize: 11 }} />
            {/* Each bar carries its own label (NFT id and value), so the category axis is hidden. */}
            <YAxis type="category" dataKey="label" hide />
            <CartesianGrid strokeDasharray="3 3" stroke="#222" vertical={false} />
            {ranges.price !== null && (
              <ReferenceLine x={ranges.price} stroke={PRICE} strokeDasharray="4 4" label={{ value: `pool ${whole(ranges.price)}`, fill: PRICE, fontSize: 11, position: 'top' }} />
            )}
            <Tooltip {...TOOLTIP} formatter={(_v: any, _n: any, item: any) => [item.payload.text, item.payload.label]} />
            <Bar dataKey="span" name="Range (NOCK per WETH)" fillOpacity={0.7}>
              {rangeData.map((r) => (
                <Cell key={r.positionId} fill={r.inRange ? IN_RANGE : OUT_OF_RANGE} />
              ))}
              <LabelList dataKey="label" position="right" fill={TEXT} fontSize={11} />
            </Bar>
          </BarChart>
        </ResponsiveContainer>
      )}
      <div data-testid="bet-field-ranges" style={{ marginTop: 6, fontSize: '0.75rem', fontFamily: 'monospace', display: 'grid', gap: 2, ...WRAP }}>
        {ranges.bars.map((r) => (
          <span key={r.positionId} style={{ color: r.inRange ? IN_RANGE : OUT_OF_RANGE, ...WRAP }}>
            #{r.nftId}: {r.text}
          </span>
        ))}
        {ranges.notDrawn.map((t) => (
          <span key={t} style={small}>Not drawn: {t}.</span>
        ))}
        <span style={small}>
          {ranges.price !== null
            ? `Pool price ${whole(ranges.price)} NOCK per WETH${ranges.block !== null ? ` at block ${ranges.block}` : ''} (the line). Further right is more NOCK per WETH, NOCK cheaper against WETH.`
            : 'The bet pool was not read this cycle: no price line.'}{' '}
          <span style={{ color: IN_RANGE }}>■</span> in range <span style={{ color: OUT_OF_RANGE }}>■</span> out of range.
        </span>
      </div>

      {/* 2. The split */}
      <div style={{ fontSize: '0.8rem', fontWeight: 600, marginTop: 14 }}>Held as NOCK and as WETH, share of each bet's value</div>
      {splitRows.length > 0 && (
        <ResponsiveContainer width="100%" height={50 + splitRows.length * 34}>
          <BarChart data={splitRows} layout="vertical" margin={{ top: 10, right: 30, left: 10, bottom: 0 }}>
            <XAxis type="number" domain={[0, 100]} ticks={[0, 25, 50, 75, 100]} tickFormatter={(v) => `${v}%`} stroke="#334155" tick={{ fill: '#94a3b8', fontSize: 11 }} />
            <YAxis type="category" dataKey="name" width={80} stroke="#334155" tick={{ fill: '#cbd5e1', fontSize: 11 }} />
            <Tooltip
              {...TOOLTIP}
              formatter={(v: any, name: any, item: any) => {
                const r = item.payload as BetSplitRow;
                return name === 'NOCK' ? [`${pct1(Number(v))} · ${usd2(r.nockUsd)}`, 'NOCK'] : [`${pct1(Number(v))} · ${usd2(r.wethUsd)}`, 'WETH'];
              }}
            />
            {/* The operator's heavy-side levels, each on both sides: L% NOCK from the left,
                L% WETH from the right. Faint, unlabelled: the line under the graph names them. */}
            {levels.flatMap((l) => [
              <ReferenceLine key={`n${l}`} x={l} stroke={LEVEL} strokeDasharray="2 4" ifOverflow="hidden" />,
              <ReferenceLine key={`w${l}`} x={100 - l} stroke={LEVEL} strokeDasharray="2 4" ifOverflow="hidden" />,
            ])}
            <Bar dataKey="nockPct" stackId="split" name="NOCK" fill={NOCK} fillOpacity={0.8}>
              <LabelList dataKey="nockPct" position="insideLeft" fill="#0d1117" fontSize={11} formatter={(v: any) => (Number(v) >= 12 ? pct1(Number(v)) : '')} />
            </Bar>
            <Bar dataKey="wethPct" stackId="split" name="WETH" fill={WETH} fillOpacity={0.8}>
              <LabelList dataKey="wethPct" position="insideRight" fill="#0d1117" fontSize={11} formatter={(v: any) => (Number(v) >= 12 ? pct1(Number(v)) : '')} />
            </Bar>
            <Legend wrapperStyle={{ color: '#cbd5e1' }} formatter={(val) => <span style={{ color: '#cbd5e1' }}>{val}</span>} />
          </BarChart>
        </ResponsiveContainer>
      )}
      <div data-testid="bet-field-split" style={{ marginTop: 6, fontSize: '0.75rem', fontFamily: 'monospace', display: 'grid', gap: 2, ...WRAP }}>
        {splitRows.map((r) => (
          <span key={r.key} style={{ color: r.key === 'field' ? '#f0f6fc' : TEXT, fontWeight: r.key === 'field' ? 700 : 400, ...WRAP }}>
            {splitText(r)}
          </span>
        ))}
        {split.notSplit.map((t) => (
          <span key={t} style={small}>Not in the split: {t}.</span>
        ))}
        <span style={small}>{splitBasisText(b, ethUsd)}</span>
      </div>
      {heavy ? <HeavySideLine heavy={heavy} levelsText={levelsText} /> : null}

      {/* 3. The field over time */}
      <div style={{ fontSize: '0.8rem', fontWeight: 600, marginTop: 14 }}>The field over time, NOCK and WETH in USD</div>
      {over.drawn >= 2 ? (
        <ResponsiveContainer width="100%" height={200}>
          <AreaChart data={over.rows} margin={{ top: 10, right: 30, left: 0, bottom: 0 }}>
            <XAxis dataKey="t" type="number" scale="time" domain={['dataMin', 'dataMax']} ticks={over.ticks} tickFormatter={timeLabel} stroke="#334155" tick={{ fill: '#94a3b8', fontSize: 11 }} tickLine={false} />
            <YAxis stroke="#334155" tick={{ fill: '#94a3b8', fontSize: 11 }} tickFormatter={(v) => '$' + v} />
            <CartesianGrid strokeDasharray="3 3" stroke="#222" />
            <Tooltip {...TOOLTIP} labelFormatter={(t: any) => timeLabel(Number(t))} formatter={(v: any, name: any) => [usd2(Number(v)), name]} />
            <Area type="stepAfter" dataKey="nock" stackId="field" name="NOCK" stroke={NOCK} fill={NOCK} fillOpacity={0.35} connectNulls={false} />
            <Area type="stepAfter" dataKey="weth" stackId="field" name="WETH" stroke={WETH} fill={WETH} fillOpacity={0.35} connectNulls={false} />
            <Legend wrapperStyle={{ color: '#cbd5e1' }} formatter={(val) => <span style={{ color: '#cbd5e1' }}>{val}</span>} />
          </AreaChart>
        </ResponsiveContainer>
      ) : null}
      <div data-testid="bet-field-over-time" style={{ ...small, marginTop: 4 }}>{overTimeText(over.read, over.drawn, over.gaps.length)}</div>
    </section>
  );
}

/** The worker's heavy-side sentence: amber for the one cycle that measured a crossing,
 *  muted otherwise, with the levels and the field-only note. */
function HeavySideLine({ heavy, levelsText, compact }: { heavy: NonNullable<ReturnType<typeof heavySideOf>>; levelsText: string | null; compact?: boolean }) {
  const crossed = heavy.status === 'crossed';
  const small: CSSProperties = { color: MUTED, fontSize: compact ? 11 : '0.72rem', ...WRAP };
  return (
    <div data-testid="bet-field-heavy" data-status={heavy.status} style={{ marginTop: 8, display: 'grid', gap: 2, ...WRAP }}>
      <span style={{ color: crossed ? '#f59e0b' : TEXT, fontSize: compact ? 12 : '0.78rem', ...WRAP }}>{heavy.text}</span>
      {levelsText && !compact ? <span style={small}>{levelsText}</span> : null}
      {!compact ? <span style={small}>{heavy.field_only_note}</span> : null}
    </div>
  );
}

/** What the over-time chart drew, from what. */
export function overTimeText(read: number, drawn: number, gaps: number): string {
  const from = `From the ${read} stored snapshot${read === 1 ? '' : 's'} the dashboard already loads for its charts, with no request of its own`;
  if (drawn < 2) return `${from}: fewer than two hold a bet field that can be valued, so nothing is drawn.`;
  const gapText = gaps > 0 ? `; ${gaps} gap${gaps === 1 ? '' : 's'} with no snapshots` : '';
  return `${from}: ${drawn} drawn${gapText}. Each point values that snapshot's bets at its own bet pool price and ETH/USD.`;
}

/** The phone cockpit: the field's split as one compact bar and its line, or the quiet
 *  line. The ranges and the history are on the dashboard. */
export function BetFieldLite({ data }: { data: any }) {
  const b = betSuggestionOf(data);
  if (!b) return null;
  const small: CSSProperties = { color: MUTED, fontSize: 11, ...WRAP };
  const heavy = heavySideOf(b);
  if (noBetsHeld(b)) return <div id="bet-field" data-testid="bet-field-quiet" style={small}>{heavy?.text ?? betFieldQuietLine()}</div>;
  const split = betSplit(b, ethUsdOf(data));
  const f = split.field;
  return (
    <div id="bet-field" data-testid="bet-field-lite" style={{ marginTop: 6, fontSize: 12, color: TEXT, ...WRAP }}>
      <div style={{ fontSize: 11, letterSpacing: 1, color: MUTED }}>BET FIELD</div>
      {f && f.nockPct !== null && f.wethPct !== null ? (
        <div role="img" aria-label={splitText(f)} style={{ display: 'flex', height: 10, borderRadius: 4, overflow: 'hidden', margin: '4px 0', background: '#1f2937' }}>
          <div style={{ width: `${f.nockPct}%`, background: NOCK }} />
          <div style={{ width: `${f.wethPct}%`, background: WETH }} />
        </div>
      ) : null}
      {f ? <div style={WRAP}>{splitText(f)}</div> : null}
      {split.notSplit.map((t) => (
        <div key={t} style={small}>Not in the split: {t}.</div>
      ))}
      <div style={small}>
        <span style={{ color: NOCK }}>■</span> NOCK <span style={{ color: WETH }}>■</span> WETH, {fieldPricedAt(b)}.
      </div>
      {heavy ? <HeavySideLine heavy={heavy} levelsText={null} compact /> : null}
    </div>
  );
}
