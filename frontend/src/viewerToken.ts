/**
 * Where the viewer's session token is kept (presence-gated refresh). The token is what
 * the worker answers to a wallet sign-in; it is good for 30 days from its last use, so
 * looking at the dashboard needs no wallet connection once it is here. It never leaves
 * this browser except as the Authorization header of a request to the worker.
 */
const TOKEN_KEY = 'nocknock.viewer.token';
const ADDRESS_KEY = 'nocknock.viewer.address';

type Store = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

function defaultStore(): Store | null {
  try {
    return typeof localStorage !== 'undefined' ? localStorage : null;
  } catch {
    return null; // storage blocked (private mode): signed out, never an error
  }
}

export function viewerToken(store: Store | null = defaultStore()): string | null {
  const t = store?.getItem(TOKEN_KEY);
  return t && t.trim() !== '' ? t : null;
}

export function viewerAddress(store: Store | null = defaultStore()): string | null {
  return store?.getItem(ADDRESS_KEY) || null;
}

export function rememberViewer(token: string, address: string, store: Store | null = defaultStore()): void {
  store?.setItem(TOKEN_KEY, token);
  store?.setItem(ADDRESS_KEY, address);
}

export function forgetViewer(store: Store | null = defaultStore()): void {
  store?.removeItem(TOKEN_KEY);
  store?.removeItem(ADDRESS_KEY);
}

/** The Authorization header for a request that needs the session, or none. */
export function viewerAuthHeader(store: Store | null = defaultStore()): Record<string, string> {
  const t = viewerToken(store);
  return t ? { Authorization: `Bearer ${t}` } : {};
}
