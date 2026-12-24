/**
 * The wallet's transaction inventory (#232): which transactions are stored, what is
 * missing, and one button that reads more of them from the chain.
 *
 * It stands last on the page and is quiet: no event, no push, no change to the
 * directive. A viewer who is not signed in sees the status and no button. There is no
 * field, and a hash is a link, never something to copy.
 *
 * There is no overall "complete", and nothing is drawn as a success: what is proved is
 * plain text, what is not is amber and says so in words. The wording and the behaviour
 * (the poll while a read runs and after it, the wait between reads, the 401, the 404) are in
 * ../inventory.ts, which is run in tests without a browser.
 */
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { api } from '../api/client';
import {
  INVENTORY_BUTTON,
  INVENTORY_NEVER_READ,
  INVENTORY_READ_NOTE,
  INVENTORY_RUNNING,
  INVENTORY_SIGN_IN_LINE,
  INVENTORY_TITLE,
  INVENTORY_TOKENS_LINE,
  INVENTORY_TOO_OLD,
  INVENTORY_VIEW_START,
  createInventoryController,
  inventoryEarlierLine,
  inventoryHeadline,
  inventoryIndexMissed,
  inventoryKnown,
  inventoryLeft,
  inventoryLines,
  inventoryNeverRead,
  inventoryTxUrl,
  inventoryWait,
  inventoryYears,
  onPageVisible,
  type InventoryController,
  type InventoryHash,
  type InventoryStatus,
  type InventoryViewState,
  type InventoryYearView,
} from '../inventory';
import { viewerToken } from '../viewerToken';

const MUTED = '#8b949e';
const TEXT = '#c9d1d9';
const BRIGHT = '#f0f6fc';
const AMBER = '#d29922';
const LINK = '#58a6ff';
const BORDER = '#30363d';
const WRAP: CSSProperties = { overflowWrap: 'anywhere', minWidth: 0, maxWidth: '100%' };

function HashList({ testId, label, hashes, note, small }: { testId: string; label: string; hashes: InventoryHash[]; note?: string | null; small: CSSProperties }) {
  return (
    <details data-testid={testId} style={{ ...small, marginTop: 4 }}>
      <summary style={{ cursor: 'pointer', color: TEXT, padding: '4px 0' }}>{label}</summary>
      {note ? <div>{note}</div> : null}
      <ul style={{ margin: 0, paddingLeft: 16, maxHeight: 260, overflowY: 'auto' }}>
        {hashes.map((h, i) => {
          const url = inventoryTxUrl(h.tx_hash);
          return (
            <li key={`${h.tx_hash ?? ''}-${i}`} style={{ marginBottom: 4 }}>
              {url ? (
                <a href={url} target="_blank" rel="noreferrer" style={{ color: LINK, fontFamily: 'monospace' }}>{h.tx_hash}</a>
              ) : (
                <span>{h.tx_hash ?? 'a hash that was not stated'}</span>
              )}
              <div>
                {typeof h.block === 'number' ? `Block ${h.block.toLocaleString('en-US')}: ` : ''}
                {h.reason ?? 'no reason given'}
              </div>
            </li>
          );
        })}
      </ul>
    </details>
  );
}

function Year({ view, small }: { view: InventoryYearView; small: CSSProperties }) {
  return (
    <div data-testid="inventory-year" data-year={view.year} style={{ border: `1px solid ${BORDER}`, borderRadius: 8, padding: '8px 12px', ...WRAP }}>
      <div style={{ color: BRIGHT, fontWeight: 600, marginBottom: 4 }}>{view.title}</div>
      {view.facts === null ? (
        <div data-testid="inventory-year-not-read" style={{ color: AMBER }}>Not read yet</div>
      ) : (
        <dl style={{ margin: 0 }}>
          {view.facts.map((f) => (
            <div key={f.id} data-testid={`inventory-${f.id}`} data-open={f.open ? 'true' : 'false'} style={{ marginBottom: 4 }}>
              <dt style={{ ...small, display: 'inline' }}>{f.label}: </dt>
              <dd style={{ margin: 0, display: 'inline', color: f.open ? AMBER : TEXT }}>{f.text}</dd>
              {f.detail ? <dd style={{ ...small, margin: 0 }}>{f.detail}</dd> : null}
            </div>
          ))}
        </dl>
      )}
      {view.notStored ? <HashList testId="inventory-hashes" {...view.notStored} small={small} /> : null}
      {view.notOnChain ? <HashList testId="inventory-gone" {...view.notOnChain} small={small} /> : null}
      {view.notes.map((n) => (
        <div key={n} data-testid="inventory-note" style={{ ...small, color: AMBER, marginTop: 4 }}>{n}</div>
      ))}
    </div>
  );
}

function StatusBody({ status, nowMs, small }: { status: InventoryStatus; nowMs: number; small: CSSProperties }) {
  const years = inventoryYears(status, nowMs);
  const earlier = inventoryEarlierLine(status);
  const known = inventoryKnown(status);
  const missed = inventoryIndexMissed(status);
  const notProved = (status.not_proved ?? []).filter((t) => typeof t === 'string');
  return (
    <>
      {years.length > 0 ? (
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(min(100%, 260px), 1fr))', gap: 10, marginTop: 10 }}>
          {years.map((y) => <Year key={y.year} view={y} small={small} />)}
        </div>
      ) : null}
      <div style={{ marginTop: 8 }}>
        {earlier ? <div data-testid="inventory-earlier" style={{ color: AMBER }}>{earlier}</div> : null}
        <div data-testid="inventory-known" data-open={known.open ? 'true' : 'false'} style={known.open ? { color: AMBER } : small}>{known.text}</div>
        {known.hashes.length > 0 ? <HashList testId="inventory-known-hashes" label="Show them" hashes={known.hashes} small={small} /> : null}
        {missed ? <div data-testid="inventory-index-missed" style={small}>{missed}</div> : null}
        <details data-testid="inventory-tokens" style={{ marginTop: 4 }}>
          <summary style={{ cursor: 'pointer', padding: '4px 0', color: TEXT }}>{INVENTORY_TOKENS_LINE}</summary>
          <ul style={{ ...small, margin: 0, paddingLeft: 16 }}>
            {notProved.map((t) => <li key={t} style={{ marginBottom: 4 }}>{t}</li>)}
          </ul>
        </details>
        <div style={small}>Years run by UTC time.</div>
      </div>
    </>
  );
}

export interface InventoryCardViewProps {
  state: InventoryViewState;
  signedIn: boolean;
  nowMs: number;
  onRead?: () => void;
  compact?: boolean;
}

/** The card. Presentational: no fetching, so it renders the same on the server and in tests. */
export function InventoryCardView({ state, signedIn, nowMs, onRead, compact }: InventoryCardViewProps) {
  const { status, error, tooOld, busy, message } = state;
  const small: CSSProperties = { color: MUTED, fontSize: compact ? 12 : '0.75rem', lineHeight: 1.5, ...WRAP };
  const reading = busy || status?.reading === true;
  const wait = inventoryWait(state.notBeforeMs, nowMs);
  const disabled = reading || wait > 0 || !onRead;
  const never = status !== null && inventoryNeverRead(status);
  const left = status ? inventoryLeft(status, nowMs) : null;

  const control = tooOld ? null : (
    <div data-testid="inventory-control" style={{ marginTop: 8 }}>
      {signedIn ? (
        <div style={{ display: 'flex', gap: 10, alignItems: 'center', flexWrap: 'wrap', minWidth: 0 }}>
          <button
            type="button"
            data-testid="inventory-read-button"
            onClick={onRead}
            disabled={disabled}
            style={{ background: '#21262d', color: disabled ? MUTED : BRIGHT, border: `1px solid ${BORDER}`, borderRadius: 6, padding: '10px 14px', fontSize: 12, letterSpacing: 1, cursor: reading ? 'wait' : disabled ? 'default' : 'pointer', maxWidth: '100%' }}
          >
            {reading ? 'READING THE CHAIN…' : wait > 0 ? `READ AGAIN IN ${wait} S` : INVENTORY_BUTTON}
          </button>
          {never ? null : <span style={small}>{INVENTORY_READ_NOTE}</span>}
        </div>
      ) : (
        <div data-testid="inventory-sign-in-line" style={small}>{INVENTORY_SIGN_IN_LINE}</div>
      )}
      <div role="status" aria-live="polite" data-testid="inventory-message" style={{ color: TEXT, ...WRAP }}>
        {message ? <div style={{ marginTop: 6 }}>{message}</div> : null}
      </div>
    </div>
  );

  return (
    <section
      data-testid="inventory-card"
      style={{ background: compact ? '#161b22' : '#111317', border: `1px solid ${compact ? BORDER : '#22262d'}`, borderRadius: compact ? 12 : 8, padding: compact ? 16 : '1rem', margin: compact ? '0 0 14px' : '1.25rem 0 0', fontSize: 13, lineHeight: 1.5, color: TEXT, boxSizing: 'border-box', ...WRAP }}
    >
      <h3 style={{ margin: '0 0 6px', fontSize: '0.8rem', fontWeight: 700, letterSpacing: '0.08em', color: '#94a3b8' }}>{INVENTORY_TITLE}</h3>
      {tooOld ? <div data-testid="inventory-too-old">{INVENTORY_TOO_OLD}</div> : null}
      {error ? (
        <div data-testid="inventory-error" style={{ color: AMBER }}>
          {status ? `The status could not be read again: ${error}. What is below is from before.` : `The status could not be read: ${error}. Nothing is known here about what is stored.`}
        </div>
      ) : null}
      {!status && !error && !tooOld ? <div data-testid="inventory-loading" style={small}>Asking the worker what is stored…</div> : null}
      {status ? (
        <div data-testid="inventory-headline" style={{ color: BRIGHT, fontWeight: 600 }}>{never ? INVENTORY_NEVER_READ : inventoryHeadline(status)}</div>
      ) : null}
      {status?.reading ? <div data-testid="inventory-running" style={{ color: AMBER }}>{INVENTORY_RUNNING}</div> : null}
      {left ? (
        <div data-testid="inventory-left" data-open={left.open ? 'true' : 'false'} style={{ marginTop: 6 }}>
          <span style={small}>{left.label}: </span>
          {inventoryLines(left.text).map((l, i) => (
            <span key={i} style={{ display: i === 0 ? 'inline' : 'block', color: left.open ? AMBER : TEXT }}>{l}</span>
          ))}
        </div>
      ) : null}
      {control}
      {status && !never ? <StatusBody status={status} nowMs={nowMs} small={small} /> : null}
    </section>
  );
}

/** How often the card looks at the clock and at the sign-in: every second while it counts down. */
const TICK_MS = 5_000;

export function InventoryCard({ compact }: { compact?: boolean }) {
  const [view, setView] = useState<InventoryViewState>(INVENTORY_VIEW_START);
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [token, setToken] = useState<string | null>(() => viewerToken());
  const controllerRef = useRef<InventoryController | null>(null);

  useEffect(() => {
    const controller = createInventoryController({
      api,
      viewerToken,
      now: () => Date.now(),
      later: (fn, ms) => {
        const t = setTimeout(fn, ms);
        return () => clearTimeout(t);
      },
      onChange: (s) => {
        setNowMs(Date.now());
        setView(s);
      },
    });
    controllerRef.current = controller;
    const stop = onPageVisible(document, () => void controller.load());
    return () => {
      stop();
      controller.dispose();
      controllerRef.current = null;
    };
  }, []);

  // On opening, and again when the sign-in changes: the button then stands beside figures
  // that are not older than it.
  useEffect(() => {
    void controllerRef.current?.load();
  }, [token]);

  const waiting = inventoryWait(view.notBeforeMs, nowMs) > 0;
  useEffect(() => {
    const t = setInterval(() => {
      setNowMs(Date.now());
      setToken(viewerToken());
    }, waiting ? 1_000 : TICK_MS);
    return () => clearInterval(t);
  }, [waiting]);

  return (
    <InventoryCardView
      state={view}
      signedIn={token !== null && token !== view.refusedToken}
      nowMs={nowMs}
      onRead={() => void controllerRef.current?.tap()}
      compact={compact}
    />
  );
}
