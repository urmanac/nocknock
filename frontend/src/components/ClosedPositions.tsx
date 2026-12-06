/**
 * Closed positions (issue #144): a separate note beside the tracked positions.
 *
 * - ClosedPositionsCard: on the dashboard, under the tracked-position cards.
 * - ClosedPositionsLiteCard: the same facts as one card of the Lite cockpit.
 *
 * Both render nothing when the snapshot lists no closed position, so an older snapshot
 * looks exactly as it did. A closed position is never drawn as a position card: it has
 * no value, no range and no fees to show. The wording lives in ../closedPositions.ts
 * and is unit-tested. Removing a config entry is the operator's; the one button (v0.10.0) untracks the rows
 * that were tracked from the chain, which changes no total.
 */
import { useState, type CSSProperties } from 'react';
import { api } from '../api/client';
import {
  CLOSED_NOT_COUNTED,
  closedFirstSeenText,
  closedPositionConfigHint,
  closedPositionFact,
  closedPositionName,
  closedPositionsHeader,
  closedPositionsOf,
  closedNeedsAttention,
  closedPositionsSummary,
  configClosed,
  untrackAllClosed,
  untrackAllLabel,
  untrackableClosed,
  type UntrackClient,
} from '../closedPositions';

const MUTED = '#8b949e';
const TEXT = '#c9d1d9';
const NOTE = '#fcd34d';
// Every line of an entry may carry the operator's config id, which can be long and
// have no space or hyphen in it: let it break anywhere instead of leaving the card.
const WRAP: CSSProperties = { overflowWrap: 'anywhere' };

export function ClosedPositionsCard({
  data,
  onChanged,
  client = api,
}: {
  data: any | null | undefined;
  /** Called after an untrack, so the page reads the new snapshot. */
  onChanged?: () => void;
  client?: UntrackClient;
}) {
  const closed = closedPositionsOf(data);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  if (closed.length === 0) return null;
  const rows = untrackableClosed(closed);
  const inConfig = configClosed(closed);
  const untrackAll = async () => {
    setBusy(true);
    const r = await untrackAllClosed(closed, client);
    setResult(r);
    setBusy(false);
    if (r.done > 0) onChanged?.();
  };
  // One line with the list behind it (v0.10.0): a closed position has nothing to decide,
  // unless its pool still supplies the spot price, which is never folded away.
  return (
    <details
      data-testid="closed-positions"
      open={closedNeedsAttention(closed) || undefined}
      style={{
        marginTop: 12,
        padding: '12px 14px',
        border: '1px dashed #30363d',
        borderRadius: 10,
        background: '#0d111766',
      }}
    >
      <summary data-testid="closed-positions-summary" style={{ fontSize: '0.78rem', color: MUTED, cursor: 'pointer' }}>
        {closedPositionsSummary(closed)}
      </summary>
      <div style={{ fontSize: '0.7rem', letterSpacing: 2, color: MUTED, margin: '8px 0' }}>
        {closedPositionsHeader(closed)} · {CLOSED_NOT_COUNTED.toUpperCase()}
      </div>
      {rows.length > 0 && (
        <div style={{ fontSize: '0.75rem', color: MUTED, marginBottom: 8, ...WRAP }}>
          <button
            type="button"
            data-testid="untrack-all-closed"
            onClick={untrackAll}
            disabled={busy}
            style={{ background: '#161b22', color: TEXT, border: '1px solid #30363d', borderRadius: 6, padding: '4px 10px', fontSize: '0.72rem', letterSpacing: 1, cursor: busy ? 'wait' : 'pointer', marginRight: 8 }}
          >
            {busy ? 'UNTRACKING…' : untrackAllLabel(rows.length)}
          </button>
          removes the {rows.length} tracked from the chain from this list; no total changes.
          {inConfig.length > 0 && ` ${inConfig.length} in config.yaml stay${inConfig.length === 1 ? 's' : ''} until the entry is removed there.`}
        </div>
      )}
      {result && (
        <div data-testid="untrack-all-result" style={{ fontSize: '0.75rem', color: result.ok ? '#a7f3d0' : '#fca5a5', marginBottom: 8, ...WRAP }}>{result.text}</div>
      )}
      {closed.map((c, i) => {
        const seen = closedFirstSeenText(c);
        return (
          <div key={c.position_id ?? c.config_id ?? i} style={{ fontSize: '0.78rem', lineHeight: 1.6, color: TEXT, marginBottom: 6, ...WRAP }}>
            <div style={{ fontWeight: 600 }}>{closedPositionName(c)}</div>
            <div style={{ color: NOTE }}>{closedPositionFact(c)}</div>
            <div style={{ color: MUTED }}>
              {CLOSED_NOT_COUNTED}; {closedPositionConfigHint(c)}
            </div>
            {seen && <div style={{ color: MUTED }}>{seen}</div>}
          </div>
        );
      })}
    </details>
  );
}

export function ClosedPositionsLiteCard({
  data,
  cardStyle,
  labelStyle,
  subStyle,
}: {
  /** The latest snapshot's `data`, or null while it loads. */
  data: any | null;
  cardStyle?: CSSProperties;
  labelStyle?: CSSProperties;
  subStyle?: CSSProperties;
}) {
  const closed = closedPositionsOf(data);
  if (closed.length === 0) return null;
  return (
    <section style={cardStyle} data-testid="closed-positions-lite">
      <div style={labelStyle}>{closedPositionsHeader(closed)}</div>
      <details open={closedNeedsAttention(closed) || undefined}>
      <summary style={{ ...subStyle, cursor: 'pointer' }}>{closedPositionsSummary(closed)}</summary>
      {closed.map((c, i) => (
        <div key={c.position_id ?? c.config_id ?? i} style={{ marginBottom: 6, ...WRAP }}>
          <div style={{ fontSize: 13, color: '#e6edf3' }}>{closedPositionName(c)}</div>
          <div style={{ ...subStyle, color: NOTE }}>{closedPositionFact(c)}</div>
          <div style={subStyle}>
            {CLOSED_NOT_COUNTED}; {closedPositionConfigHint(c)}
          </div>
        </div>
      ))}
      </details>
    </section>
  );
}
