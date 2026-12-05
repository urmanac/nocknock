import { describe, expect, it, vi } from 'vitest';
import { cadenceLine, describeSignInError, heartbeat, quietLine, signIn, utf8ToHex, type SignInDeps } from './viewer';
import { forgetViewer, rememberViewer, viewerAddress, viewerAuthHeader, viewerToken } from './viewerToken';
import type { PresenceResponse } from './api/client';

function memoryStore() {
  const m = new Map<string, string>();
  return {
    getItem: (k: string) => m.get(k) ?? null,
    setItem: (k: string, v: string) => void m.set(k, v),
    removeItem: (k: string) => void m.delete(k),
  };
}

const PRESENT: PresenceResponse = {
  viewer_present: true,
  present_for_seconds: 150,
  heartbeat_seconds: 60,
  sync_window_seconds: 300,
  idle_sync_window_seconds: 1800,
};

describe('viewer token', () => {
  it('is absent until a sign-in, then rides as a Bearer header, and is forgotten on sign-out', () => {
    const store = memoryStore();
    expect(viewerToken(store)).toBeNull();
    expect(viewerAuthHeader(store)).toEqual({});
    rememberViewer('abc123', '0xf39f', store);
    expect(viewerToken(store)).toBe('abc123');
    expect(viewerAddress(store)).toBe('0xf39f');
    expect(viewerAuthHeader(store)).toEqual({ Authorization: 'Bearer abc123' });
    forgetViewer(store);
    expect(viewerToken(store)).toBeNull();
    expect(viewerAuthHeader(store)).toEqual({});
  });

  it('reads as signed out when storage is unavailable', () => {
    expect(viewerToken(null)).toBeNull();
    expect(viewerAuthHeader(null)).toEqual({});
    expect(() => rememberViewer('t', 'a', null)).not.toThrow();
  });
});

describe('sign-in', () => {
  it('encodes the message as UTF-8 hex for personal_sign', () => {
    expect(utf8ToHex('hi')).toBe('0x6869');
    expect(utf8ToHex('a\nb')).toBe('0x610a62');
    expect(utf8ToHex('é')).toBe('0xc3a9');
  });

  it('has the wallet sign exactly the text the worker issued and keeps the token', async () => {
    const request = vi.fn().mockResolvedValue('0xsignature');
    const remember = vi.fn();
    const deps: SignInDeps = {
      account: async () => '0xF39Fd6e51aad88F6F4ce6aB8827279cffFb92266',
      provider: async () => ({ request }),
      challenge: vi.fn().mockResolvedValue({ nonce: 'n1', message: 'NockNock sign-in\n\nWallet: 0xf39f', expires_in_seconds: 300 }),
      verify: vi.fn().mockResolvedValue({ token: 'tok', expires_in_seconds: 2592000, heartbeat_seconds: 60 }),
      remember,
    };
    const out = await signIn(deps);
    const address = '0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266';
    expect(deps.challenge).toHaveBeenCalledWith(address);
    // One request to the wallet, and it is a message signature: never a transaction.
    expect(request).toHaveBeenCalledTimes(1);
    expect(request).toHaveBeenCalledWith({
      method: 'personal_sign',
      params: [utf8ToHex('NockNock sign-in\n\nWallet: 0xf39f'), address],
    });
    expect(deps.verify).toHaveBeenCalledWith(address, 'n1', '0xsignature');
    expect(remember).toHaveBeenCalledWith('tok', address);
    expect(out).toEqual({ address, heartbeatSeconds: 60 });
  });

  it('keeps nothing when the wallet declines or the worker refuses', async () => {
    const remember = vi.fn();
    const base: SignInDeps = {
      account: async () => '0xabc',
      provider: async () => ({ request: vi.fn().mockRejectedValue(Object.assign(new Error('User rejected the request.'), { code: 4001 })) }),
      challenge: vi.fn().mockResolvedValue({ nonce: 'n', message: 'm', expires_in_seconds: 300 }),
      verify: vi.fn(),
      remember,
    };
    await expect(signIn(base)).rejects.toThrow('User rejected');
    expect(base.verify).not.toHaveBeenCalled();

    const refused: SignInDeps = {
      ...base,
      provider: async () => ({ request: vi.fn().mockResolvedValue('0xsig') }),
      verify: vi.fn().mockRejectedValue(Object.assign(new Error('the signature was not made by the wallet it names'), { status: 401 })),
    };
    await expect(signIn(refused)).rejects.toThrow('not made by the wallet');

    const empty: SignInDeps = { ...base, provider: async () => ({ request: vi.fn().mockResolvedValue('') }) };
    await expect(signIn(empty)).rejects.toThrow('no signature');
    expect(remember).not.toHaveBeenCalled();
  });

  it('describes a declined request, a wallet that is not tracked and anything else', () => {
    expect(describeSignInError(Object.assign(new Error('User rejected the request.'), { code: 4001 }))).toBe(
      'Nothing was signed: the request was declined in the wallet.',
    );
    expect(describeSignInError(Object.assign(new Error('only a wallet in tracked_wallets can sign in'), { status: 403, code: 'NOT_A_TRACKED_WALLET' }))).toContain(
      'not the one this dashboard tracks',
    );
    expect(describeSignInError(new Error('boom'))).toBe('Sign-in did not complete: boom');
  });
});

describe('heartbeat', () => {
  const deps = (over: Partial<Parameters<typeof heartbeat>[0]> = {}) => ({
    hasToken: () => true,
    visible: () => true,
    presence: vi.fn().mockResolvedValue(PRESENT),
    forget: vi.fn(),
    ...over,
  });

  it('is sent only by a signed-in page that is on screen', async () => {
    const hidden = deps({ visible: () => false });
    expect(await heartbeat(hidden)).toEqual({ kind: 'skipped' });
    expect(hidden.presence).not.toHaveBeenCalled();

    const anonymous = deps({ hasToken: () => false });
    expect(await heartbeat(anonymous)).toEqual({ kind: 'skipped' });
    expect(anonymous.presence).not.toHaveBeenCalled();

    const present = deps();
    expect(await heartbeat(present)).toEqual({ kind: 'present', response: PRESENT });
    expect(present.presence).toHaveBeenCalledTimes(1);
  });

  it('forgets the token on 401 and keeps it through any other failure', async () => {
    const ended = deps({ presence: vi.fn().mockRejectedValue(Object.assign(new Error('sign in'), { status: 401 })) });
    expect(await heartbeat(ended)).toEqual({ kind: 'signed_out' });
    expect(ended.forget).toHaveBeenCalledTimes(1);

    // The phone left the LAN, or the worker is restarting: still signed in afterwards.
    for (const failure of [new TypeError('Failed to fetch'), Object.assign(new Error('bad gateway'), { status: 502 })]) {
      const down = deps({ presence: vi.fn().mockRejectedValue(failure) });
      expect(await heartbeat(down)).toEqual({ kind: 'unreachable' });
      expect(down.forget).not.toHaveBeenCalled();
    }
  });
});

describe('cadence line', () => {
  it('states the interval in force and what signing in changes', () => {
    expect(cadenceLine(false, 300, 1800)).toBe(
      'Not signed in: the chain is read every 30 minutes. Sign in with the tracked wallet to read it more often and to refresh on demand.',
    );
    expect(cadenceLine(true, 300, 1800)).toBe('Signed in: the chain is read every 5 minutes while this page is on screen.');
    expect(cadenceLine(true, 60, 1800)).toContain('every 1 minute while');
    expect(cadenceLine(true, 90, 1800)).toContain('every 1.5 minutes');
  });

  it('names no number the worker did not report', () => {
    expect(cadenceLine(false, undefined, undefined)).not.toMatch(/\d/);
    expect(cadenceLine(true, null, null)).not.toMatch(/\d/);
  });
});

describe('quiet line', () => {
  const snap = '2026-12-05T12:00:00Z';
  const now = Date.parse('2026-12-05T12:20:30Z');

  it('says when the cheap check last found nothing, and what it does not cover', () => {
    const line = quietLine('2026-12-05T12:15:00Z', snap, now)!;
    expect(line).toContain('Checked 6 minutes ago');
    expect(line).toContain('no transaction from the wallet and no NOCK transfer');
    expect(line).toContain('ETH');
    expect(quietLine('2026-12-05T12:20:20Z', snap, now)).toContain('under a minute ago');
    expect(quietLine('2026-12-05T12:19:20Z', snap, now)).toContain('1 minute ago');
  });

  it('says nothing without a check, or for a check older than the snapshot shown', () => {
    expect(quietLine(null, snap, now)).toBeNull();
    expect(quietLine(undefined, snap, now)).toBeNull();
    expect(quietLine('not a date', snap, now)).toBeNull();
    expect(quietLine('2026-12-05T11:59:00Z', snap, now)).toBeNull();
  });
});
