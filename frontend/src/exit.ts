/**
 * The exit preview (snapshot 2.16.0): wording and guards for the card.
 *
 * Two things are shown, and they come from two places:
 *
 * - `derived_metrics.exit_preview`, attached to every full snapshot with no chain read:
 *   where the NOCK is (the wallet, and each position that holds NOCK with what it sits
 *   with), what remains against the operator's floor, and what the recorded cost covers.
 * - The exit quotes (NOCK in, USDC out, per place at one block), which the worker reads
 *   only when a signed-in viewer taps, holds in memory, and serves from memory.
 *
 * It is a measurement, a preview and not a plan. Every figure and every sentence of
 * fact is the worker's; the helpers here only group digits, round NOCK to four decimals
 * as the worker does and pick the frame. Nothing here sizes a sale, and there is no typed amount anywhere: the amounts
 * quoted are the wallet's NOCK and the NOCK above the operator's own floor.
 */
import { quoteBlockLine, swapLinkLabel, swapPageUrl } from './routeQuotes';
import type {
  ExitLockedPosition,
  ExitPreview,
  ExitQuoteSize,
  ExitQuotes,
  ExitRouteHop,
  ExitRouteTried,
  ExitVenueQuote,
} from './types/snapshot';

export const EXIT_TITLE = 'EXIT PREVIEW';

/** After this long a read is old: the text says its age and the swap links are withheld. */
export const EXIT_STALE_SECONDS = 600;

/** The worker's wait between two reads. */
export const EXIT_COOLDOWN_SECONDS = 60;

/** The plain line shown instead of the button to a viewer who is not signed in. */
export const EXIT_SIGN_IN_LINE = 'Sign in with wallet to read quotes';

export const EXIT_READ_LABEL = 'READ EXIT QUOTES';

/** Said beside the button: what one tap does, and what it does not. */
export const EXIT_READ_NOTE =
  'One tap asks the worker for one read-only set of contract reads at one block. It takes no amount, and nothing is built, signed or sent. The worker waits 60 s between reads.';

/** Said when the answer came from inside the cooldown and it is a read. */
export const EXIT_COOLDOWN_NOTE =
  'Inside the 60 s wait between reads: this is the read the worker already holds, not a new one.';

/** Said when a tap brought no read and the card keeps the read it was showing. */
export const EXIT_EARLIER_READ_SHOWN = 'The figures shown here are from the earlier read.';

/** The snapshot's exit block, or null (a snapshot stored before 2.16.0). */
export function exitPreviewOf(data: any): ExitPreview | null {
  const b = data?.derived_metrics?.exit_preview;
  if (!b || typeof b !== 'object') return null;
  // wallet_nock is null when the snapshot's wallet NOCK is not a plain number
  // (status "wallet_nock_unknown"); any other type is not this block.
  const wallet = b.wallet_nock;
  if (typeof b.status !== 'string' || !(typeof wallet === 'string' || wallet === null) || typeof b.total_nock !== 'string') return null;
  if (wallet === null && b.status === 'ok') return null;
  return b as ExitPreview;
}

/** A quotes body the card can draw, or null (another shape, an error page). */
export function exitQuotesOf(body: any): ExitQuotes | null {
  if (!body || typeof body !== 'object') return null;
  if (typeof body.status !== 'string' || !Array.isArray(body.sizes)) return null;
  return body as ExitQuotes;
}

/** True when the body holds a read to draw: a block was read. */
export function exitQuotesRead(q: ExitQuotes | null | undefined): boolean {
  return !!q && q.status !== 'not_read' && typeof q.block_number === 'number';
}

// ------------------------------------------------------------------
// Figures as words (formatting only; the same rules as the worker's exit_text.rs)
// ------------------------------------------------------------------

/** "187264.2333" → "187,264.2333". Anything that is not a plain decimal comes back as it came. */
export function grouped(decimal: string): string {
  const t = decimal.trim();
  const m = /^(-?)(\d+)(?:\.(\d*))?$/.exec(t);
  if (!m) return decimal;
  const whole = m[2].replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  return m[3] ? `${m[1]}${whole}.${m[3]}` : `${m[1]}${whole}`;
}

/** Cut (never rounded) to at most `places` decimals, trailing zeros dropped. */
export function cutDecimals(decimal: string, places: number): string {
  const t = decimal.trim();
  const dot = t.indexOf('.');
  if (dot < 0) return t;
  const kept = t.slice(dot + 1, dot + 1 + places).replace(/0+$/, '');
  return kept === '' ? t.slice(0, dot) : `${t.slice(0, dot)}.${kept}`;
}

/**
 * Rounded half up (away from zero) to at most `places` decimals, trailing zeros dropped,
 * by digits and never through a float: the worker's `round_decimals`.
 * ("187264.2332922150918107", 4) → "187264.2333"; ("999.99996", 4) → "1000". Anything
 * that is not a plain decimal comes back as it came.
 */
export function roundDecimals(decimal: string, places: number): string {
  const m = /^(-?)(\d+)(?:\.(\d*))?$/.exec(decimal.trim());
  if (!m) return decimal;
  const frac = m[3] ?? '';
  const kept = Math.min(frac.length, places);
  const digits = (m[2] + frac.slice(0, places)).split('').map(Number);
  if (frac.length > places && frac.charCodeAt(places) >= 53) {
    let i = digits.length - 1;
    while (i >= 0 && digits[i] === 9) digits[i--] = 0;
    if (i >= 0) digits[i] += 1;
    else digits.unshift(1);
  }
  const text = digits.join('');
  const whole = text.slice(0, text.length - kept).replace(/^0+(?=\d)/, '') || '0';
  const rest = text.slice(text.length - kept).replace(/0+$/, '');
  const sign = whole === '0' && rest === '' ? '' : m[1];
  return rest === '' ? `${sign}${whole}` : `${sign}${whole}.${rest}`;
}

/**
 * NOCK for a sentence: rounded half up to four decimals, grouped, as the snapshot and
 * the worker's sentences word it, so one balance reads the same on every line. The
 * exact amount stays in "Amount to enter".
 */
export function nockWords(decimal: string | null | undefined): string {
  return decimal && decimal.trim() !== '' ? grouped(roundDecimals(decimal, 4)) : 'n/a';
}

/** "0x85f1aa3a…d626" for a long address or pool id. */
export function shortPool(pool: string): string {
  return pool.length > 18 ? `${pool.slice(0, 10)}…${pool.slice(-4)}` : pool;
}

// ------------------------------------------------------------------
// The snapshot block
// ------------------------------------------------------------------

/** The folded line: a measurement, and that nothing is read until the operator asks. */
export function exitQuietLine(p: ExitPreview): string {
  if (exitWalletUnknown(p)) return "Exit preview: the wallet's NOCK is not stated in this snapshot · there is nothing to quote";
  if (p.status === 'no_wallet_nock') return 'Exit preview: no NOCK in the wallet · there is nothing to quote';
  return `Exit preview: ${nockWords(p.wallet_nock)} NOCK in the wallet · nothing is read until you ask`;
}

/** True when the block does not know how much NOCK the wallet holds (never read as zero). */
export function exitWalletUnknown(p: Pick<ExitPreview, 'status' | 'wallet_nock'>): boolean {
  return p.status === 'wallet_nock_unknown' || p.wallet_nock === null;
}

/** The worker's sentence for a wallet amount it could not take from the snapshot. */
export const EXIT_WALLET_NOCK_UNKNOWN =
  "The wallet's NOCK is not a plain number in this snapshot, so what one swap could sell is not stated.";

/** "In the wallet: 187,264.2333 NOCK of 195,449 NOCK held. …" */
export function exitWalletLine(p: ExitPreview): string {
  if (exitWalletUnknown(p)) return `In the wallet: not stated. ${EXIT_WALLET_NOCK_UNKNOWN} ${nockWords(p.total_nock)} NOCK held in total.`;
  return `In the wallet: ${nockWords(p.wallet_nock)} NOCK of ${nockWords(p.total_nock)} NOCK held. One swap sells only what is in the wallet.`;
}

/** What stands where the button would be when there is nothing a read could quote; null when a read can be asked for. */
export function exitNoReadLine(p: Pick<ExitPreview, 'status' | 'wallet_nock'>): string | null {
  if (exitWalletUnknown(p)) return "The wallet's NOCK is not known from this snapshot, so there is no amount to quote and no quotes to read.";
  if (p.status === 'no_wallet_nock') return 'The wallet holds no NOCK, so there is nothing one swap could sell and no quotes to read.';
  return null;
}

/** The line above the positions that hold NOCK, or that none does. */
export function exitLockedHeader(p: ExitPreview): string {
  const n = (p.locked ?? []).length;
  if (n === 0) return 'Not in the wallet: no tracked position holds NOCK.';
  return `Not in the wallet (${n} position${n === 1 ? '' : 's'}; NOCK in a position is not swappable until it is withdrawn in its venue's app):`;
}

/** "WETH/NOCK bet #6543553 (Aero CL): 631.6231 NOCK with WETH, staked in a gauge" */
export function exitLockedLine(l: ExitLockedPosition): string {
  const staked = l.staked_in_gauge ? ', staked in a gauge' : '';
  return `${l.label || 'a position'}: ${nockWords(l.nock)} NOCK with ${l.other_token || 'another token'}${staked}`;
}

/** A link that may be opened: https on app.aero.xyz or app.uniswap.org, else none. */
export function exitPageUrl(url: string | null | undefined): string | null {
  return url ? swapPageUrl('', url) : null;
}

/** "open its page on app.uniswap.org ↗" */
export function exitPageLabel(url: string): string {
  return `open its page on ${new URL(url).hostname} ↗`;
}

/** What each quoted amount is. */
export function exitSizeWords(id: string): string {
  if (id === 'wallet') return "the wallet's NOCK";
  if (id === 'above_floor') return 'the NOCK above your floor';
  return id;
}

/** "Amounts a read would quote: 187,264.2333 NOCK (the wallet's NOCK); 95,449 NOCK (…)." */
export function exitAmountsLine(p: ExitPreview): string {
  const sizes = (p.sizes ?? []).map((s) => `${nockWords(s.nock)} NOCK (${exitSizeWords(s.id)})`);
  if (sizes.length > 0) return `Amounts a read would quote: ${sizes.join('; ')}.`;
  return exitWalletUnknown(p)
    ? "Amounts a read would quote: none (the wallet's NOCK is not known from this snapshot)."
    : 'Amounts a read would quote: none (the wallet holds no NOCK).';
}

// ------------------------------------------------------------------
// Age of a read
// ------------------------------------------------------------------

/**
 * How old a read is, and how that is known.
 *
 * - `worker`: the worker stated the age on its own clock when it served the body
 *   (`age_seconds`), and the time since the page received it is added. The device's clock
 *   is used only for that difference, so a phone whose clock is wrong by minutes or hours
 *   still counts a read's age rightly.
 * - `device`: the body states no age (a worker that does not send one); the read's block
 *   time is set against the device's clock.
 * - `not_reported`: the read carries no time at all.
 * - `not_comparable`: the read's time is later than the device's clock, so the device
 *   cannot say how old it is. It is not called fresh.
 *
 * `seconds` is null in the last two, and a read whose age is not known keeps no link.
 */
export interface ExitAge {
  seconds: number | null;
  source: 'worker' | 'device' | 'not_reported' | 'not_comparable';
}

export function exitAge(q: Pick<ExitQuotes, 'quoted_at' | 'age_seconds'>, nowMs: number, receivedAtMs?: number | null): ExitAge {
  if (typeof q.age_seconds === 'number' && Number.isFinite(q.age_seconds) && typeof receivedAtMs === 'number') {
    const since = Math.max(0, Math.floor((nowMs - receivedAtMs) / 1000));
    return { seconds: Math.max(0, Math.floor(q.age_seconds)) + since, source: 'worker' };
  }
  if (!q.quoted_at) return { seconds: null, source: 'not_reported' };
  const t = Date.parse(q.quoted_at);
  if (Number.isNaN(t)) return { seconds: null, source: 'not_reported' };
  if (t > nowMs) return { seconds: null, source: 'not_comparable' };
  return { seconds: Math.floor((nowMs - t) / 1000), source: 'device' };
}

/** The read's age in seconds, or null when it is not known (see `exitAge`). */
export function exitAgeSeconds(q: Pick<ExitQuotes, 'quoted_at' | 'age_seconds'>, nowMs: number, receivedAtMs?: number | null): number | null {
  return exitAge(q, nowMs, receivedAtMs).seconds;
}

/** True once a read is more than ten minutes old. A read whose age is not known counts as old. */
export function exitIsStale(q: Pick<ExitQuotes, 'quoted_at' | 'age_seconds'>, nowMs: number, receivedAtMs?: number | null): boolean {
  const age = exitAgeSeconds(q, nowMs, receivedAtMs);
  return age === null || age > EXIT_STALE_SECONDS;
}

/**
 * The age in words, whole units cut down, as the worker's MCP text says it: "read 40
 * seconds ago", "read 5 minutes ago", from 120 minutes "read 2 hours ago", from 48 hours
 * "read 3 days ago".
 */
export function exitAgeWords(ageSeconds: number): string {
  const s = Math.max(0, Math.floor(ageSeconds));
  const [n, unit] = s < 60 ? [s, 'second'] : s < 120 * 60 ? [Math.floor(s / 60), 'minute'] : s < 48 * 3600 ? [Math.floor(s / 3600), 'hour'] : [Math.floor(s / 86_400), 'day'];
  return `read ${n} ${unit}${n === 1 ? '' : 's'} ago`;
}

/** "read 14 minutes ago" once a read is old; null while it is within ten minutes. */
export function exitStaleNote(ageSeconds: number | null): string | null {
  if (ageSeconds === null || ageSeconds <= EXIT_STALE_SECONDS) return null;
  return exitAgeWords(ageSeconds);
}

/** Said in place of a link on an old read. */
export const EXIT_LINK_WITHHELD = 'Swap page: withheld (the read is more than 10 minutes old).';
/** Said in place of a link on a read that carries no time. */
export const EXIT_LINK_WITHHELD_NO_TIME = "Swap page: withheld (the read's time was not reported).";
/** Said in place of a link when the device's clock is behind the read's time. */
export const EXIT_LINK_WITHHELD_CLOCK = "Swap page: withheld (the read's time is later than this device's clock, so its age is not known).";

/** The line that stands where a link would be on a read whose links are withheld. */
export function exitWithheldLine(age: ExitAge): string {
  if (age.source === 'not_reported') return EXIT_LINK_WITHHELD_NO_TIME;
  if (age.source === 'not_comparable') return EXIT_LINK_WITHHELD_CLOCK;
  return EXIT_LINK_WITHHELD;
}

/**
 * "block 66,880,123 · 2026-12-06 14:13:20 UTC · read 4 minutes ago", and for an old read
 * "… · read 14 minutes ago; the swap links are withheld from a read this old".
 */
export function exitReadLine(q: Pick<ExitQuotes, 'block_number' | 'quoted_at' | 'age_seconds'>, nowMs: number, receivedAtMs?: number | null): string {
  const at = quoteBlockLine(q);
  const age = exitAge(q, nowMs, receivedAtMs);
  if (age.source === 'not_comparable') return `${at} · its time is later than this device's clock, so its age is not known; the swap links are withheld`;
  if (age.seconds === null) return `${at} · its time was not reported; the swap links are withheld`;
  const words = exitAgeWords(age.seconds);
  return age.seconds > EXIT_STALE_SECONDS ? `${at} · ${words}; the swap links are withheld from a read this old` : `${at} · ${words}`;
}

// ------------------------------------------------------------------
// The quotes
// ------------------------------------------------------------------

/** "4.41% under the mid" / "1.36% above the mid" / "at the mid", from the signed figure. */
export function vsMidWords(pct: string | null | undefined): string {
  if (pct === null || pct === undefined || pct.trim() === '') return 'the mid was not read';
  const t = pct.trim();
  if (!/[1-9]/.test(t)) return 'at the mid';
  if (t.startsWith('-')) return `${t.replace(/^-+/, '')}% under the mid`;
  return `${t.replace(/^\++/, '')}% above the mid`;
}

/** "Mid: $0.00945088 per NOCK on the Uniswap v4 USDC/NOCK 3% pool (the price source)." */
export function exitMidLine(q: Pick<ExitQuotes, 'reference'>): string {
  const r = q.reference;
  if (!r || !r.mid_usd) return 'Mid: not read, so no figure is given against it.';
  return `Mid: $${r.mid_usd} per NOCK on the ${r.label || 'reference pool'}.`;
}

/**
 * "Reference price (the mid): $0.00945088 per NOCK on the Uniswap v4 USDC/NOCK 3% pool
 * (the price source)." Every figure the card gives against the reference price is the
 * worker's, against this.
 */
export function exitReferenceLine(q: Pick<ExitQuotes, 'reference'>): string {
  const r = q.reference;
  if (!r || !r.mid_usd) return 'Reference price (the mid): not read, so no figure is given against it.';
  return `Reference price (the mid): $${r.mid_usd} per NOCK on the ${r.label || 'reference pool'}.`;
}

/** "Wallet NOCK at that block: 187,264.2333." or null. */
export function exitWalletAtBlockLine(q: Pick<ExitQuotes, 'wallet_nock_at_block'>): string | null {
  return q.wallet_nock_at_block ? `Wallet NOCK at that block: ${nockWords(q.wallet_nock_at_block)}.` : null;
}

/** "For 187,264.2333 NOCK (the wallet's NOCK)" */
export function exitSizeHeading(size: Pick<ExitQuoteSize, 'id' | 'nock_in'>): string {
  return `For ${nockWords(size.nock_in)} NOCK (${exitSizeWords(size.id)})`;
}

/** "Aerodrome v2 volatile · fee 0.3% · 0x85f1aa3a…d626" */
export function exitHopLine(h: ExitRouteHop): string {
  const fee = h.fee_pct ? `fee ${h.fee_pct}%` : 'fee not read';
  return `${h.kind || 'pool'} · ${fee} · ${shortPool(h.pool)}`;
}

/**
 * The swap page of a place: the worker's link, and only when it is exactly one of the
 * two known pages with nothing prefilled. A place the worker sent no link for has none.
 */
const EXIT_SWAP_PAGES = new Set(['https://app.aero.xyz/swap', 'https://app.uniswap.org/swap']);
export function exitSwapUrl(url: string | null | undefined): string | null {
  const allowed = url ? swapPageUrl('', url) : null;
  return allowed && EXIT_SWAP_PAGES.has(allowed) ? allowed : null;
}

/** "Amount to enter: 187264.2332922150918107 NOCK": the exact amount quoted, as sent. */
export function exitAmountToEnter(nockIn: string): string {
  return `Amount to enter: ${nockIn} NOCK`;
}

export interface ExitRouteLine {
  id: string;
  /** "NOCK → WETH → USDC [aero-cl50-weth]: 295.447292 USDC" */
  text: string;
  /** A drained or failed route stays in the list, labelled. */
  state: 'ok' | 'drained' | 'unavailable';
  /** The worker's reason for a drained or failed route; null for a plain answer. */
  note: string | null;
}

/** The worker's reason for a drained route, always starting with the word. */
export function drainedNote(reason: string | null | undefined): string {
  const r = reason && reason.trim() !== '' ? reason.trim() : '';
  if (r === '') return 'drained';
  return /^drained\b/i.test(r) ? r : `drained: ${r}`;
}

/** One route a place was asked along, labelled when drained or failed. */
export function exitRouteLine(r: ExitRouteTried): ExitRouteLine {
  const name = `${r.label || 'route n/a'} [${r.id}]`;
  if (r.status !== 'ok' || !r.usdc_out) {
    return { id: r.id, text: `${name}: unavailable`, state: 'unavailable', note: r.reason && r.reason.trim() !== '' ? r.reason : 'no reason given' };
  }
  const text = `${name}: ${grouped(r.usdc_out)} USDC`;
  return r.drained ? { id: r.id, text, state: 'drained', note: drainedNote(r.reason) } : { id: r.id, text, state: 'ok', note: null };
}

export interface ExitVenueRow {
  venue: string;
  ok: boolean;
  /** True only for the place the worker named as returning more USDC. */
  returnsMore: boolean;
  /** "by $102.19 (6.04%)" beside the marker; empty without the worker's figures. */
  returnsMoreBy: string;
  /** "1,793.870971 USDC", or "UNAVAILABLE". */
  usdcOut: string;
  /** "$0.00957936 per NOCK"; null when unavailable. */
  price: string | null;
  /** "1.36% above the mid"; null when unavailable. */
  vsMid: string | null;
  /** "$1,793.87", rounded to the cent for display; "not quoted" when unavailable. */
  usdcCents: string;
  /** "1.36% above" against the reference price; null when unavailable. */
  vsReference: string | null;
  /** The place's reported route is a drained one. */
  drained: boolean;
  /** Why it is unavailable, or what "drained" means here. */
  reason: string | null;
  /** "NOCK → USDC [aerodrome-v2-direct]" */
  route: string;
  hops: string[];
  /** Every other route the place was asked along, drained and failed ones included. */
  otherRoutes: ExitRouteLine[];
  /** Null for an unavailable place, a place the worker sent no link for, a link outside
   *  the two known pages, or an old read. */
  swapUrl: string | null;
  /** True when a link exists and is held back because the read is old. */
  swapWithheld: boolean;
  swapLabel: string;
  /**
   * What stands where the link would be when there is none: that it is withheld, or
   * that the place has no swap page. Null when the link is drawn, and for an
   * unavailable place.
   */
  noLinkLine: string | null;
  /** The worker's note on the place's link or on its lack of one. Shown whenever the
   *  place has a figure, on a fresh read and on an old one. */
  swapNote: string | null;
  amountToEnter: string;
}

/** Said where a link would be, for a quoted place the worker sent no link for. */
export const EXIT_NO_SWAP_PAGE = 'Swap page: none.';
export const EXIT_NO_SWAP_PAGE_NO_NOTE = 'No swap page is linked for this place.';

/**
 * Everything one place's row shows, for one amount. `withheldLine` is what an old read
 * says where its link would be (see `exitWithheldLine`).
 */
export function exitVenueRow(v: ExitVenueQuote, size: ExitQuoteSize, stale: boolean, withheldLine: string = EXIT_LINK_WITHHELD): ExitVenueRow {
  const ok = v.status === 'ok' && !!v.usdc_out;
  const tried = v.routes_tried ?? [];
  const link = ok ? exitSwapUrl(v.swap_url) : null;
  const returnsMore = ok && !!size.more_usdc_venue && size.more_usdc_venue === v.venue;
  const note = v.swap_url_note && v.swap_url_note.trim() !== '' ? v.swap_url_note : null;
  const by = [size.more_usdc_by_usd ? `$${grouped(size.more_usdc_by_usd)}` : null, size.more_usdc_by_pct ? `${size.more_usdc_by_pct}%` : null];
  return {
    venue: v.venue,
    ok,
    returnsMore,
    returnsMoreBy: !returnsMore ? '' : by[0] && by[1] ? `by ${by[0]} (${by[1]})` : by[0] || by[1] ? `by ${by[0] ?? by[1]}` : '',
    usdcOut: ok ? `${grouped(v.usdc_out!)} USDC` : 'UNAVAILABLE',
    price: ok && v.effective_price_usd ? `$${v.effective_price_usd} per NOCK` : null,
    vsMid: ok ? vsMidWords(v.vs_mid_pct) : null,
    usdcCents: ok ? usdCents(v.usdc_out) : 'not quoted',
    vsReference: ok ? vsReferenceWords(v.vs_mid_pct) : null,
    drained: ok && v.drained === true,
    reason: ok ? (v.drained ? drainedNote(v.reason) : null) : v.reason && v.reason.trim() !== '' ? v.reason : 'no reason given',
    route: ok && v.route ? `${v.route.label || 'route n/a'} [${v.route.id}]` : '',
    hops: ok && v.route ? (v.route.hops ?? []).map(exitHopLine) : [],
    otherRoutes: tried.filter((r) => !(ok && v.route && r.id === v.route.id)).map(exitRouteLine),
    swapUrl: stale ? null : link,
    swapWithheld: stale && link !== null,
    swapLabel: swapLinkLabel(v.venue),
    noLinkLine: !ok ? null : link === null ? (note ? EXIT_NO_SWAP_PAGE : EXIT_NO_SWAP_PAGE_NO_NOTE) : stale ? withheldLine : null,
    swapNote: ok ? note : null,
    amountToEnter: exitAmountToEnter(size.nock_in),
  };
}

/** "Supply: the wallet's NOCK is 0.01172% of 1,597,440,086.0289 NOCK on Base." or null. */
export function exitSupplyLine(q: Pick<ExitQuotes, 'supply'>): string | null {
  const s = q.supply;
  if (!s || !s.total_nock || !s.wallet_share_pct) return null;
  return `Supply: the wallet's NOCK is ${s.wallet_share_pct}% of ${nockWords(s.total_nock)} NOCK on Base.`;
}

/** The pool's reserves and the wallet's NOCK against them, or null. */
export function exitDepthLine(q: Pick<ExitQuotes, 'depth'>): string | null {
  const d = q.depth;
  if (!d) return null;
  return `Depth: the ${d.label || 'pool'} (${d.pool}) holds ${nockWords(d.nock_reserve)} NOCK and ${grouped(cutDecimals(d.usdc_reserve, 2))} USDC; the wallet's NOCK is ${d.sale_share_of_nock_reserve_pct}% of its NOCK reserve.`;
}

/** "Holder rank: not read (…)." */
export function exitHolderRankLine(q: Pick<ExitQuotes, 'holder_rank'>): string {
  const reason = q.holder_rank?.reason;
  return `Holder rank: not read (${reason && reason.trim() !== '' ? reason : 'no reason given'}).`;
}

/** What the read's status says in words; null for a complete read. */
export function exitStatusLine(q: Pick<ExitQuotes, 'status' | 'detail'>): string | null {
  const detail = q.detail && q.detail.trim() !== '' ? q.detail : null;
  if (q.status === 'not_read') return `Quotes: not read. ${detail ?? 'No exit quotes were read since the worker started.'}`;
  if (q.status === 'unavailable') return `Quotes: unavailable. ${detail ?? 'No place could be quoted; no reason was given.'}`;
  if (q.status === 'partial') return `Quotes: partial. ${detail ?? 'Not every place could be quoted.'}`;
  return detail;
}

/** "Amounts taken from the snapshot of 2026-12-06 13:48:27 UTC." or null. */
export function exitSnapshotLine(q: Pick<ExitQuotes, 'snapshot_generated_at'>): string | null {
  if (!q.snapshot_generated_at) return null;
  const d = new Date(q.snapshot_generated_at);
  if (Number.isNaN(d.getTime())) return null;
  return `Amounts taken from the snapshot of ${d.toISOString().replace('T', ' ').slice(0, 19)} UTC.`;
}

// ------------------------------------------------------------------
// The held read, and the tap
// ------------------------------------------------------------------

/**
 * Why the read the worker holds could not be had, in words. A 404 is a worker without
 * the route (it arrived with snapshot 2.16.0); no status at all is a worker that did
 * not answer.
 */
export function exitLatestErrorText(e: unknown): string {
  const status = (e as { status?: unknown })?.status;
  const text = e instanceof Error && e.message ? e.message : String(e);
  if (status === 404) return 'this worker answers 404 for the exit quotes, a route that arrived with snapshot 2.16.0';
  if (typeof status !== 'number') return `the worker did not answer: ${text}`;
  return text.startsWith('HTTP ') ? text : `HTTP ${status}: ${text}`;
}

export interface ExitReadResult {
  /** The worker's answer; null when it refused or did not answer. */
  quotes: ExitQuotes | null;
  /** Something to say under the button, or null. */
  message: string | null;
  /** True when the worker said the sign-in is no longer valid (401). */
  signedOut: boolean;
}

export interface ExitClient {
  refreshExitQuotes: () => Promise<unknown>;
}

/**
 * One tap on READ EXIT QUOTES. Never throws: a refusal comes back in the worker's own
 * words (no snapshot yet, no NOCK in the wallet), a 401 asks for the sign-in, an answer
 * from inside the cooldown that is a read is said to be the held read, and an answer
 * that is not a read (the attempt failed, or a read is still under way) is said in the
 * worker's words and never called "the read the worker already holds".
 */
export async function readExitQuotes(client: ExitClient): Promise<ExitReadResult> {
  try {
    const quotes = exitQuotesOf(await client.refreshExitQuotes());
    if (!quotes) return { quotes: null, message: 'The worker answered with something that is not exit quotes; nothing changed.', signedOut: false };
    if (!exitQuotesRead(quotes)) return { quotes, message: exitStatusLine(quotes), signedOut: false };
    return { quotes, message: quotes.cooldown ? EXIT_COOLDOWN_NOTE : null, signedOut: false };
  } catch (e) {
    const status = (e as { status?: unknown })?.status;
    const text = e instanceof Error && e.message ? e.message : String(e);
    if (status === 401) return { quotes: null, message: `The sign-in ended. ${EXIT_SIGN_IN_LINE}.`, signedOut: true };
    if (typeof status !== 'number') return { quotes: null, message: `The worker did not answer, so nothing was read: ${text}`, signedOut: false };
    return { quotes: null, message: `The worker did not read (HTTP ${status}): ${text}`, signedOut: false };
  }
}

/**
 * What the card shows after a tap. An answer that is a read replaces what was shown. An
 * answer that is not a read (no block: the attempt failed, or a read is under way) never
 * replaces a read already on screen: those figures were read from the chain and are
 * still what the worker holds. With nothing read on screen, the answer is shown so its
 * words are.
 */
export function exitQuotesAfterTap(shown: ExitQuotes | null, answer: ExitQuotes | null): { quotes: ExitQuotes | null; kept: boolean } {
  if (!answer) return { quotes: shown, kept: false };
  if (exitQuotesRead(answer) || !exitQuotesRead(shown)) return { quotes: answer, kept: false };
  return { quotes: shown, kept: true };
}

// ------------------------------------------------------------------
// The card's state: the held read on mount, and the tap
// ------------------------------------------------------------------

/** Everything the card holds between renders. */
export interface ExitViewState {
  /** What is shown: the read the worker holds, or its answer to the tap. */
  quotes: ExitQuotes | null;
  /** When the page received `quotes` (the device's clock), for the read's age. */
  receivedAtMs: number | null;
  /** Why the held read could not be had, in words. */
  latestError: string | null;
  busy: boolean;
  /** Something to say under the button after a tap. */
  message: string | null;
  /** The token the worker answered 401 to: no button for it. A new sign-in is a new token. */
  refusedToken: string | null;
}

export const EXIT_VIEW_START: ExitViewState = { quotes: null, receivedAtMs: null, latestError: null, busy: false, message: null, refusedToken: null };

export interface ExitControllerDeps {
  api: { exitQuotesLatest: () => Promise<unknown>; refreshExitQuotes: () => Promise<unknown> };
  /** The viewer's stored session token, or null. */
  viewerToken: () => string | null;
  now: () => number;
  /** Called with the new state after every change. */
  onChange: (state: ExitViewState) => void;
}

export interface ExitController {
  state: () => ExitViewState;
  /** Once, when the block is first on screen: the read the worker already holds. */
  loadHeld: () => Promise<void>;
  /** One tap on READ EXIT QUOTES. */
  tap: () => Promise<void>;
  /** After this, answers still on their way change nothing. */
  dispose: () => void;
}

/** True when the button is shown: a token is stored and the worker has not refused it. */
export function exitSignedIn(token: string | null, refusedToken: string | null): boolean {
  return token !== null && token !== refusedToken;
}

/**
 * The card's behaviour, apart from React so it can be run in a test: `loadHeld` asks the
 * worker once for the read it holds (a GET of its memory; no chain read), and `tap` asks
 * for one read (the POST). Requests are numbered, so the answer to the mount's question
 * never replaces the answer to a later tap. A tap while one is under way does nothing.
 */
export function createExitController(deps: ExitControllerDeps): ExitController {
  let state: ExitViewState = EXIT_VIEW_START;
  let issued = 0;
  let applied = 0;
  let live = true;
  const set = (change: Partial<ExitViewState>) => {
    if (!live) return;
    state = { ...state, ...change };
    deps.onChange(state);
  };
  return {
    state: () => state,
    dispose: () => {
      live = false;
    },
    loadHeld: async () => {
      const mine = ++issued;
      try {
        const body = await deps.api.exitQuotesLatest();
        if (mine <= applied) return;
        const held = exitQuotesOf(body);
        if (!held) {
          set({ latestError: 'the worker answered with something that is not exit quotes' });
          return;
        }
        applied = mine;
        set({ quotes: held, receivedAtMs: deps.now(), latestError: null });
      } catch (e) {
        if (mine > applied) set({ latestError: exitLatestErrorText(e) });
      }
    },
    tap: async () => {
      if (state.busy) return;
      set({ busy: true, message: null });
      const mine = ++issued;
      const asked = deps.viewerToken();
      const result = await readExitQuotes(deps.api);
      const change: Partial<ExitViewState> = { busy: false, message: result.message };
      if (result.quotes && mine > applied) {
        applied = mine;
        const after = exitQuotesAfterTap(state.quotes, result.quotes);
        if (after.kept) {
          change.message = [result.message, EXIT_EARLIER_READ_SHOWN].filter(Boolean).join(' ');
        } else {
          change.quotes = after.quotes;
          change.receivedAtMs = deps.now();
          change.latestError = null;
        }
      }
      if (result.signedOut) change.refusedToken = asked;
      set(change);
    },
  };
}

// ------------------------------------------------------------------
// The card at a glance: the headline, the places that take the amount, the routes too
// shallow for it, and what the sale would do. Formatting and picking only: every figure
// is the worker's, USDC rounded to cents for display.
// ------------------------------------------------------------------

/** "1935.521052" → "$1,935.52": rounded half up to cents, for display only. */
export function usdCents(decimal: string | null | undefined): string {
  if (!decimal || decimal.trim() === '') return 'n/a';
  const r = roundDecimals(decimal, 2);
  if (!/^-?\d+(\.\d*)?$/.test(r)) return decimal;
  const [whole, frac = ''] = r.split('.');
  return `$${grouped(whole)}.${(frac + '00').slice(0, 2)}`;
}

/** "-4.46" → "4.46% under"; "1.22" → "1.22% above": against the reference price. */
export function vsReferenceWords(pct: string | null | undefined): string {
  if (pct === null || pct === undefined || pct.trim() === '') return 'not read';
  const t = pct.trim();
  if (!/[1-9]/.test(t)) return 'at it';
  if (t.startsWith('-')) return `${t.replace(/^-+/, '')}% under`;
  return `${t.replace(/^\++/, '')}% above`;
}

/**
 * The worker's reason for a route it marked as too shallow, in the card's words: the
 * leading "drained" is dropped and "the mid" is called the reference price. Nothing else
 * of the sentence is changed.
 */
export function shallowReason(reason: string | null | undefined): string {
  const r = (reason ?? '').trim().replace(/^drained\b[:\s-]*/i, '').trim();
  if (r === '') return 'too shallow for this amount (no reason given)';
  return r.replace(/\bthe mid\b/g, 'the reference price');
}

/** "the wallet's 187,264.2333 NOCK" / "the 95,449 NOCK above your floor" */
export function exitSizeWhat(size: Pick<ExitQuoteSize, 'id' | 'nock_in'>): string {
  if (size.id === 'above_floor') return `the ${nockWords(size.nock_in)} NOCK above your floor`;
  if (size.id === 'wallet') return `the wallet's ${nockWords(size.nock_in)} NOCK`;
  return `${nockWords(size.nock_in)} NOCK`;
}

/** The fold that holds the other amount. */
export function exitOtherSizeLabel(size: Pick<ExitQuoteSize, 'id' | 'nock_in'>): string {
  if (size.id === 'above_floor') return `Other amount: only the ${nockWords(size.nock_in)} NOCK above your floor`;
  return `Other amount: ${exitSizeWhat(size)}`;
}

/** Before a read: the question the card answers. */
export function exitQuestion(p: Pick<ExitPreview, 'wallet_nock'>): string {
  return `If the wallet's ${nockWords(p.wallet_nock)} NOCK were sold now, which place would return the most USDC, and how much less would the next place return?`;
}

const quotedPlace = (v: ExitVenueQuote): boolean => v.status === 'ok' && !!v.usdc_out;
/** Ordering only; no figure is made from it. */
const byUsdcDown = (a: ExitVenueQuote, b: ExitVenueQuote): number => Number(b.usdc_out) - Number(a.usdc_out);

/**
 * One sentence that answers the question for one amount: the place the worker named as
 * returning more USDC, its USDC, the worker's difference, and the place that returns the
 * next most (the place the worker measured the difference against).
 */
export function exitHeadline(size: ExitQuoteSize): string {
  const what = `Selling ${exitSizeWhat(size)}`;
  const places = (size.venues ?? []).filter(quotedPlace).sort(byUsdcDown);
  if (places.length === 0) return `${what}: no place could be quoted at this block.`;
  const top = size.more_usdc_venue ? places.find((v) => v.venue === size.more_usdc_venue) : undefined;
  if (!top) {
    if (places.length === 1) return `${what}: ${places[0].venue} returns ${usdCents(places[0].usdc_out)}; no other place was quoted.`;
    return `${what}: ${places.map((v) => `${v.venue} returns ${usdCents(v.usdc_out)}`).join(', ')}; no place returns more than the others.`;
  }
  const next = places.find((v) => v !== top);
  if (!next) return `${what}: ${top.venue} returns ${usdCents(top.usdc_out)}; no other place was quoted.`;
  const by = size.more_usdc_by_usd ? `${usdCents(size.more_usdc_by_usd)} more than` : 'more than';
  return `${what}: ${top.venue} returns ${usdCents(top.usdc_out)}, ${by} the next place (${next.venue}, ${usdCents(next.usdc_out)}).`;
}

/** A route left out of the table: too shallow for the amount, or not quoted. */
export interface ExitSetAsideRoute {
  id: string;
  /** "NOCK → USDC [aero-basic-direct]" */
  route: string;
  /** "$452.04", or null when it was not quoted. */
  usdc: string | null;
  kind: 'shallow' | 'not_quoted';
  /** The worker's reason, in the card's words. */
  reason: string;
}

/** One place's routes left out of the table, and why the place itself is, when it is. */
export interface ExitSetAsidePlace {
  venue: string;
  /** Why the place has no row in the table; null when it has one. */
  placeNote: string | null;
  routes: ExitSetAsideRoute[];
}

export interface ExitSizeView {
  size: ExitQuoteSize;
  /** The places that take this amount, the most USDC first. */
  rows: ExitVenueRow[];
  /** The routes left out, by place. */
  setAside: ExitSetAsidePlace[];
  shallowCount: number;
  notQuotedCount: number;
}

/**
 * What one amount shows: the places that take it (quoted, and not marked too shallow by
 * the worker), the most USDC first, and every route left out with the worker's reason.
 */
export function exitSizeView(size: ExitQuoteSize, stale: boolean, withheldLine: string = EXIT_LINK_WITHHELD): ExitSizeView {
  const venues = size.venues ?? [];
  const rows = venues.filter((v) => quotedPlace(v) && !v.drained).sort(byUsdcDown).map((v) => exitVenueRow(v, size, stale, withheldLine));
  const setAside: ExitSetAsidePlace[] = [];
  let shallowCount = 0;
  let notQuotedCount = 0;
  for (const v of venues) {
    const routes: ExitSetAsideRoute[] = [];
    for (const r of v.routes_tried ?? []) {
      const route = `${r.label || 'route n/a'} [${r.id}]`;
      if (r.status !== 'ok' || !r.usdc_out) {
        notQuotedCount += 1;
        routes.push({ id: r.id, route, usdc: null, kind: 'not_quoted', reason: r.reason && r.reason.trim() !== '' ? r.reason : 'no reason given' });
      } else if (r.drained) {
        shallowCount += 1;
        routes.push({ id: r.id, route, usdc: usdCents(r.usdc_out), kind: 'shallow', reason: shallowReason(r.reason) });
      }
    }
    // A place marked too shallow whose route is not in its list still shows its own reason.
    if (quotedPlace(v) && v.drained && !routes.some((r) => r.kind === 'shallow')) {
      shallowCount += 1;
      const id = v.route?.id ?? v.venue;
      routes.push({ id, route: v.route ? `${v.route.label || 'route n/a'} [${v.route.id}]` : 'its route', usdc: usdCents(v.usdc_out), kind: 'shallow', reason: shallowReason(v.reason) });
    }
    const placeNote = !quotedPlace(v)
      ? `not quoted: ${v.reason && v.reason.trim() !== '' ? v.reason : 'no reason given'}`
      : v.drained
        ? 'too shallow for this amount; it has no row above'
        : null;
    if (placeNote || routes.length > 0) setAside.push({ venue: v.venue, placeNote, routes });
  }
  return { size, rows, setAside, shallowCount, notQuotedCount };
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** "5 routes too shallow for this amount · 1 route not quoted"; null when nothing is left out. */
export function exitSetAsideSummary(v: Pick<ExitSizeView, 'shallowCount' | 'notQuotedCount' | 'setAside'>): string | null {
  const parts: string[] = [];
  const unquoted = v.setAside.filter((p) => p.placeNote?.startsWith('not quoted')).map((p) => p.venue);
  if (unquoted.length > 0) parts.push(`${unquoted.join(', ')}: not quoted`);
  if (v.shallowCount > 0) {
    const reasons = new Set(v.setAside.flatMap((p) => p.routes.filter((r) => r.kind === 'shallow').map((r) => r.reason)));
    const each = reasons.size === 1 && v.shallowCount > 1 ? ` (each: ${[...reasons][0]})` : '';
    parts.push(`${plural(v.shallowCount, 'route', 'routes')} too shallow for this amount${each}`);
  }
  if (v.notQuotedCount > 0) parts.push(`${plural(v.notQuotedCount, 'route', 'routes')} not quoted`);
  return parts.length > 0 ? parts.join(' · ') : null;
}

/**
 * What selling the wallet's NOCK would leave, from the snapshot's own figures: the NOCK
 * in positions stays, and where that stands against the floor. Null without the figure.
 */
export function exitRemainLine(p: ExitPreview): string | null {
  const after = p.floor?.nock_after_wallet_sale;
  if (!after) return null;
  const n = (p.locked ?? []).length;
  const where = n > 0 ? ` (in ${plural(n, 'position', 'positions')}, not in this sale)` : '';
  const target = p.floor?.configured ? p.floor.target_nock : null;
  if (!target) return `${nockWords(after)} NOCK would remain${where}; no floor is set.`;
  // A comparison of the worker's two figures, for the word only.
  const a = Number(after);
  const t = Number(target);
  const against = a < t ? 'below' : a > t ? 'above' : 'at';
  return `${nockWords(after)} NOCK would remain${where}, ${against} your ${nockWords(target)} NOCK floor.`;
}

/** The amount above the floor: the worker sizes it so the total stays at or above the floor. */
export function exitAboveFloorLine(p: ExitPreview): string | null {
  const target = p.floor?.configured ? p.floor.target_nock : null;
  return target ? `This amount leaves the total at or above your ${nockWords(target)} NOCK floor.` : null;
}
