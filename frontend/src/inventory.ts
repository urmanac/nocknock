/**
 * The wallet's transaction inventory (#232): what GET /v1/history/status says, in short
 * plain sentences, and the behaviour behind the card's one button.
 *
 * A tax audit relies on this, so the one rule of the wording is: only what the worker
 * states as proved reads as fine. A null, a field that is not there, a value of the wrong
 * type, a check that ended before the year's last block and a year that is not in the
 * answer all read as not checked. Nothing here says that the whole is complete: its
 * parts are proved by different means, and what others sent is not proved at all.
 *
 * Nothing is computed about the wallet: every figure is the worker's. ETH is written
 * from its wei by digits.
 */

export const INVENTORY_TITLE = 'WALLET TRANSACTIONS';
export const INVENTORY_BUTTON = 'READ TRANSACTIONS';
export const INVENTORY_NEVER_READ = "The wallet's transactions have never been read from the chain.";
export const INVENTORY_SIGN_IN_LINE = 'Sign in with wallet to read more';
export const INVENTORY_READ_NOTE = 'Read-only. One read can take four minutes, and a first full read takes several.';
export const INVENTORY_RUNNING = 'A read is running. The figures here can change until it ends.';
export const INVENTORY_NOT_CHECKED = 'Not checked yet';
/** Said when the worker's last words are null, which is not a proof (specs/core/api.yaml). */
export const INVENTORY_NOTHING_LEFT =
  'The last read named nothing more to ask for. That is not a proof: each year below says what was checked.';
/** The same, with something still open: the worker's words do not mention unexplained ETH. */
export const INVENTORY_NOTHING_LEFT_BUT_OPEN =
  'The last read named nothing more to ask for, but not everything below is accounted for.';
export const INVENTORY_TOKENS_LINE = 'Tokens and NFTs that others sent: the chain has no way to prove that list complete.';
export const INVENTORY_TOO_OLD = 'This worker is too old for the transaction inventory, which arrived with v0.13.0. Nothing is known here about what is stored.';

/** The worker starts reads at least this far apart (history_read.rs). Its own answer wins. */
export const INVENTORY_COOLDOWN_MS = 60_000;
/** How often the status is asked for while a read runs. */
export const INVENTORY_POLL_MS = 10_000;
/** How long after a status that could not be had it is asked for again. */
export const INVENTORY_RETRY_MS = 30_000;
/** How often it is asked for while nothing runs: another tab or phone can start a read. */
export const INVENTORY_IDLE_MS = 300_000;

// ------------------------------------------------------------------
// The status body, as far as the card reads it. Every field may be missing.
// ------------------------------------------------------------------

type Maybe<T> = T | null | undefined;

export interface InventoryHash {
  tx_hash?: Maybe<string>;
  block?: Maybe<number>;
  reason?: Maybe<string>;
}

export interface InventoryYear {
  year: number;
  first_block?: Maybe<number>;
  last_block?: Maybe<number>;
  open?: Maybe<boolean>;
  transactions?: Maybe<number>;
  sent_by_the_wallet?: Maybe<number>;
  failed?: Maybe<number>;
  not_sent_by_the_wallet?: Maybe<number>;
  covered?: Maybe<{ from_block?: Maybe<number>; to_block?: Maybe<number> }>;
  swept?: Maybe<boolean>;
  listed_again?: Maybe<{ done?: Maybe<boolean>; text?: Maybe<string> }>;
  cursors?: Maybe<{ direction?: Maybe<string>; category?: Maybe<string>; last_error?: Maybe<string> }[]>;
  checked_to_block?: Maybe<number>;
  nonces?: Maybe<{
    missing_count?: Maybe<number>;
    none_missing?: Maybe<boolean>;
    expected?: Maybe<number>;
    used_by_no_transaction?: Maybe<unknown[]>;
    text?: Maybe<string>;
  }>;
  eth?: Maybe<{ checked_to_block?: Maybe<number>; unexplained_wei?: Maybe<string>; text?: Maybe<string> }>;
  backlog?: Maybe<number>;
  not_stored?: Maybe<InventoryHash[]>;
  not_on_chain?: Maybe<InventoryHash[]>;
  last_error?: Maybe<string>;
}

export interface InventoryRead {
  state?: Maybe<string>;
  stored?: Maybe<number>;
  stopped?: Maybe<string>;
  retry_after_seconds?: Maybe<number>;
}

export interface InventoryStatus {
  status: 'not_read' | 'read';
  reading?: Maybe<boolean>;
  read?: Maybe<InventoryRead>;
  transactions?: Maybe<number>;
  /** The block of the last read that reached the chain, and when that read ended. */
  pinned_block?: Maybe<number>;
  last_read_at?: Maybe<string>;
  /** False: a try after that read (or the first ever) failed on its first request. */
  last_try_reached_the_chain?: Maybe<boolean>;
  last_stored?: Maybe<number>;
  last_error?: Maybe<string>;
  known_hashes_the_index_missed?: Maybe<string[]>;
  known_hashes?: Maybe<{ checked_to_block?: Maybe<number>; not_stored?: Maybe<InventoryHash[]> }>;
  years: InventoryYear[];
  not_proved?: Maybe<string[]>;
}

/** The worker's status body, or null when the answer is something else. */
export function inventoryOf(body: unknown): InventoryStatus | null {
  const b = body as Partial<InventoryStatus> | null | undefined;
  if (!b || typeof b !== 'object') return null;
  if (b.status !== 'not_read' && b.status !== 'read') return null;
  if (!Array.isArray(b.years) || !b.years.every((y) => y && typeof y === 'object' && isNumber(y.year))) return null;
  return b as InventoryStatus;
}

// ------------------------------------------------------------------
// Words
// ------------------------------------------------------------------

const isNumber = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
const count = (n: number): string => n.toLocaleString('en-US');
const words = (s: unknown): string | null => (typeof s === 'string' && s.trim() !== '' ? s.trim() : null);
const list = <T,>(v: Maybe<T[]>): T[] => (Array.isArray(v) ? v : []);
const howMany = (n: number, one: string, many = `${one}s`): string => `${count(n)} ${n === 1 ? one : many}`;

/** "2026-12-23T14:05:09+00:00" → "2026-12-23 14:05 UTC" */
export function inventoryTime(iso: Maybe<string>): string | null {
  const t = typeof iso === 'string' ? Date.parse(iso) : NaN;
  return Number.isFinite(t) ? `${new Date(t).toISOString().slice(0, 16).replace('T', ' ')} UTC` : null;
}

/** "-7687100011675" → "0.000007687100011675": the size only, exact. Null when it is not wei. */
export function ethOfWei(wei: string): string | null {
  if (!/^-?\d+$/.test(wei)) return null;
  const digits = wei.replace('-', '').padStart(19, '0');
  const whole = digits.slice(0, -18).replace(/^0+(?=\d)/, '');
  const fraction = digits.slice(-18).replace(/0+$/, '');
  return fraction === '' ? whole : `${whole}.${fraction}`;
}

/** How far the last read went, of a status. */
type InventoryRange = Pick<InventoryStatus, 'pinned_block' | 'last_read_at' | 'last_try_reached_the_chain'>;

/** One line of a year. `open` is true for everything that is not proved. */
export interface InventoryFact {
  id: 'stored' | 'sent' | 'eth' | 'not_stored' | 'checked';
  label: string;
  text: string;
  detail: string | null;
  open: boolean;
}

export interface InventoryHashList {
  label: string;
  hashes: InventoryHash[];
  /** Said when the worker counts more than it lists. */
  note: string | null;
}

export interface InventoryYearView {
  year: number;
  title: string;
  /** Null for a year the answer does not contain: nothing in it was read. */
  facts: InventoryFact[] | null;
  notStored: InventoryHashList | null;
  notOnChain: InventoryHashList | null;
  /** What else is open in the year, in the worker's words. */
  notes: string[];
}

/**
 * The block a year has to be checked to: its last one, or the last read's block for the
 * year that is still open. Null while no read has ended: nobody knows how far the chain
 * had come, so nothing in an open year can be proved to its end.
 */
function endOf(y: InventoryYear, pinned: Maybe<number>): number | null {
  if (isNumber(y.last_block)) return y.last_block;
  return isNumber(pinned) ? pinned : null;
}

const reaches = (block: Maybe<number>, end: number | null): boolean => isNumber(block) && end !== null && block >= end;

const NO_END = 'How far the chain had come is known only once a read has ended.';

/** What makes the open year's end older than the last try. Null: nothing does. */
function laterTry(s: InventoryRange): string | null {
  if (s.last_try_reached_the_chain === true) return null;
  return s.last_try_reached_the_chain === false ? 'A later try did not reach the chain' : 'Whether a later try failed is not known';
}

function storedFact(y: InventoryYear): InventoryFact {
  const parts = [
    isNumber(y.sent_by_the_wallet)
      ? `${count(y.sent_by_the_wallet)} sent by the wallet${isNumber(y.failed) && y.failed > 0 ? `, of which ${count(y.failed)} failed` : ''}`
      : null,
    isNumber(y.not_sent_by_the_wallet) ? `${count(y.not_sent_by_the_wallet)} sent by others` : null,
  ].filter((p): p is string => p !== null);
  const known = isNumber(y.transactions);
  return {
    id: 'stored',
    label: 'Stored',
    text: known ? howMany(y.transactions as number, 'transaction') : 'The number is not known',
    detail: known && (y.transactions as number) > 0 && parts.length > 0 ? `${parts.join('; ')}.` : null,
    open: !known,
  };
}

function sentFact(y: InventoryYear, end: number | null): InventoryFact {
  const n = y.nonces;
  const said = words(n?.text);
  const fact = (text: string, detail: string | null, open: boolean): InventoryFact => ({ id: 'sent', label: 'Sent by the wallet', text, detail, open });
  if (isNumber(n?.missing_count) && n.missing_count > 0) return fact(`${count(n.missing_count)} missing`, said, true);
  if (n?.none_missing === false) return fact('Does not add up', said, true);
  if (n?.none_missing !== true) return fact(INVENTORY_NOT_CHECKED, said, true);
  if (!reaches(y.checked_to_block, end)) return fact(INVENTORY_NOT_CHECKED, end === null ? null : 'The count was not read to the end.', true);
  const unused = list(n.used_by_no_transaction).length;
  return fact(n.expected === 0 ? 'Nothing was sent' : 'All accounted for', unused > 0 ? `${howMany(unused, 'number')} in the count belonged to no transaction.` : null, false);
}

function ethFact(y: InventoryYear, end: number | null): InventoryFact {
  const e = y.eth;
  const said = words(e?.text);
  const fact = (text: string, detail: string | null, open: boolean): InventoryFact => ({ id: 'eth', label: 'ETH', text, detail, open });
  const wei = e?.unexplained_wei;
  const eth = typeof wei === 'string' ? ethOfWei(wei) : null;
  if (typeof wei !== 'string' || eth === null) return fact(INVENTORY_NOT_CHECKED, said, true);
  if (eth !== '0') return fact(`${eth} ETH not explained`, `The balance is ${wei.startsWith('-') ? 'lower' : 'higher'} than the stored transactions say.`, true);
  if (!reaches(e?.checked_to_block, end)) return fact(INVENTORY_NOT_CHECKED, end === null ? null : 'The balance was not read to the end.', true);
  return fact('Explained, to the wei', null, false);
}

function notStoredFact(y: InventoryYear, end: number | null): InventoryFact {
  const to = y.covered?.to_block;
  const fact = (text: string, detail: string | null, open: boolean): InventoryFact => ({ id: 'not_stored', label: 'Listed but not stored', text, detail, open });
  if (isNumber(y.backlog) && y.backlog > 0) return fact(count(y.backlog), null, true);
  if (list(y.not_stored).length > 0) return fact(count(list(y.not_stored).length), null, true);
  if (y.backlog !== 0 || !isNumber(to)) return fact(INVENTORY_NOT_CHECKED, null, true);
  if (y.swept === true && reaches(to, end)) return fact('None', null, false);
  return fact('None so far', end === null ? null : `The node's list is read only to block ${count(to)}.`, true);
}

function checkedFact(y: InventoryYear, end: number | null, later: string | null): InventoryFact {
  const parts: [string, Maybe<number>][] = [
    ["the node's list", y.covered?.to_block],
    ['the sent count', y.checked_to_block],
    ['the ETH balance', y.eth?.checked_to_block],
  ];
  const blocks = parts.map(([, b]) => b);
  const behind = !blocks.every((b) => reaches(b, end));
  // Of the open year only: a closed one ends where it ends.
  const stale = isNumber(y.last_block) ? null : later;
  const open = behind || stale !== null;
  const fact = (text: string, detail: string | null): InventoryFact => ({ id: 'checked', label: 'Checked to', text, detail, open });
  if (blocks.every((b) => !isNumber(b))) return fact(INVENTORY_NOT_CHECKED, null);
  const same = isNumber(blocks[0]) && blocks.every((b) => b === blocks[0]);
  const text = same
    ? `Block ${count(blocks[0] as number)}`
    : parts.map(([what, b]) => `${what}: ${isNumber(b) ? `block ${count(b)}` : 'not checked yet'}`).join('; ').replace(/^t/, 'T');
  if (end === null) return fact(text, NO_END);
  if (!behind) return fact(text, stale === null ? null : `${stale}. Nothing after this block is checked.`);
  return fact(text, isNumber(y.last_block) ? `The year ends at block ${count(end)}.` : `The last read was at block ${count(end)}.`);
}

/** The queries of the index that were refused, one line per reason. */
function refusedQueries(y: InventoryYear): string[] {
  const by = new Map<string, string[]>();
  for (const c of list(y.cursors)) {
    const why = words(c?.last_error);
    if (why) by.set(why, [...(by.get(why) ?? []), `${c.category ?? 'a category'} ${c.direction ?? 'to or from'} the wallet`]);
  }
  return [...by].map(([why, which]) => `Not listed: ${which.join(', ')} (${why}).`);
}

/**
 * "2026", or how far the open year was read: "2026, as read on 2026-12-23". Its lines are
 * proved up to that read and not up to today.
 */
function titleOf(y: InventoryYear, s: InventoryRange): string {
  if (isNumber(y.last_block)) return String(y.year);
  if (!isNumber(s.pinned_block)) return `${y.year}, so far`;
  const at = inventoryTime(s.last_read_at);
  return at ? `${y.year}, as read on ${at.slice(0, 10)}` : `${y.year}, up to block ${count(s.pinned_block)}`;
}

export function inventoryYear(y: InventoryYear, s: InventoryRange): InventoryYearView {
  const end = endOf(y, s.pinned_block);
  const listed = list(y.not_stored);
  const total = isNumber(y.backlog) ? Math.max(y.backlog, listed.length) : listed.length;
  const gone = list(y.not_on_chain);
  const notes = refusedQueries(y);
  const failed = words(y.last_error);
  if (failed) notes.push(`${failed[0].toUpperCase()}${failed.slice(1)}${/[.!?]$/.test(failed) ? '' : '.'}`.replace(/^0X/, '0x'));
  // Of a closed year only: the index can be behind the chain.
  if (isNumber(y.last_block) && y.listed_again?.done !== true) notes.push(words(y.listed_again?.text) ?? "The node's list was not read a second time yet.");
  return {
    year: y.year,
    title: titleOf(y, s),
    facts: [storedFact(y), sentFact(y, end), ethFact(y, end), notStoredFact(y, end), checkedFact(y, end, laterTry(s))],
    notStored:
      total > 0
        ? {
            label: `Show the ${howMany(listed.length, 'hash', 'hashes')} not stored`,
            hashes: listed,
            note: total > listed.length ? `The worker lists ${count(listed.length)} of ${count(total)}.` : null,
          }
        : null,
    notOnChain:
      gone.length > 0
        ? { label: `${count(gone.length)} listed once, then not found on the chain`, hashes: gone, note: null }
        : null,
    notes,
  };
}

/**
 * Every year from the current one back to the earliest in the answer, newest first. A
 * year between them that the answer does not contain is shown as not read, never left out.
 */
export function inventoryYears(s: InventoryStatus, nowMs: number): InventoryYearView[] {
  if (s.years.length === 0) return [];
  const have = new Map(s.years.map((y) => [y.year, y]));
  const oldest = Math.min(...have.keys());
  const latest = Math.max(...have.keys());
  // A device clock that is far off must not invent years.
  const now = new Date(nowMs).getUTCFullYear();
  const newest = now > latest && now - latest <= 20 ? now : latest;
  const out: InventoryYearView[] = [];
  for (let year = newest; year >= oldest; year--) {
    const y = have.get(year);
    out.push(y ? inventoryYear(y, s) : { year, title: String(year), facts: null, notStored: null, notOnChain: null, notes: [] });
  }
  return out;
}

/** Said until the year the chain began in is in the answer. */
export function inventoryEarlierLine(s: InventoryStatus): string | null {
  if (s.years.length === 0) return 'No year has been read yet.';
  const oldest = s.years.reduce((a, b) => (b.year < a.year ? b : a));
  return oldest.first_block === 0 ? null : `Years before ${oldest.year} have not been read yet.`;
}

/** True when nothing was ever stored and no read has ended: one sentence and the button. */
export function inventoryNeverRead(s: InventoryStatus): boolean {
  return s.status === 'not_read' && s.years.length === 0 && (s.transactions ?? 0) === 0;
}

/**
 * "16 transactions stored. The last read was on 2026-12-23 14:05 UTC, at block 63,700,000."
 * The date and the block are one read's: a try that did not reach the chain changes neither
 * (history_store.rs, `save_scan`) and is said after them.
 */
export function inventoryHeadline(s: InventoryStatus): string {
  const stored = isNumber(s.transactions) ? `${howMany(s.transactions, 'transaction')} stored.` : 'How many transactions are stored is not known.';
  if (s.status === 'not_read') return `${stored} No read has ended yet.`;
  const at = inventoryTime(s.last_read_at);
  if (!at && !isNumber(s.pinned_block)) return `${stored} No read has reached the chain yet.`;
  const block = isNumber(s.pinned_block) ? `at block ${count(s.pinned_block)}` : 'at a block that is not known';
  const later = laterTry(s);
  return `${stored} The last read was ${at ? `on ${at}` : 'at a time that is not known'}, ${block}.${later ? ` ${later}.` : ''}`;
}

/** What the last read left open, in the worker's words. */
export function inventoryLeft(s: InventoryStatus, nowMs: number): { label: string; text: string; open: boolean } | null {
  if (s.status === 'not_read') return null;
  const label = s.reading ? 'Left by the read before this one' : 'What is left';
  const said = words(s.last_error);
  if (said) return { label, text: said, open: true };
  if (s.last_error !== null) return { label, text: 'The worker did not say what is left.', open: true };
  const open = inventoryKnown(s).open || inventoryEarlierLine(s) !== null || inventoryYears(s, nowMs).some((y) => y.facts === null || y.notes.length > 0 || y.facts.some((f) => f.open));
  return { label, text: open ? INVENTORY_NOTHING_LEFT_BUT_OPEN : INVENTORY_NOTHING_LEFT, open };
}

/** The worker's words with one line per year they speak of. No word is changed. */
export const inventoryLines = (said: string): string[] => said.split(/(?<=\.) (?=\d{4}: |The transfers of |\d+ transactions? that other tables )/);

/** The hashes other tables of the worker's database name. */
export function inventoryKnown(s: InventoryStatus): { text: string; open: boolean; hashes: InventoryHash[] } {
  const k = s.known_hashes;
  const hashes = list(k?.not_stored);
  if (hashes.length > 0) return { text: `${howMany(hashes.length, 'transaction')} named elsewhere in this database ${hashes.length === 1 ? 'is' : 'are'} not stored.`, open: true, hashes };
  if (!isNumber(k?.checked_to_block) || !Array.isArray(k.not_stored)) return { text: 'Not compared yet with the transactions named elsewhere in this database.', open: true, hashes };
  if (!isNumber(s.pinned_block) || k.checked_to_block < s.pinned_block || laterTry(s) !== null) {
    return { text: `Last compared with the transactions named elsewhere in this database at block ${count(k.checked_to_block)}. Not compared since.`, open: true, hashes };
  }
  return { text: `Compared at block ${count(k.checked_to_block)} with the transactions named elsewhere in this database: none is left out.`, open: false, hashes };
}

/** Stored, but only because another table named them: the index has gaps. */
export function inventoryIndexMissed(s: InventoryStatus): string | null {
  const n = list(s.known_hashes_the_index_missed).length;
  return n > 0 ? `The node's list left out ${howMany(n, 'transaction')} that this database already knew. ${n === 1 ? 'It is' : 'They are'} stored.` : null;
}

export const inventoryTxUrl = (hash: Maybe<string>): string | null =>
  typeof hash === 'string' && /^0x[0-9a-fA-F]{64}$/.test(hash) ? `https://basescan.org/tx/${hash}` : null;

/** The seconds until the button can be pressed again; 0 when it can. */
export function inventoryWait(notBeforeMs: number | null, nowMs: number): number {
  return notBeforeMs === null ? 0 : Math.max(0, Math.ceil((notBeforeMs - nowMs) / 1000));
}

// ------------------------------------------------------------------
// The card's state: the status on mount, the tap, and the wait for a read to end
// ------------------------------------------------------------------

export interface InventoryViewState {
  /** The last status the worker gave; kept when a later one could not be had. */
  status: InventoryStatus | null;
  /** Why the status could not be had the last time it was asked for. */
  error: string | null;
  /** The worker answers 404: no status and no button. */
  tooOld: boolean;
  /** A tap is waiting for its answer. */
  busy: boolean;
  message: string | null;
  /** The token the worker answered 401 to. A new sign-in is a new token. */
  refusedToken: string | null;
  /** No tap before this, on the device's clock. */
  notBeforeMs: number | null;
}

export const INVENTORY_VIEW_START: InventoryViewState = { status: null, error: null, tooOld: false, busy: false, message: null, refusedToken: null, notBeforeMs: null };

export interface InventoryControllerDeps {
  api: { historyStatus: () => Promise<unknown>; historyBackfill: () => Promise<unknown> };
  viewerToken: () => string | null;
  now: () => number;
  /** Run `fn` after `ms`; the returned function cancels it. */
  later: (fn: () => void, ms: number) => () => void;
  onChange: (state: InventoryViewState) => void;
}

export interface InventoryController {
  state: () => InventoryViewState;
  load: () => Promise<void>;
  tap: () => Promise<void>;
  dispose: () => void;
}

const httpStatus = (e: unknown): number | null => {
  const s = (e as { status?: unknown } | null)?.status;
  return typeof s === 'number' ? s : null;
};
const errorText = (e: unknown): string => (e instanceof Error && e.message ? e.message : String(e)).replace(/[.\s]+$/, '');

const NOT_REACHED = 'The read did not reach the chain, so nothing was checked.';

/** What a tap's answer says about the read it asked for. `before`: the status until then. */
export function inventoryTapMessage(s: InventoryStatus, before: InventoryStatus | null): string | null {
  const r = s.read;
  // The card says that a read is running, unless it ended while the answer was written.
  if (r?.state === 'running') return s.reading === true ? null : inventoryEndedMessage(before, s);
  if (r?.state === 'cooldown') return 'No new read: reads start at least a minute apart.';
  if (r?.state !== 'finished') return 'The worker did not say whether a read was made.';
  if (s.last_try_reached_the_chain === false && words(r.stopped) === words(s.last_error)) return NOT_REACHED;
  const ended = isNumber(r.stored) ? `The read ended: ${howMany(r.stored, 'new transaction')} stored.` : 'The read broke off.';
  // Normally the status's own last words; they differ when the end could not be stored.
  const stopped = words(r.stopped);
  return stopped && stopped !== words(s.last_error) ? `${ended} It said: ${stopped}` : ended;
}

/** A read ended between the two. One that did not reach the chain has its time in the words only. */
const endedBetween = (before: InventoryStatus | null, after: InventoryStatus): boolean =>
  before ? after.last_read_at !== before.last_read_at || after.last_error !== before.last_error : after.status === 'read';

/**
 * The status changed from "a read is running" to "none is". The worker says "none is" only
 * with the figures of that end (history_read.rs, `status_body`).
 */
export function inventoryEndedMessage(before: InventoryStatus | null, after: InventoryStatus): string {
  if (!endedBetween(before, after)) return 'The read is over, and how it ended was not stored. Read again.';
  if (after.last_try_reached_the_chain === false) return NOT_REACHED;
  return isNumber(after.last_stored) ? `The read ended: ${howMany(after.last_stored, 'new transaction')} stored.` : 'The read ended.';
}

/**
 * The card's behaviour, apart from React so it can be run in a test. `load` asks for the
 * status, which costs no chain read; `tap` asks for one read. Requests are numbered: an
 * older answer never replaces a newer one. While a read runs, the status is asked for
 * again until it has ended, and now and then after that: a read can be made elsewhere, and
 * what this page says would stay as it was before it.
 */
export function createInventoryController(deps: InventoryControllerDeps): InventoryController {
  let state = INVENTORY_VIEW_START;
  let issued = 0;
  let applied = 0;
  let live = true;
  let cancel: (() => void) | null = null;

  const set = (change: Partial<InventoryViewState>) => {
    if (!live) return;
    state = { ...state, ...change };
    cancel?.();
    const wait = state.tooOld || state.busy ? null : state.error !== null ? INVENTORY_RETRY_MS : state.status?.reading ? INVENTORY_POLL_MS : INVENTORY_IDLE_MS;
    cancel = wait === null ? null : deps.later(() => void load(), wait);
    deps.onChange(state);
  };

  /** `afterTap`: the message says why a tap failed, and stays. */
  const ask = async (afterTap: boolean) => {
    // The answer to a tap is a status too, and a newer one.
    if (!live || state.busy) return;
    const mine = ++issued;
    try {
      const status = inventoryOf(await deps.api.historyStatus());
      if (mine <= applied) return;
      applied = mine;
      if (!status) {
        set({ error: 'the worker answered with something that is not a status' });
        return;
      }
      const before = state.status;
      const change: Partial<InventoryViewState> = { status, error: null, tooOld: false };
      if (before?.reading === true && status.reading !== true) change.message = inventoryEndedMessage(before, status);
      // A read this page did not see: what was said of an older one is over.
      else if (!afterTap && before && endedBetween(before, status)) change.message = null;
      set(change);
    } catch (e) {
      if (mine <= applied) return;
      applied = mine;
      const code = httpStatus(e);
      if (code === 404) set({ tooOld: true, status: null, error: null, message: null });
      else set({ error: code === null ? `the worker did not answer (${errorText(e)})` : `HTTP ${code}: ${errorText(e)}` });
    }
  };

  const load = () => ask(false);

  const tap = async () => {
    const started = deps.now();
    if (state.busy || state.tooOld || inventoryWait(state.notBeforeMs, started) > 0) return;
    set({ busy: true, message: null });
    const mine = ++issued;
    const asked = deps.viewerToken();
    try {
      const status = inventoryOf(await deps.api.historyBackfill());
      if (!status) {
        set({ busy: false, message: 'The worker answered with something that is not a status, so it is not known whether a read started.' });
        await ask(true);
        return;
      }
      const retry = status.read?.state === 'cooldown' && isNumber(status.read.retry_after_seconds) ? deps.now() + status.read.retry_after_seconds * 1000 : null;
      const change: Partial<InventoryViewState> = { busy: false, message: inventoryTapMessage(status, state.status), notBeforeMs: retry ?? started + INVENTORY_COOLDOWN_MS };
      if (mine > applied) {
        applied = mine;
        Object.assign(change, { status, error: null });
      }
      set(change);
    } catch (e) {
      const code = httpStatus(e);
      if (code === 401) {
        set({ busy: false, refusedToken: asked, message: 'The sign-in ended, so nothing was read.' });
        return;
      }
      if (code === 404) {
        applied = mine;
        set({ busy: false, tooOld: true, status: null, error: null, message: null });
        return;
      }
      if (code === 429) {
        set({ busy: false, message: 'Too many requests (HTTP 429), so nothing was read. Wait a minute.', notBeforeMs: deps.now() + INVENTORY_COOLDOWN_MS });
      } else if (code === null) {
        // The read runs in the worker's own task: a lost answer does not stop it.
        set({ busy: false, message: `The worker did not answer (${errorText(e)}), so it is not known whether a read started.` });
      } else {
        set({ busy: false, message: `The worker refused or failed (HTTP ${code}): ${errorText(e)}.` });
      }
      await ask(true);
    }
  };

  return {
    state: () => state,
    load,
    tap,
    dispose: () => {
      live = false;
      cancel?.();
      cancel = null;
    },
  };
}

/** Run `fn` when the page is looked at again: a phone stops the timers of a page in the background. */
export function onPageVisible(page: Pick<Document, 'visibilityState' | 'addEventListener' | 'removeEventListener'>, fn: () => void): () => void {
  const changed = () => {
    if (page.visibilityState === 'visible') fn();
  };
  page.addEventListener('visibilitychange', changed);
  return () => page.removeEventListener('visibilitychange', changed);
}
