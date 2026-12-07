/**
 * Below the ladder bottom (issue #198), inside the accumulation plan card: the alert's
 * stretch and low, the doubled LP tranches' label, the buy with the USDC saved by waiting,
 * the descriptive signals line, and any rule a setting still holds off. Zero input: every
 * number is the worker's. The top-of-page event carries the call to action.
 */
import type { BelowBottom } from '../belowBottom';
import { BELOW_BOTTOM_TITLE, belowBottomVisible, buyLine, doubleLabel, roomFigures, roomRows, rulesOff, savedLine } from '../belowBottom';

const muted = { fontSize: '0.72rem', color: '#8b949e' } as const;

export function BelowBottomCard({ belowBottom }: { belowBottom?: BelowBottom | null }) {
  const b = belowBottom;
  if (!b || !belowBottomVisible(b)) return null;
  const alert = b.alert;
  const label = doubleLabel(b);
  const buy = b.buy;
  const line = buyLine(b);
  const off = rulesOff(b);
  const rooms = roomRows(b);
  return (
    <div
      data-testid="below-bottom"
      style={{
        border: '1px solid #30363d',
        borderLeft: `3px solid ${b.below ? '#f59e0b' : '#30363d'}`,
        borderRadius: 6,
        padding: '10px 14px',
        marginBottom: 14,
        fontSize: '0.8rem',
        color: '#c9d1d9',
        lineHeight: 1.6,
      }}
    >
      <strong style={{ color: b.below ? '#f59e0b' : '#8b949e', letterSpacing: 1 }}>{BELOW_BOTTOM_TITLE}</strong>
      {alert ? <> · {alert.text}</> : b.below ? <> · NOCK ${b.spot_usd} is below your ${b.bottom_usd} ladder bottom.</> : null}
      {label && (
        <div>
          LP tranches: <strong style={{ color: '#f0f6fc' }}>{label}</strong>
          {b.double?.doubled_add_usd && b.double.status === 'applied' && (
            <> (${b.double.doubled_add_usd} of deposits instead of ${b.double.usual_add_usd})</>
          )}
          .
        </div>
      )}
      {rooms.map((r) => (
        <div key={r.position_id} data-testid="below-bottom-room" style={{ marginLeft: 12 }}>
          <span style={{ color: r.status === 'reanchored' ? '#f59e0b' : '#c9d1d9' }}>{roomFigures(r)}</span>
          <div style={muted}>{r.text}</div>
          {r.reanchor?.url && (
            <a
              href={r.reanchor.url}
              target="_blank"
              rel="noopener noreferrer"
              style={{ fontSize: '0.72rem', color: '#58a6ff' }}
            >
              OPEN NEW POSITION IN UNISWAP WEB APP ↗
            </a>
          )}
        </div>
      ))}
      {b.double?.status === 'reserve_invalid' && (
        <div data-testid="below-bottom-reserve-invalid" style={{ color: '#f59e0b' }}>
          LP tranches: {b.double.text}
        </div>
      )}
      {buy && line && (
        <div>
          <strong style={{ color: '#f0f6fc' }}>{line}</strong>
          {buy.status === 'stated' && (
            <div style={muted}>
              Saved by waiting: ${buy.saved_usdc}. {buy.ranges.map(savedLine).join(' ')} {buy.venue_note} A statement of the
              rule; NockNock signs nothing.
            </div>
          )}
        </div>
      )}
      {b.signals && (
        <div data-testid="below-bottom-signals">
          {b.signals.line.startsWith('Signals:') ? b.signals.line : `Signals: ${b.signals.line}`}
          <div style={muted}>{b.signals.note}</div>
        </div>
      )}
      {off.map((r) => (
        <div key={r.rule} style={muted}>
          {r.text}
        </div>
      ))}
    </div>
  );
}
