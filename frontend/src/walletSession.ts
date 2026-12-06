/**
 * The one WalletConnect pairing of this page, as a small store (v0.10.0).
 *
 * Before this, each surface kept its own copy of "which account is paired" and the SDK
 * provider was created once and kept for the life of the page. Two things followed
 * (operator report, 2026-12-05: pairing again after an unpair needed a page reload):
 *
 * - a provider that had been disconnected, or whose first start-up had failed, was
 *   handed out again, and only a page reload made a new one;
 * - a pairing made or ended anywhere else (the sign-in bar, the wallet app itself) never
 *   reached the badge, which kept saying what it said when the page loaded.
 *
 * Here the provider is dropped when the pairing ends or its start-up fails, so the next
 * PAIR starts clean, and every surface reads the account from one place and is told when
 * it changes. The SDK is passed in, so this file is tested without it.
 */

export interface PairingProvider {
  session?: unknown;
  accounts?: string[];
  connect(): Promise<void>;
  disconnect(): Promise<void>;
  on(event: string, listener: (...args: any[]) => void): unknown;
}

export interface WalletSession<P extends PairingProvider> {
  /** The live provider, started on first use and again after a pairing ends. */
  getProvider(): Promise<P>;
  /** Pair, or resume a stored pairing; resolves with the account. */
  connect(): Promise<string>;
  /** End the pairing. The page forgets it even when the relay could not be told. */
  disconnect(): Promise<void>;
  /** The paired account, or undefined. */
  account(): string | undefined;
  /** Called whenever the paired account changes; returns the unsubscribe. */
  subscribe(listener: () => void): () => void;
}

export function createWalletSession<P extends PairingProvider>(init: () => Promise<P>): WalletSession<P> {
  let current: Promise<P> | null = null;
  let account: string | undefined;
  const listeners = new Set<() => void>();

  const setAccount = (next: string | undefined) => {
    if (next === account) return;
    account = next;
    listeners.forEach((l) => l());
  };

  const getProvider = (): Promise<P> => {
    if (current) return current;
    const mine: Promise<P> = init().then((p) => {
      // A provider that has been replaced must not speak for the page any more.
      const live = () => current === mine;
      p.on('accountsChanged', (accounts: string[] | undefined) => { if (live()) setAccount(accounts?.[0]); });
      p.on('connect', () => { if (live()) setAccount(p.accounts?.[0]); });
      // The wallet app ended the pairing: forget the account and this provider.
      p.on('disconnect', () => {
        if (!live()) return;
        current = null;
        setAccount(undefined);
      });
      if (live()) setAccount(p.session ? p.accounts?.[0] : undefined);
      return p;
    });
    current = mine;
    // A failed start-up is not kept: the next PAIR tries again instead of failing forever.
    mine.catch(() => { if (current === mine) current = null; });
    return mine;
  };

  return {
    getProvider,
    async connect() {
      const p = await getProvider();
      if (!p.session) await p.connect();
      const a = p.accounts?.[0];
      if (!a) throw new Error('WalletConnect session has no account');
      setAccount(a);
      return a;
    },
    async disconnect() {
      const mine = current;
      if (!mine) { setAccount(undefined); return; }
      try {
        const p = await mine;
        if (p.session) await p.disconnect();
      } finally {
        if (current === mine) current = null;
        setAccount(undefined);
      }
    },
    account: () => account,
    subscribe(listener) {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
  };
}
