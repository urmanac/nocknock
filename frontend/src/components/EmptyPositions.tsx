/**
 * Empty tracked positions (v0.10.0): one folded line under the position cards.
 *
 * A position that holds nothing (an emptied ladder NFT, a withdrawn range) stays tracked
 * and can be refilled; it no longer takes a whole card, a chart row and a legend entry.
 * Renders nothing when no tracked position is empty. Wording: ../quietPositions.ts.
 */
import type { CSSProperties } from 'react';
import { positionRangeText } from '../positions';
import { EMPTY_POSITIONS_NOTE, emptyPositionLine, emptyPositionsSummary, splitPositions } from '../quietPositions';

const MUTED = '#8b949e';
const TEXT = '#c9d1d9';
const WRAP: CSSProperties = { overflowWrap: 'anywhere' };

export function EmptyPositionsCard({ positions, compact }: { positions: any[] | null | undefined; compact?: boolean }) {
  const { empty } = splitPositions(positions);
  if (empty.length === 0) return null;
  return (
    <details
      data-testid="empty-positions"
      style={compact
        ? { marginTop: 6, ...WRAP }
        : { marginTop: 12, padding: '12px 14px', border: '1px dashed #30363d', borderRadius: 10, background: '#0d111766', ...WRAP }}
    >
      <summary style={{ fontSize: compact ? 12 : '0.78rem', color: MUTED, cursor: 'pointer' }}>
        {emptyPositionsSummary(empty.length)}
      </summary>
      <div style={{ fontSize: compact ? 11 : '0.72rem', color: MUTED, margin: '8px 0' }}>{EMPTY_POSITIONS_NOTE}</div>
      {empty.map(({ p }) => (
        <div key={p.position_id} data-testid="empty-position-row" style={{ fontSize: compact ? 12 : '0.78rem', lineHeight: 1.6, color: TEXT }}>
          {emptyPositionLine(p, positionRangeText(p))}
        </div>
      ))}
    </details>
  );
}
