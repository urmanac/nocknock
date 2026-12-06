/**
 * The exit preview card (snapshot 2.16.0): one folded quiet line in the tracked-positions
 * section and on the phone, with the card behind it.
 *
 * It answers one question: if the wallet's NOCK were sold now, which place returns the
 * most USDC, and how much less does the next place return. It is a measurement, a
 * preview and not a plan, so it is never at the top of the page, never coloured as a
 * call, and never opens by itself.
 *
 * Read top to bottom, at a glance:
 *
 * 1. The headline. Before a read, the question and the button; after one, one sentence
 *    with the place the worker named as returning more USDC, its USDC, the worker's
 *    difference and the next place, then the block and the read's age.
 * 2. A short table of the places that take the amount: USDC out (to the cent) and how
 *    far from the reference price. Routes the worker marked too shallow for the amount,
 *    and routes not quoted, fold into one line with each route and reason inside.
 * 3. What the sale would do: what would remain against the floor, and the cost coverage.
 * 4. The other amount (the NOCK above the floor) in one fold.
 * 5. Details in one fold: where the NOCK is, routes and hops, the reference pool, the
 *    worker's sentences, supply, depth, holder rank and the caveat.
 *
 * On a phone (`compact`) only the headline and the button are open; the rest is folded.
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
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { api } from '../api/client';
import { staleNote } from '../events';
import type { SyncStatus } from '../hooks/useFreshness';
import type { ExitPreview, ExitQuoteSize, ExitQuotes } from '../types/snapshot';
import { viewerToken } from '../viewerToken';
import {
  EXIT_NO_SWAP_PAGE_NO_NOTE,
  EXIT_READ_LABEL,
  EXIT_READ_NOTE,
  EXIT_SIGN_IN_LINE,
  EXIT_TITLE,
  EXIT_VIEW_START,
  createExitController,
  exitAboveFloorLine,
  exitAge,
  exitAmountToEnter,
  exitAmountsLine,
  exitDepthLine,
  exitHeadline,
  exitHolderRankLine,
  exitHopLine,
  exitIsStale,
  exitLockedHeader,
  exitLockedLine,
  exitNoReadLine,
  exitOtherSizeLabel,
  exitPageLabel,
  exitPageUrl,
  exitPreviewOf,
  exitQuestion,
  exitQuietLine,
  exitQuotesRead,
  exitReadLine,
  exitRouteLine,
  exitReferenceLine,
  exitRemainLine,
  exitSetAsideSummary,
  exitSignedIn,
  exitSizeHeading,
  exitSizeView,
  exitSnapshotLine,
  exitStatusLine,
  exitSupplyLine,
  exitWalletAtBlockLine,
  exitWalletLine,
  exitWithheldLine,
  vsReferenceWords,
  type ExitController,
  type ExitSizeView,
  type ExitViewState,
} from '../exit';

const MUTED = '#8b949e';
const TEXT = '#c9d1d9';
const BRIGHT = '#f0f6fc';
/** Routes left out of the table, as other cards mark a row that has no clean figure. */
const MUTED_AMBER = '#d29922';
const LINK = '#58a6ff';
const BORDER = '#30363d';
/** Long text breaks anywhere and never sets the card's width. */
const WRAP: CSSProperties = { overflowWrap: 'anywhere', wordBreak: 'break-word', minWidth: 0, maxWidth: '100%' };
/** A flex row that wraps; its children may shrink below their content. */
const ROW: CSSProperties = { display: 'flex', gap: 8, alignItems: 'baseline', flexWrap: 'wrap', minWidth: 0 };
const CELL: CSSProperties = { textAlign: 'left', verticalAlign: 'top', padding: '4px 8px 4px 0', ...WRAP };
const SUMMARY: CSSProperties = { cursor: 'pointer', ...WRAP };

/** How often the card looks at the clock (a read's age) and at the sign-in. */
const TICK_MS = 5_000;

/** A collapsed fold: one line, the rest behind it. */
function Fold({ testId, label, small, children }: { testId: string; label: ReactNode; small: CSSProperties; children: ReactNode }) {
  return (
    <details data-testid={testId} style={{ marginTop: 6, ...WRAP }}>
      <summary style={{ ...small, ...SUMMARY }}>{label}</summary>
      <div style={{ marginTop: 4, paddingLeft: 12, borderLeft: `1px solid ${BORDER}`, ...WRAP }}>{children}</div>
    </details>
  );
}

/** The places that take one amount, and the routes left out of it. */
function SizeTable({ view, withheldLine, small, compact }: { view: ExitSizeView; withheldLine: string; small: CSSProperties; compact?: boolean }) {
  const { rows } = view;
  const linked = rows.some((r) => r.swapUrl);
  const unlinked = rows.filter((r) => !r.swapUrl && !r.swapWithheld);
  const setAside = exitSetAsideSummary(view);
  return (
    <div data-testid="exit-size" data-size={view.size.id} style={{ marginTop: 8, ...WRAP }}>
      {rows.length > 0 ? (
        <div style={{ overflowX: 'auto', maxWidth: '100%' }}>
          <table data-testid="exit-places" style={{ borderCollapse: 'collapse', width: '100%', tableLayout: 'fixed', fontSize: compact ? 12 : '0.8rem', color: TEXT }}>
            <colgroup>
              <col style={{ width: '46%' }} />
              <col style={{ width: '24%' }} />
              <col style={{ width: '30%' }} />
            </colgroup>
            <thead>
              <tr>
                {['Place', 'USDC out', 'vs reference price'].map((h) => (
                  <th key={h} style={{ ...CELL, ...small, fontWeight: 400, letterSpacing: 1 }}>{h}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.venue} data-testid="exit-place" data-venue={r.venue} data-returns-more={r.returnsMore ? 'true' : 'false'} style={{ borderTop: `1px solid ${BORDER}` }}>
                  <td style={{ ...CELL, color: BRIGHT }}>
                    {r.venue}
                    {r.returnsMore ? (
                      <span data-testid="exit-returns-more" style={{ ...small, marginLeft: 6 }}>returns more</span>
                    ) : null}
                    <div style={small}>
                      {r.swapUrl ? (
                        <a data-testid="exit-swap-link" href={r.swapUrl} target="_blank" rel="noreferrer" aria-label={r.swapLabel} style={{ color: LINK, ...WRAP }}>
                          swap page on {new URL(r.swapUrl).hostname} ↗
                        </a>
                      ) : r.swapWithheld ? (
                        <span data-testid="exit-link-withheld" title={withheldLine}>swap page withheld</span>
                      ) : (
                        <span data-testid="exit-no-link">no swap page (why: below)</span>
                      )}
                    </div>
                  </td>
                  <td style={{ ...CELL, color: BRIGHT, fontWeight: 600 }}>{r.usdcCents}</td>
                  <td style={CELL}>{r.vsReference}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <div style={small}>No place takes this amount at this block.</div>
      )}
      {linked ? (
        <div style={{ ...small, marginTop: 2 }}>
          <strong data-testid="exit-amount" style={{ color: TEXT, fontWeight: 400 }}>{exitAmountToEnter(view.size.nock_in)}</strong>. Nothing is prefilled: the amount is entered there by you, NOCK → USDC, and signed in your own wallet.
        </div>
      ) : null}
      {unlinked.map((r) => (
        <div key={r.venue} data-testid="exit-swap-note" style={small}>
          {r.venue}: {r.swapNote ?? EXIT_NO_SWAP_PAGE_NO_NOTE}
        </div>
      ))}
      {setAside ? (
        <details data-testid="exit-set-aside" style={{ marginTop: 4, ...WRAP }}>
          <summary style={{ ...small, ...SUMMARY, color: MUTED_AMBER }}>{setAside}</summary>
          <ul style={{ margin: '4px 0 0', paddingLeft: 12, listStyle: 'none', ...WRAP }}>
            {view.setAside.map((p) => (
              <li key={p.venue} data-testid="exit-set-aside-place" data-venue={p.venue} style={{ ...small, marginTop: 2 }}>
                <span style={{ color: TEXT }}>{p.placeNote ? `${p.venue}: ${p.placeNote}` : p.venue}</span>
                <ul style={{ margin: 0, paddingLeft: 12, listStyle: 'none', ...WRAP }}>
                  {p.routes.map((r) => (
                    <li key={r.id} data-route-state={r.kind} style={WRAP}>
                      {r.route}: {r.usdc ?? 'not quoted'} · {r.reason}
                    </li>
                  ))}
                </ul>
              </li>
            ))}
          </ul>
        </details>
      ) : null}
    </div>
  );
}

/** Routes, hops, prices per NOCK and the worker's sentence, for one amount, in Details. */
function SizeDetails({ size, small }: { size: ExitQuoteSize; small: CSSProperties }) {
  return (
    <div data-testid="exit-size-details" data-size={size.id} style={{ marginTop: 6, ...WRAP }}>
      <div style={{ color: TEXT, ...WRAP }}>{exitSizeHeading(size)}</div>
      <div data-testid="exit-comparison" style={small}>{size.comparison}</div>
      {(size.venues ?? []).map((v) =>
        v.status === 'ok' && v.route ? (
          <div key={v.venue} data-testid="exit-route" style={small}>
            <span style={{ color: TEXT }}>{`${v.venue}: Route: ${v.route.label || 'route n/a'} [${v.route.id}]`}</span>
            {v.effective_price_usd ? ` · $${v.effective_price_usd} per NOCK` : ''}
            {v.vs_mid_pct ? ` · ${vsReferenceWords(v.vs_mid_pct)} the reference price` : ' · the reference price was not read'}
            {(v.route.hops ?? []).map((h) => (
              <div key={h.pool} style={{ fontFamily: 'monospace', ...WRAP }}>{exitHopLine(h)}</div>
            ))}
            {(v.routes_tried ?? [])
              .filter((r) => r.id !== v.route?.id && r.status === 'ok' && r.usdc_out && !r.drained)
              .map((r) => (
                <div key={r.id}>Also read: {exitRouteLine(r).text}</div>
              ))}
          </div>
        ) : null,
      )}
    </div>
  );
}

/** Everything the glance leaves out, in one fold. */
function Details({ preview, quotes, small }: { preview: ExitPreview; quotes?: ExitQuotes | null; small: CSSProperties }) {
  const read = exitQuotesRead(quotes);
  const status = quotes ? exitStatusLine(quotes) : null;
  return (
    <Fold testId="exit-details" small={small} label="Details: where the NOCK is, the routes, the reference price, the caveat">
      <div data-testid="exit-statement" style={small}>{preview.statement}</div>
      <div data-testid="exit-wallet" style={{ ...small, marginTop: 4 }}>{exitWalletLine(preview)}</div>
      <div style={small}>{exitLockedHeader(preview)}</div>
      {(preview.locked ?? []).length > 0 ? (
        <ul data-testid="exit-locked" style={{ ...small, margin: '2px 0 0', paddingLeft: 18 }}>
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
      {preview.floor?.text ? <div data-testid="exit-floor" style={{ ...small, marginTop: 4 }}>Floor: {preview.floor.text}</div> : null}
      {preview.basis?.text ? <div data-testid="exit-basis" style={small}>Cost: {preview.basis.text}</div> : null}
      <div data-testid="exit-amounts" style={small}>{exitAmountsLine(preview)}</div>
      {quotes && !read ? (
        <div data-testid="exit-quotes" data-status={quotes.status} style={{ ...small, marginTop: 4 }}>{status}</div>
      ) : null}
      {quotes && read ? (
        <div data-testid="exit-read-details" style={{ marginTop: 4, ...WRAP }}>
          {status ? <div data-testid="exit-status" style={{ ...small, color: MUTED_AMBER }}>{status}</div> : null}
          {[exitReferenceLine(quotes), exitWalletAtBlockLine(quotes), exitSnapshotLine(quotes)]
            .filter((l): l is string => !!l)
            .map((l) => (
              <div key={l} style={small}>{l}</div>
            ))}
          {quotes.sizes.map((s) => (
            <SizeDetails key={s.id} size={s} small={small} />
          ))}
          <div style={{ marginTop: 6 }}>
            {[exitSupplyLine(quotes), exitDepthLine(quotes), exitHolderRankLine(quotes)]
              .filter((l): l is string => !!l)
              .map((l) => (
                <div key={l} style={small}>{l}</div>
              ))}
          </div>
          <div data-testid="exit-caveat" style={{ ...small, marginTop: 4 }}>{quotes.caveat}</div>
        </div>
      ) : null}
      <div style={{ ...small, marginTop: 4 }}>{EXIT_READ_NOTE}</div>
    </Fold>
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
  const read = !!quotes && exitQuotesRead(quotes);
  const stale = read ? exitIsStale(quotes!, nowMs, receivedAtMs) : false;
  const withheldLine = read ? exitWithheldLine(exitAge(quotes!, nowMs, receivedAtMs)) : '';
  const sizes = read ? quotes!.sizes : [];
  const first = sizes.find((s) => s.id === 'wallet') ?? sizes[0];
  const others = sizes.filter((s) => s !== first);
  const remain = exitRemainLine(preview);
  const aboveFloor = exitAboveFloorLine(preview);

  const headline = read ? (
    <div data-testid="exit-quotes" data-status={quotes!.status} data-stale={stale ? 'true' : 'false'} style={{ marginTop: 4, ...WRAP }}>
      <div data-testid="exit-headline" style={{ color: BRIGHT, fontSize: compact ? 14 : '0.95rem', fontWeight: 600, lineHeight: 1.4, ...WRAP }}>
        {first ? exitHeadline(first) : 'No amount was quoted in this read.'}
      </div>
      <div data-testid="exit-read-line" style={small}>{exitReadLine(quotes!, nowMs, receivedAtMs)}</div>
      {quotes!.status === 'partial' ? (
        <div data-testid="exit-partial" style={{ ...small, color: MUTED_AMBER }}>Partial read: not everything could be read; what was not is said under Details.</div>
      ) : quotes!.status === 'unavailable' ? (
        <div style={{ ...small, color: MUTED_AMBER }}>{exitStatusLine(quotes!)}</div>
      ) : null}
    </div>
  ) : (
    <div data-testid={noRead ? 'exit-no-read' : 'exit-question'} style={{ color: BRIGHT, fontSize: compact ? 14 : '0.95rem', fontWeight: 600, lineHeight: 1.4, marginTop: 4, ...WRAP }}>
      {noRead ?? exitQuestion(preview)}
    </div>
  );

  const control = (
    <div data-testid="exit-read" style={{ marginTop: 8, ...WRAP }}>
      {noRead ? null : signedIn ? (
        <div style={ROW}>
          <button
            type="button"
            data-testid="exit-read-button"
            onClick={onRead}
            disabled={busy || !onRead}
            style={{ background: busy ? '#21262d' : '#0d1117', color: BRIGHT, border: `1px solid ${BORDER}`, borderRadius: 6, padding: '6px 12px', fontSize: compact ? 12 : '0.72rem', letterSpacing: 1, cursor: busy ? 'wait' : 'pointer', maxWidth: '100%', whiteSpace: 'normal' }}
          >
            {busy ? 'READING THE CHAIN…' : EXIT_READ_LABEL}
          </button>
          <span style={small}>Read-only: one read at one block; nothing is built, signed or sent.</span>
        </div>
      ) : (
        <div data-testid="exit-sign-in-line" style={small}>{EXIT_SIGN_IN_LINE}</div>
      )}
      {message ? (
        <div role="status" aria-live="polite" style={{ ...small, color: MUTED_AMBER, marginTop: 2 }}>{message}</div>
      ) : null}
      {!quotes && latestError ? (
        <div data-testid="exit-quotes" data-status="not_had" style={{ ...small, marginTop: 2 }}>
          Quotes: the read the worker holds could not be had ({latestError}).
        </div>
      ) : null}
    </div>
  );

  const body = read ? (
    <>
      {first ? <SizeTable view={exitSizeView(first, stale, withheldLine)} withheldLine={withheldLine} small={small} compact={compact} /> : null}
      {first?.id === 'wallet' && (remain || preview.basis?.text) ? (
        <div data-testid="exit-sale" style={{ marginTop: 8, ...WRAP }}>
          <div style={{ ...small, letterSpacing: 1 }}>WHAT THIS SALE WOULD DO</div>
          <div data-testid="exit-remain" style={WRAP}>{remain ?? preview.floor?.text}</div>
          {preview.basis?.text ? <div data-testid="exit-cost" style={WRAP}>{preview.basis.text}</div> : null}
        </div>
      ) : null}
      {others.map((s) => (
        <Fold key={s.id} testId="exit-other-size" small={small} label={exitOtherSizeLabel(s)}>
          <div data-testid="exit-other-headline" style={{ color: BRIGHT, fontWeight: 600, ...WRAP }}>{exitHeadline(s)}</div>
          {s.id === 'above_floor' && aboveFloor ? <div style={small}>{aboveFloor}</div> : null}
          <SizeTable view={exitSizeView(s, stale, withheldLine)} withheldLine={withheldLine} small={small} compact={compact} />
        </Fold>
      ))}
    </>
  ) : null;

  const details = <Details preview={preview} quotes={quotes} small={small} />;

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
      {snapshotNote ? <div style={small}>{snapshotNote}</div> : null}
      {headline}
      {compact && read ? (
        <>
          {control}
          <Fold testId="exit-more" small={small} label="The places, what the sale would do, the other amount, details">
            {body}
            {details}
          </Fold>
        </>
      ) : compact ? (
        <>
          {control}
          {details}
        </>
      ) : (
        <>
          {body}
          {control}
          {details}
        </>
      )}
    </section>
  );
}

/** The quiet form: one line, the card behind a collapsed <details>. Presentational. */
export function ExitQuietLineView(props: ExitCardViewProps) {
  return (
    <details data-testid="exit-quiet-line" style={{ color: MUTED, fontSize: props.compact ? 12 : '0.78rem', margin: '6px 0', ...WRAP }}>
      <summary style={SUMMARY}>{exitQuietLine(props.preview)}</summary>
      <ExitCardView {...props} />
    </details>
  );
}

/**
 * The exit preview where the page shows it: nothing without the snapshot's block (a
 * snapshot stored before 2.16.0), otherwise the folded line. Holds the read the worker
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
