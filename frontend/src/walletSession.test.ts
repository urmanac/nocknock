import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { createWalletSession, type PairingProvider } from './walletSession';
import { STALE_RELOAD_GAP_MS, STALE_RELOAD_KEY, mayReloadForStaleBuild, reloadOnStaleBuild } from './staleBuild';

// A stand-in for the WalletConnect SDK provider: it pairs with one account and can be
// told to end the pairing from the wallet's side. No value here is portfolio data.
const ACCOUNT = '0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266'; // Hardhat's first test account
function fakeProvider(opts: { resumed?: boolean; failDisconnect?: boolean } = {}) {
  const handlers: Record<string, Array<(...a: any[]) => void>> = {};
  const p: PairingProvider & { emit: (e: string, ...a: any[]) => void; connects: number } = {
    session: opts.resumed ? {} : undefined,
    accounts: opts.resumed ? [ACCOUNT] : [],
    connects: 0,
    async connect() { p.connects += 1; p.session = {}; p.accounts = [ACCOUNT]; },
    async disconnect() {
      if (opts.failDisconnect) throw new Error('relay unreachable');
      p.session = undefined; p.accounts = [];
    },
    on(e, l) { (handlers[e] ??= []).push(l); },
    emit(e, ...a) { (handlers[e] ?? []).forEach((l) => l(...a)); },
  };
  return p;
}

describe('one wallet pairing for the page (v0.10.0: unpair then pair needed a reload)', () => {
  it('pair, unpair, pair again: the second pairing gets a new provider, with no reload', async () => {
    const made: ReturnType<typeof fakeProvider>[] = [];
    const s = createWalletSession(async () => { const p = fakeProvider(); made.push(p); return p; });
    expect(await s.connect()).toBe(ACCOUNT);
    expect(s.account()).toBe(ACCOUNT);
    await s.disconnect();
    expect(s.account()).toBeUndefined();
    expect(await s.connect()).toBe(ACCOUNT);
    expect(made).toHaveLength(2);
    expect(made[1].connects).toBe(1);
  });

  it('every surface is told when the pairing changes, wherever it was made', async () => {
    const s = createWalletSession(async () => fakeProvider());
    const seen: Array<string | undefined> = [];
    const stop = s.subscribe(() => seen.push(s.account()));
    await s.connect(); // e.g. the sign-in bar pairs; the badge is a subscriber
    await s.disconnect();
    expect(seen).toEqual([ACCOUNT, undefined]);
    stop();
    await s.connect();
    expect(seen).toHaveLength(2);
  });

  it('a stored pairing is resumed on load without asking the wallet again', async () => {
    const p = fakeProvider({ resumed: true });
    const s = createWalletSession(async () => p);
    await s.getProvider();
    expect(s.account()).toBe(ACCOUNT);
    expect(await s.connect()).toBe(ACCOUNT);
    expect(p.connects).toBe(0);
  });

  it('a pairing ended in the wallet app clears the page and the provider', async () => {
    const made: ReturnType<typeof fakeProvider>[] = [];
    const s = createWalletSession(async () => { const p = fakeProvider(); made.push(p); return p; });
    await s.connect();
    made[0].emit('disconnect');
    expect(s.account()).toBeUndefined();
    await s.connect();
    expect(made).toHaveLength(2);
    // The replaced provider can no longer speak for the page.
    made[0].emit('accountsChanged', ['0x0000000000000000000000000000000000000001']);
    expect(s.account()).toBe(ACCOUNT);
  });

  it('a failed start-up is not kept: the next PAIR tries again', async () => {
    let calls = 0;
    const s = createWalletSession(async () => {
      calls += 1;
      if (calls === 1) throw new Error('relay unreachable');
      return fakeProvider();
    });
    await expect(s.connect()).rejects.toThrow('relay unreachable');
    expect(await s.connect()).toBe(ACCOUNT);
    expect(calls).toBe(2);
  });

  it('an unpair the relay could not be told about still unpairs the page', async () => {
    const s = createWalletSession(async () => fakeProvider({ failDisconnect: true }));
    await s.connect();
    await expect(s.disconnect()).rejects.toThrow('relay unreachable');
    expect(s.account()).toBeUndefined();
  });

  it('the badge reads the shared pairing, not its own copy', () => {
    const src = readFileSync(new URL('./components/LiteCockpit.tsx', import.meta.url), 'utf8');
    expect(src).toContain('React.useSyncExternalStore(subscribePairedAccount, pairedAccount');
    expect(src).not.toContain('setAccount(');
  });
});

describe('a tab left open across a deploy reloads itself once', () => {
  const env = (stored: string | null, now: number) => {
    const store = new Map<string, string>(stored === null ? [] : [[STALE_RELOAD_KEY, stored]]);
    let listener: ((e: { preventDefault?: () => void }) => void) | null = null;
    let reloads = 0;
    reloadOnStaleBuild({
      addEventListener: (type, l) => { if (type === 'vite:preloadError') listener = l; },
      storage: { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => { store.set(k, v); } },
      reload: () => { reloads += 1; },
      now: () => now,
    });
    return { fire: () => listener?.({}), reloads: () => reloads, store };
  };

  it('reloads on the first missing file and remembers when', () => {
    const e = env(null, 1_000_000);
    e.fire();
    expect(e.reloads()).toBe(1);
    expect(e.store.get(STALE_RELOAD_KEY)).toBe('1000000');
  });

  it('does not reload again within a minute, and does after it', () => {
    const soon = env('1000000', 1_000_000 + STALE_RELOAD_GAP_MS);
    soon.fire();
    expect(soon.reloads()).toBe(0);
    const later = env('1000000', 1_000_001 + STALE_RELOAD_GAP_MS);
    later.fire();
    expect(later.reloads()).toBe(1);
    expect(mayReloadForStaleBuild('not a number', 5)).toBe(true);
  });

  it('never reloads when it cannot remember that it did', () => {
    let reloads = 0;
    let listener: ((e: object) => void) | null = null;
    reloadOnStaleBuild({ addEventListener: (_t, l) => { listener = l; }, storage: null, reload: () => { reloads += 1; }, now: () => 1 });
    listener!({});
    expect(reloads).toBe(0);
  });
});

describe('the web server never lets a phone keep an old page (nginx.conf)', () => {
  const conf = readFileSync(new URL('../nginx.conf', import.meta.url), 'utf8');
  it('the page is revalidated every time; hashed assets are kept; a missing one is a 404', () => {
    const page = conf.slice(conf.indexOf('location / {'), conf.indexOf('location /assets/'));
    const assets = conf.slice(conf.indexOf('location /assets/'), conf.indexOf('location /v1/'));
    expect(page).toContain('add_header Cache-Control "no-cache" always;');
    expect(assets).toContain('try_files $uri =404;');
    expect(assets).not.toContain('/index.html');
    expect(assets).toContain('add_header Cache-Control "public, max-age=31536000, immutable";');
    // The 404 itself must not be cached for a year.
    expect(assets).not.toMatch(/immutable" always/);
  });
});
