/**
 * The viewer's sign-in, heartbeat and refresh (presence-gated refresh).
 *
 * `ViewerSessionView` only draws. `ViewerSessionBar` holds the state: it reads /health
 * once a minute for the worker's intervals, sends the heartbeat while a signed-in page
 * is on screen, and tells its parent the age the snapshot should be judged against.
 */
import React from 'react';
import { api, type HealthResponse } from '../api/client';
import { cadenceLine, describeSignInError, heartbeat, quietLine, signIn, type WalletProvider } from '../viewer';
import { forgetViewer, rememberViewer, viewerAddress, viewerToken } from '../viewerToken';

const HEARTBEAT_MS = 60_000;
const HEALTH_MS = 60_000;

const box: React.CSSProperties = {
  background: '#161b22',
  border: '1px solid #30363d',
  borderRadius: 10,
  padding: '10px 14px',
  marginBottom: 12,
  fontSize: 12,
  color: '#8b949e',
  lineHeight: 1.6,
};
const button: React.CSSProperties = {
  background: '#21262d',
  color: '#c9d1d9',
  border: '1px solid #30363d',
  borderRadius: 6,
  padding: '6px 12px',
  fontSize: 12,
  cursor: 'pointer',
  marginRight: 8,
  marginTop: 8,
};

export interface ViewerSessionViewProps {
  signedIn: boolean;
  address?: string | null;
  activeSeconds?: number | null;
  idleSeconds?: number | null;
  quiet?: string | null;
  busy?: 'signing' | 'refreshing' | null;
  message?: string | null;
  onSignIn?: () => void;
  onSignOut?: () => void;
  onRefresh?: () => void;
}

export function ViewerSessionView(p: ViewerSessionViewProps) {
  const short = p.address ? `${p.address.slice(0, 6)}…${p.address.slice(-4)}` : null;
  return (
    <section style={box} aria-label="Viewer session">
      <div>{cadenceLine(p.signedIn, p.activeSeconds, p.idleSeconds)}</div>
      {p.quiet ? <div>{p.quiet}</div> : null}
      {p.signedIn ? (
        <div>
          <button type="button" style={button} onClick={p.onRefresh} disabled={p.busy != null}>
            {p.busy === 'refreshing' ? 'Reading the chain…' : 'Refresh now'}
          </button>
          <button type="button" style={button} onClick={p.onSignOut} disabled={p.busy != null}>
            Sign out{short ? ` ${short}` : ''}
          </button>
        </div>
      ) : (
        <div>
          <button type="button" style={button} onClick={p.onSignIn} disabled={p.busy != null}>
            {p.busy === 'signing' ? 'Waiting for the wallet…' : 'Sign in with wallet'}
          </button>
          <span> One signature. It sends no transaction, and the sign-in lasts 30 days from your last visit.</span>
        </div>
      )}
      {p.message ? (
        <div role="status" aria-live="polite" style={{ color: '#d29922', marginTop: 6 }}>
          {p.message}
        </div>
      ) : null}
    </section>
  );
}

/** A browser wallet (or a wallet app's own browser) when there is one, else WalletConnect. */
async function walletProvider(): Promise<WalletProvider> {
  const injected = (globalThis as { ethereum?: WalletProvider }).ethereum;
  if (injected && typeof injected.request === 'function') return injected;
  const wc = await import('../walletconnect');
  await wc.connectWallet();
  return (await wc.getProvider()) as unknown as WalletProvider;
}

async function walletAccount(): Promise<string> {
  const provider = await walletProvider();
  const accounts = (await provider.request({ method: 'eth_requestAccounts' })) as string[] | undefined;
  const account = accounts?.[0];
  if (!account) throw new Error('The wallet shared no account.');
  return account;
}

export function ViewerSessionBar({
  snapshotAt,
  onRefreshed,
  onWindow,
}: {
  snapshotAt?: string | null;
  onRefreshed?: () => void;
  /** The age, in seconds, the snapshot should be judged against right now. */
  onWindow?: (seconds: number) => void;
}) {
  const [signedIn, setSignedIn] = React.useState<boolean>(() => viewerToken() != null);
  const [health, setHealth] = React.useState<HealthResponse | null>(null);
  const [busy, setBusy] = React.useState<'signing' | 'refreshing' | null>(null);
  const [message, setMessage] = React.useState<string | null>(null);
  const onWindowRef = React.useRef(onWindow);
  onWindowRef.current = onWindow;

  const readHealth = React.useCallback(() => {
    api
      .health()
      .then((h) => {
        setHealth(h);
        if (typeof h.sync_window_seconds === 'number' && h.sync_window_seconds > 0) onWindowRef.current?.(h.sync_window_seconds);
      })
      .catch(() => {});
  }, []);

  const beat = React.useCallback(async () => {
    const outcome = await heartbeat({
      hasToken: () => viewerToken() != null,
      visible: () => typeof document === 'undefined' || document.visibilityState === 'visible',
      presence: api.presence,
      forget: forgetViewer,
    });
    if (outcome.kind === 'signed_out') {
      setSignedIn(false);
      setMessage('The sign-in ended (30 days without a visit, or signed out elsewhere).');
    }
    if (outcome.kind === 'present') readHealth();
  }, [readHealth]);

  React.useEffect(() => {
    readHealth();
    const t = setInterval(readHealth, HEALTH_MS);
    return () => clearInterval(t);
  }, [readHealth, snapshotAt]);

  React.useEffect(() => {
    if (!signedIn) return;
    void beat();
    const t = setInterval(() => void beat(), HEARTBEAT_MS);
    const onVisible = () => {
      if (document.visibilityState === 'visible') void beat();
    };
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      clearInterval(t);
      document.removeEventListener('visibilitychange', onVisible);
    };
  }, [signedIn, beat]);

  const onSignIn = async () => {
    setBusy('signing');
    setMessage(null);
    try {
      await signIn({
        account: walletAccount,
        provider: walletProvider,
        challenge: api.sessionChallenge,
        verify: api.sessionVerify,
        remember: rememberViewer,
      });
      setSignedIn(true);
    } catch (e) {
      setMessage(describeSignInError(e));
    } finally {
      setBusy(null);
    }
  };

  const onSignOut = async () => {
    await api.sessionEnd().catch(() => {});
    forgetViewer();
    setSignedIn(false);
    readHealth();
  };

  const onRefresh = async () => {
    setBusy('refreshing');
    setMessage(null);
    try {
      await api.ingestNow();
      onRefreshed?.();
      readHealth();
    } catch (e) {
      if ((e as { status?: unknown })?.status === 401) {
        forgetViewer();
        setSignedIn(false);
        setMessage('The sign-in ended. Sign in again to refresh.');
      } else {
        setMessage(`The refresh did not complete: ${e instanceof Error ? e.message : String(e)}`);
      }
    } finally {
      setBusy(null);
    }
  };

  return (
    <ViewerSessionView
      signedIn={signedIn}
      address={viewerAddress()}
      activeSeconds={health?.active_sync_window_seconds}
      idleSeconds={health?.idle_sync_window_seconds}
      quiet={quietLine(health?.last_quiet_check_at, snapshotAt, Date.now())}
      busy={busy}
      message={message}
      onSignIn={onSignIn}
      onSignOut={onSignOut}
      onRefresh={onRefresh}
    />
  );
}
