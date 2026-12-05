/**
 * A page left open across a deploy (v0.10.0).
 *
 * The page loads some of its code only when it is needed (the WalletConnect pairing).
 * After a deploy those files have new names, so a tab opened before it asks for one that
 * is gone, and the button it belongs to does nothing until the page is reloaded by hand.
 * Vite reports that as a `vite:preloadError` event: the page then reloads itself, once.
 * A second failure within a minute is left alone, so a server that is really down cannot
 * make the page reload in a loop.
 */
export const STALE_RELOAD_KEY = 'nocknock.staleBuildReloadAt';
export const STALE_RELOAD_GAP_MS = 60_000;

/** True when the page may reload itself now: it has not just done so. */
export function mayReloadForStaleBuild(lastReloadAt: string | null, now: number): boolean {
  const last = lastReloadAt === null ? NaN : Number(lastReloadAt);
  return !Number.isFinite(last) || now - last > STALE_RELOAD_GAP_MS;
}

interface StaleBuildEnv {
  addEventListener: (type: string, listener: (e: { preventDefault?: () => void }) => void) => void;
  storage: Pick<Storage, 'getItem' | 'setItem'> | null;
  reload: () => void;
  now: () => number;
}

/** Reload once when a lazily loaded file of this build is gone. */
export function reloadOnStaleBuild(env: StaleBuildEnv): void {
  env.addEventListener('vite:preloadError', (e) => {
    let last: string | null = null;
    try { last = env.storage?.getItem(STALE_RELOAD_KEY) ?? null; } catch { /* storage refused: treat as never */ }
    if (!mayReloadForStaleBuild(last, env.now())) return;
    try { env.storage?.setItem(STALE_RELOAD_KEY, String(env.now())); } catch { return; }
    // With storage unavailable nothing would stop a loop, so the page is left as it is.
    if (!env.storage) return;
    e.preventDefault?.();
    env.reload();
  });
}
