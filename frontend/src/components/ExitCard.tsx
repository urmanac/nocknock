/**
 * The exit preview card (snapshot 2.13.0): one folded quiet line in the tracked-positions
 * section and on the phone, with the card behind it.
 *
 * It is a measurement, a preview and not a plan, so it is never at the top of the page,
 * never coloured as a call, and never opens by itself. Folded, it says how much NOCK is
 * in the wallet. Open, it reads top to bottom: where the NOCK is and what is not in the
 * wallet, the floor line, the cost-coverage line, then the quotes.
 *
 * The quotes are read from the chain only on one tap of a signed-in viewer (READ EXIT
 * QUOTES); a viewer who is not signed in sees a plain line instead of the button. On
 * mount the card asks the worker once for the read it already holds, which costs
 * nothing (a read of the worker's memory). There is no field, no selector and no slider:
 * the amounts are the wallet's NOCK and the NOCK above the operator's own floor, taken
 * by the worker from its snapshot. A read always says its age, counted from the age the
 * worker states; after ten minutes its swap links are withheld. A place the worker sent
 * no swap page for (the Aerodrome v2 pool) shows no link and the worker's reason, on a
 * fresh read and on an old one. Nothing is built, signed or sent from here.
 *
 * The state behind the card (the held read on mount, the tap, the 401) is
 * `createExitController` in ../exit.ts, so it is run in tests without a browser.
 *
 * Every flex row wraps, every child may shrink and long text breaks anywhere, so nothing
 * leaks out of the card on a phone. Wording: ../exit.ts.
 */
import { Fragment, useEffect, useRef, useState, type CSSProperties } from 'react';
import { api } from '../api/client';
import { staleNote } from '../events';
import type { SyncStatus } from '../hooks/useFreshness';
import type { ExitPreview, ExitQuoteSize, ExitQuotes } from '../types/snapshot';
import { viewerToken } from '../viewerToken';
import {
  EXIT_READ_LABEL,
  EXIT_READ_NOTE,
  EXIT_SIGN_IN_LINE,
  EXIT_TITLE,
  EXIT_VIEW_START,
  createExitController,
  exitAge,
  exitAmountsLine,
  exitDepthLine,
  exitHolderRankLine,
  exitIsStale,
  exitLockedHeader,
  exitLockedLine,
  exitMidLine,
  exitNoReadLine,
  exitPageLabel,
  exitPageUrl,
  exitPreviewOf,
  exitQuietLine,
  exitQuotesRead,
  exitReadLine,
  exitSignedIn,
  exitSizeHeading,
  exitSnapshotLine,
  exitStatusLine,
  exitSupplyLine,
  exitVenueRow,
  exitWalletAtBlockLine,
  exitWalletLine,
  exitWithheldLine,
  type ExitController,
  type ExitVenueRow,
  type ExitViewState,
} from '../exit';

const MUTED = '#8b949e';
const TEXT = '#c9d1d9';
const BRIGHT = '#f0f6fc';
/** Drained and unavailable rows, as other cards mark a row that has no clean figure. */
const MUTED_AMBER = '#d29922';
const LINK = '#58a6ff';
const BORDER = '#30363d';
/** Long text breaks anywhere and never sets the card's width. */
const WRAP: CSSProperties = { overflowWrap: 'anywhere', wordBreak: 'break-word', minWidth: 0, maxWidth: '100%' };
/** A flex row that wraps; its children may shrink below their content. */
const ROW: CSSProperties = { display: 'flex', gap: 8, alignItems: 'baseline', flexWrap: 'wrap', minWidth: 0 };
const CELL: CSSProperties = { textAlign: 'left', verticalAlign: 'top', padding: '4px 8px 4px 0', ...WRAP };

/** How often the card looks at the clock (a read's age) and at the sign-in. */
const TICK_MS = 5_000;

function PlaceRows({ row, small, compact }: { row: ExitVenueRow; small: CSSProperties; compact?: boolean }) {
  const flagged = !row.ok || row.drained;
  const span = compact ? 3 : 4;
  const status = row.ok ? (row.drained ? 'drained' : 'ok') : 'unavailable';
  const place = (
    <>
      {row.venue}
      {row.returnsMore ? (
        <div data-testid="exit-returns-more" style={{ ...small, color: TEXT, letterSpacing: 1 }}>
          RETURNS MORE USDC{row.returnsMoreBy ? ` ${row.returnsMoreBy}` : ''}
        </div>
      ) : null}
    </>
  );
  const figures = (
    <>
      <td style={{ ...CELL, color: row.ok ? BRIGHT : MUTED_AMBER, fontWeight: 600 }}>
        {row.usdcOut}
        {row.drained ? <div style={{ ...small, color: MUTED_AMBER, letterSpacing: 1, fontWeight: 400 }}>DRAINED</div> : null}
      </td>
      <td style={CELL}>{row.price ?? 'n/a'}</td>
      <td style={CELL}>{row.vsMid ?? 'n/a'}</td>
    </>
  );
  return (
    <Fragment>
      {compact ? (
        // On a phone the place takes its own line, so a figure is never cut mid-number.
        <>
          <tr data-testid="exit-place" data-venue={row.venue} data-status={status} style={{ borderTop: `1px solid ${BORDER}` }}>
            <td colSpan={span} style={{ ...CELL, color: BRIGHT, paddingBottom: 0 }}>{place}</td>
          </tr>
          <tr>{figures}</tr>
        </>
      ) : (
        <tr data-testid="exit-place" data-venue={row.venue} data-status={status} style={{ borderTop: `1px solid ${BORDER}` }}>
          <td style={{ ...CELL, color: BRIGHT }}>{place}</td>
          {figures}
        </tr>
      )}
      <tr data-testid="exit-place-detail">
        <td colSpan={span} style={{ ...CELL, paddingBottom: 8 }}>
          {flagged && row.reason ? (
            <div data-testid="exit-place-reason" style={{ ...small, color: MUTED_AMBER }}>{row.reason}</div>
          ) : null}
          {row.ok ? (
            <div style={small}>
              <span style={{ color: TEXT }}>Route: {row.route}</span>
              {row.hops.map((h) => (
                <div key={h} style={{ fontFamily: 'monospace', ...WRAP }}>{h}</div>
              ))}
            </div>
          ) : null}
          {row.otherRoutes.length > 0 ? (
            <ul data-testid="exit-routes-tried" style={{ margin: '4px 0 0', paddingLeft: 0, listStyle: 'none', ...WRAP }}>
              {row.otherRoutes.map((r) => (
                <li key={r.id} data-route-state={r.state} style={small}>
                  Also read: {r.text}
                  {r.note ? <span style={{ color: MUTED_AMBER }}> ({r.note})</span> : null}
                </li>
              ))}
            </ul>
          ) : null}
          {row.ok ? (
            <div data-testid="exit-swap" style={{ marginTop: 6, ...WRAP }}>
              {row.swapUrl ? (
                <>
                  <div style={ROW}>
                    <a data-testid="exit-swap-link" href={row.swapUrl} target="_blank" rel="noreferrer" style={{ color: LINK, letterSpacing: 1, ...WRAP }}>
                      {row.swapLabel} ↗
                    </a>
                    <strong data-testid="exit-amount" style={{ color: BRIGHT, ...WRAP }}>{row.amountToEnter}</strong>
                  </div>
                  <div style={small}>Nothing is prefilled: the amount is entered there by you, NOCK → USDC, and signed in your own wallet.</div>
                </>
              ) : (
                <div data-testid="exit-no-link" style={small}>{row.noLinkLine}</div>
              )}
              {/* The worker's note stands beside the figure whether or not a link is drawn,
                  on a fresh read and on an old one. */}
              {row.swapNote ? <div data-testid="exit-swap-note" style={small}>{row.swapNote}</div> : null}
            </div>
          ) : null}
        </td>
      </tr>
    </Fragment>
  );
}

function SizeBlock({ size, stale, withheldLine, small, compact }: { size: ExitQuoteSize; stale: boolean; withheldLine: string; small: CSSProperties; compact?: boolean }) {
  const rows = (size.venues ?? []).map((v) => exitVenueRow(v, size, stale, withheldLine));
  return (
    <div data-testid="exit-size" data-size={size.id} style={{ marginTop: 10, ...WRAP }}>
      <div style={{ color: BRIGHT, fontWeight: 600, ...WRAP }}>{exitSizeHeading(size)}</div>
      {rows.length > 0 ? (
        <div style={{ overflowX: 'auto', maxWidth: '100%' }}>
          <table data-testid="exit-places" style={{ borderCollapse: 'collapse', width: '100%', tableLayout: 'fixed', fontSize: compact ? 11 : '0.75rem', color: TEXT }}>
            <thead>
              <tr>
                {(compact ? ['USDC out', 'Price per NOCK', 'Against the mid'] : ['Place', 'USDC out', 'Price per NOCK', 'Against the mid']).map((h) => (
                  <th key={h} style={{ ...CELL, color: MUTED, fontWeight: 400, letterSpacing: 1 }}>{h}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <PlaceRows key={r.venue} row={r} small={small} compact={compact} />
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <div style={small}>No place was asked for this amount.</div>
      )}
      <div data-testid="exit-comparison" style={{ color: BRIGHT, marginTop: 2, ...WRAP }}>{size.comparison}</div>
    </div>
  );
}

function Quotes({ quotes, nowMs, receivedAtMs, small, compact }: { quotes: ExitQuotes; nowMs: number; receivedAtMs?: number | null; small: CSSProperties; compact?: boolean }) {
  const status = exitStatusLine(quotes);
  if (!exitQuotesRead(quotes)) {
    return (
      <div data-testid="exit-quotes" data-status={quotes.status} style={{ marginTop: 8, ...WRAP }}>
        <div style={small}>{status}</div>
      </div>
    );
  }
  const stale = exitIsStale(quotes, nowMs, receivedAtMs);
  const withheldLine = exitWithheldLine(exitAge(quotes, nowMs, receivedAtMs));
  const lines = [exitWalletAtBlockLine(quotes), exitMidLine(quotes), exitSnapshotLine(quotes)].filter((l): l is string => !!l);
  const after = [exitSupplyLine(quotes), exitDepthLine(quotes), exitHolderRankLine(quotes)].filter((l): l is string => !!l);
  return (
    <div data-testid="exit-quotes" data-status={quotes.status} data-stale={stale ? 'true' : 'false'} style={{ marginTop: 8, ...WRAP }}>
      <div style={{ ...small, letterSpacing: 2 }}>EXIT QUOTES · NOCK → USDC · READ-ONLY</div>
      <div data-testid="exit-read-line" style={{ color: TEXT, ...WRAP }}>{exitReadLine(quotes, nowMs, receivedAtMs)}</div>
      {status ? <div data-testid="exit-status" style={{ ...small, color: MUTED_AMBER }}>{status}</div> : null}
      {lines.map((l) => (
        <div key={l} style={small}>{l}</div>
      ))}
      {quotes.sizes.map((s) => (
        <SizeBlock key={s.id} size={s} stale={stale} withheldLine={withheldLine} small={small} compact={compact} />
      ))}
      <div style={{ marginTop: 8 }}>
        {after.map((l) => (
          <div key={l} style={small}>{l}</div>
        ))}
      </div>
      <div data-testid="exit-caveat" style={{ ...small, marginTop: 6 }}>{quotes.caveat}</div>
    </div>
  );
}

export interface ExitCardViewProps {
  preview: ExitPreview;
  /** What the worker holds (or answered to the tap); null until it was asked. */
  quotes?: ExitQuotes | null;
  /** When the page received `quotes`, on the device's clock. With it the read's age is
   *  the worker's stated age plus the time since; without it, the block time against the
   *  device's clock. */
  receivedAtMs?: number | null;
  /** Why the held read could not be had, in words. */
  latestError?: string | null;
  nowMs: number;
  signedIn: boolean;
  busy?: boolean;
  /** Something to say under the button after a tap. */
  message?: string | null;
  onRead?: () => void;
  syncStatus?: SyncStatus;
  compact?: boolean;
}

/** The card. Presentational: no fetching, so it renders the same on the server and in tests. */
export function ExitCardView({ preview, quotes, receivedAtMs, latestError, nowMs, signedIn, busy = false, message, onRead, syncStatus, compact }: ExitCardViewProps) {
  const small: CSSProperties = { color: MUTED, fontSize: compact ? 11 : '0.72rem', lineHeight: 1.6, ...WRAP };
  const snapshotNote = syncStatus ? staleNote(syncStatus) : null;
  // Null when a read can be asked for; otherwise why there is nothing to quote.
  const noRead = exitNoReadLine(preview);
  return (
    <section
      data-testid="exit-card"
      data-status={preview.status}
      style={{ border: `1px solid ${BORDER}`, borderRadius: 10, padding: compact ? '8px 10px' : '10px 14px', margin: '8px 0', fontSize: compact ? 12 : '0.8rem', lineHeight: 1.5, color: TEXT, ...WRAP }}
    >
      <div style={ROW}>
        <span style={{ fontWeight: 700, letterSpacing: 1, color: BRIGHT }}>{EXIT_TITLE}</span>
        <span style={small}>a measurement, not a plan</span>
      </div>
      <div data-testid="exit-statement" style={{ ...small, marginTop: 2 }}>{preview.statement}</div>
      {snapshotNote ? <div style={small}>{snapshotNote}</div> : null}

      <div data-testid="exit-wallet" style={{ marginTop: 6, ...WRAP }}>{exitWalletLine(preview)}</div>
      <div style={{ marginTop: 4, ...WRAP }}>{exitLockedHeader(preview)}</div>
      {(preview.locked ?? []).length > 0 ? (
        <ul data-testid="exit-locked" style={{ margin: '2px 0 0', paddingLeft: 18, ...WRAP }}>
          {preview.locked.map((l) => {
            const url = exitPageUrl(l.page_url);
            return (
              <li key={l.position_id} style={WRAP}>
                {exitLockedLine(l)}
                {url ? (
                  <>
                    {' · '}
                    <a href={url} target="_blank" rel="noreferrer" style={{ color: LINK, ...WRAP }}>{exitPageLabel(url)}</a>
                  </>
                ) : null}
              </li>
            );
          })}
        </ul>
      ) : null}
      {preview.floor?.text ? <div data-testid="exit-floor" style={{ marginTop: 6, ...WRAP }}>Floor: {preview.floor.text}</div> : null}
      {preview.basis?.text ? <div data-testid="exit-basis" style={{ marginTop: 4, ...WRAP }}>Cost: {preview.basis.text}</div> : null}
      <div data-testid="exit-amounts" style={{ ...small, marginTop: 6 }}>{exitAmountsLine(preview)}</div>

      <div data-testid="exit-read" style={{ marginTop: 8, ...WRAP }}>
        {noRead ? (
          <div data-testid="exit-no-read" style={small}>{noRead}</div>
        ) : signedIn ? (
          <>
            <button
              type="button"
              data-testid="exit-read-button"
              onClick={onRead}
              disabled={busy || !onRead}
              style={{ background: busy ? '#21262d' : '#0d1117', color: BRIGHT, border: `1px solid ${BORDER}`, borderRadius: 6, padding: '6px 12px', fontSize: compact ? 12 : '0.72rem', letterSpacing: 1, cursor: busy ? 'wait' : 'pointer', maxWidth: '100%', whiteSpace: 'normal' }}
            >
              {busy ? 'READING THE CHAIN…' : EXIT_READ_LABEL}
            </button>
            <div style={{ ...small, marginTop: 2 }}>{EXIT_READ_NOTE}</div>
          </>
        ) : (
          <div data-testid="exit-sign-in-line" style={small}>{EXIT_SIGN_IN_LINE}</div>
        )}
        {message ? (
          <div role="status" aria-live="polite" style={{ ...small, color: MUTED_AMBER, marginTop: 2 }}>{message}</div>
        ) : null}
      </div>

      {quotes ? (
        <Quotes quotes={quotes} nowMs={nowMs} receivedAtMs={receivedAtMs} small={small} compact={compact} />
      ) : latestError ? (
        <div data-testid="exit-quotes" data-status="not_had" style={{ ...small, marginTop: 8 }}>
          Quotes: the read the worker holds could not be had ({latestError}).
        </div>
      ) : null}
    </section>
  );
}

/** The quiet form: one line, the card behind a collapsed <details>. Presentational. */
export function ExitQuietLineView(props: ExitCardViewProps) {
  return (
    <details data-testid="exit-quiet-line" style={{ color: MUTED, fontSize: props.compact ? 12 : '0.78rem', margin: '6px 0', ...WRAP }}>
      <summary style={{ cursor: 'pointer', ...WRAP }}>{exitQuietLine(props.preview)}</summary>
      <ExitCardView {...props} />
    </details>
  );
}

/**
 * The exit preview where the page shows it: nothing without the snapshot's block (a
 * snapshot stored before 2.13.0), otherwise the folded line. Holds the read the worker
 * answered with; asks for the held read once, and reads the chain only on the tap.
 */
export function ExitQuietLine({ data, syncStatus, compact }: { data: unknown; syncStatus?: SyncStatus; compact?: boolean }) {
  const preview = exitPreviewOf(data);
  const present = preview !== null;
  const [view, setView] = useState<ExitViewState>(EXIT_VIEW_START);
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [token, setToken] = useState<string | null>(() => viewerToken());
  // The held read on mount, the tap and the 401 are the controller's (../exit.ts). The
  // session bar owns the stored token and forgets a refused one on its next heartbeat.
  const controllerRef = useRef<ExitController | null>(null);

  // Once, when the block is first on screen: the read the worker already holds. It is a
  // read of the worker's memory and calls nothing. An answer that arrives after the card
  // is gone changes nothing.
  useEffect(() => {
    if (!present) return;
    const controller = createExitController({ api, viewerToken, now: () => Date.now(), onChange: setView });
    controllerRef.current = controller;
    void controller.loadHeld();
    return () => {
      controller.dispose();
      controllerRef.current = null;
    };
  }, [present]);

  // A read's age and the sign-in are looked at again every few seconds, so an old read
  // loses its links without waiting for a new snapshot.
  useEffect(() => {
    if (!present) return;
    const t = setInterval(() => {
      setNowMs(Date.now());
      setToken(viewerToken());
    }, TICK_MS);
    return () => clearInterval(t);
  }, [present]);

  if (!preview) return null;

  const onRead = async () => {
    await controllerRef.current?.tap();
    setToken(viewerToken());
    setNowMs(Date.now());
  };

  return (
    <ExitQuietLineView
      preview={preview}
      quotes={view.quotes}
      receivedAtMs={view.receivedAtMs}
      latestError={view.latestError}
      nowMs={nowMs}
      signedIn={exitSignedIn(token, view.refusedToken)}
      busy={view.busy}
      message={view.message}
      onRead={onRead}
      syncStatus={syncStatus}
      compact={compact}
    />
  );
}
