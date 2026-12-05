/**
 * The signed-in viewer (presence-gated refresh).
 *
 * Every ingestion cycle costs the operator RPC compute units, so the worker reads the
 * chain every 30 minutes by itself and every 5 minutes only while a signed-in viewer is
 * on screen. Signing in is one `personal_sign` of a text the worker issues: it proves
 * the wallet, sends no transaction and spends nothing. The worker answers a session
 * token that lasts 30 days from its last use, so the wallet is not needed again to look.
 *
 * Everything here takes its dependencies as arguments, so the tests run without a
 * browser, a wallet or a worker.
 */
import type { PresenceResponse, SessionChallenge, SessionGrant } from './api/client';

/** An EIP-1193 provider: a browser wallet, a wallet app's own browser, or WalletConnect. */
export interface WalletProvider {
  request(args: { method: string; params?: unknown[] }): Promise<unknown>;
}

/** UTF-8 text as 0x hex: the form `personal_sign` takes its message in. */
export function utf8ToHex(text: string): string {
  let hex = '0x';
  for (const byte of new TextEncoder().encode(text)) hex += byte.toString(16).padStart(2, '0');
  return hex;
}

export interface SignInDeps {
  /** The wallet's account (it may open the wallet to connect). */
  account: () => Promise<string>;
  provider: () => Promise<WalletProvider>;
  challenge: (address: string) => Promise<SessionChallenge>;
  verify: (address: string, nonce: string, signature: string) => Promise<SessionGrant>;
  remember: (token: string, address: string) => void;
}

/**
 * Sign in: ask the worker for its text, have the wallet sign exactly that text, hand
 * the signature back and keep the token. Throws what the wallet or the worker said.
 */
export async function signIn(deps: SignInDeps): Promise<{ address: string; heartbeatSeconds: number }> {
  const address = (await deps.account()).toLowerCase();
  const challenge = await deps.challenge(address);
  const provider = await deps.provider();
  const signature = await provider.request({ method: 'personal_sign', params: [utf8ToHex(challenge.message), address] });
  if (typeof signature !== 'string' || signature.trim() === '') {
    throw new Error('The wallet returned no signature.');
  }
  const grant = await deps.verify(address, challenge.nonce, signature);
  deps.remember(grant.token, address);
  return { address, heartbeatSeconds: grant.heartbeat_seconds };
}

/** What a failed sign-in says. A wallet's refusal (code 4001) is not an error to shout about. */
export function describeSignInError(e: unknown): string {
  const { code, status, message } = (e ?? {}) as { code?: unknown; status?: unknown; message?: unknown };
  const text = typeof message === 'string' && message.trim() !== '' ? message : String(e);
  if (code === 4001 || /user rejected|user denied|rejected the request/i.test(text)) {
    return 'Nothing was signed: the request was declined in the wallet.';
  }
  if (code === 'NOT_A_TRACKED_WALLET' || status === 403) {
    return 'That wallet is not the one this dashboard tracks, so it cannot sign in here.';
  }
  return `Sign-in did not complete: ${text}`;
}

export type HeartbeatOutcome =
  | { kind: 'skipped' }
  | { kind: 'present'; response: PresenceResponse }
  | { kind: 'signed_out' }
  | { kind: 'unreachable' };

export interface HeartbeatDeps {
  hasToken: () => boolean;
  visible: () => boolean;
  presence: () => Promise<PresenceResponse>;
  forget: () => void;
}

/**
 * Tell the worker this viewer is on screen. Nothing is sent without a token or while
 * the page is hidden: a tab left open in the background must not keep the worker on its
 * short interval. A 401 means the session ended (30 days unused, or signed out
 * elsewhere): the token is forgotten. Any other failure leaves it alone.
 */
export async function heartbeat(deps: HeartbeatDeps): Promise<HeartbeatOutcome> {
  if (!deps.hasToken() || !deps.visible()) return { kind: 'skipped' };
  try {
    return { kind: 'present', response: await deps.presence() };
  } catch (e) {
    if ((e as { status?: unknown })?.status === 401) {
      deps.forget();
      return { kind: 'signed_out' };
    }
    return { kind: 'unreachable' };
  }
}

function minutes(seconds: number): string {
  const m = seconds / 60;
  const n = Number.isInteger(m) ? String(m) : m.toFixed(1);
  return `${n} minute${m === 1 ? '' : 's'}`;
}

/** The one line that says how often the chain is read, and why. Pure. */
export function cadenceLine(signedIn: boolean, activeSeconds?: number | null, idleSeconds?: number | null): string {
  const active = typeof activeSeconds === 'number' && activeSeconds > 0 ? activeSeconds : null;
  const idle = typeof idleSeconds === 'number' && idleSeconds > 0 ? idleSeconds : null;
  if (signedIn) {
    return active
      ? `Signed in: the chain is read every ${minutes(active)} while this page is on screen.`
      : 'Signed in: the chain is read on the short interval while this page is on screen.';
  }
  return idle
    ? `Not signed in: the chain is read every ${minutes(idle)}. Sign in with the tracked wallet to read it more often and to refresh on demand.`
    : 'Not signed in. Sign in with the tracked wallet to read the chain more often and to refresh on demand.';
}

/**
 * What the worker's cheap check last showed, or null when it has not run since the
 * snapshot. Pure. The check is two requests (the wallet's transaction count and the NOCK
 * token's transfers); it says nothing about the ETH price, which the snapshot keeps from
 * its own time.
 */
export function quietLine(lastQuietCheckAt: string | null | undefined, snapshotAt: string | null | undefined, nowMs: number): string | null {
  if (!lastQuietCheckAt) return null;
  const checked = Date.parse(lastQuietCheckAt);
  if (!Number.isFinite(checked)) return null;
  const snap = snapshotAt ? Date.parse(snapshotAt) : NaN;
  if (Number.isFinite(snap) && checked < snap) return null; // an older snapshot's check
  const ago = Math.max(0, Math.round((nowMs - checked) / 60000));
  const when = ago === 0 ? 'under a minute ago' : `${ago} minute${ago === 1 ? '' : 's'} ago`;
  return `Checked ${when}: no transaction from the wallet and no NOCK transfer since this snapshot, so it was not read again. Other prices (ETH, AERO) are as of the snapshot.`;
}
