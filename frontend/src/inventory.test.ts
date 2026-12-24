/**
 * The transaction inventory's wording and behaviour (#232), on the worker's own bodies
 * (inventory.fixture.ts). A tax audit relies on the card, so most of this is about what
 * must not read as fine.
 */
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  INVENTORY_COOLDOWN_MS,
  INVENTORY_IDLE_MS,
  INVENTORY_NOTHING_LEFT,
  INVENTORY_NOTHING_LEFT_BUT_OPEN,
  INVENTORY_NOT_CHECKED,
  INVENTORY_POLL_MS,
  INVENTORY_RETRY_MS,
  createInventoryController,
  onPageVisible,
  ethOfWei,
  inventoryEarlierLine,
  inventoryHeadline,
  inventoryIndexMissed,
  inventoryKnown,
  inventoryLeft,
  inventoryLines,
  inventoryNeverRead,
  inventoryOf,
  inventoryTxUrl,
  inventoryWait,
  inventoryYear,
  inventoryYears,
  type InventoryFact,
  type InventoryStatus,
} from './inventory';
import { INVENTORY_BODIES, INVENTORY_READ_AT, INVENTORY_REFUSALS, inventoryBody } from './inventory.fixture';

const NOW = INVENTORY_READ_AT + 60_000;
const yearOf = (s: InventoryStatus, year: number) => {
  const y = inventoryYears(s, NOW).find((v) => v.year === year);
  if (!y) throw new Error(`${year} is not shown`);
  return y;
};
const factOf = (s: InventoryStatus, year: number, id: InventoryFact['id']) => yearOf(s, year).facts!.find((f) => f.id === id)!;
/** Every statement of the card that is not marked as open. */
const fine = (s: InventoryStatus): string[] => [
  ...inventoryYears(s, NOW).flatMap((y) => (y.facts ?? []).filter((f) => !f.open).map((f) => `${y.year} ${f.id}`)),
  ...(inventoryKnown(s).open ? [] : ['known']),
  ...(inventoryEarlierLine(s) === null ? ['earlier'] : []),
  ...(inventoryLeft(s, NOW)?.open === false ? ['left'] : []),
];

describe('what each year says', () => {
  it('a year whose three checks reach its last block is said so, with the block', () => {
    const s = inventoryBody('nothing_left');
    const y = yearOf(s, 2026);
    expect(y.title).toBe('2026, as read on 2026-12-23');
    expect(y.facts).toEqual([
      { id: 'stored', label: 'Stored', text: '16 transactions', detail: '16 sent by the wallet, of which 1 failed; 0 sent by others.', open: false },
      { id: 'sent', label: 'Sent by the wallet', text: 'All accounted for', detail: null, open: false },
      { id: 'eth', label: 'ETH', text: 'Explained, to the wei', detail: null, open: false },
      { id: 'not_stored', label: 'Listed but not stored', text: 'None', detail: null, open: false },
      { id: 'checked', label: 'Checked to', text: 'Block 63,700,000', detail: null, open: false },
    ]);
    expect(factOf(s, 2025, 'sent').text).toBe('Nothing was sent');
    expect(y.notes).toEqual([]);
  });

  it('what is missing is counted, in the worker\'s words, and listed', () => {
    const s = inventoryBody('missing');
    expect(factOf(s, 2026, 'sent')).toMatchObject({ text: '1 missing', detail: '1 transactions the wallet sent are missing: nonces 11.', open: true });
    expect(factOf(s, 2026, 'eth')).toMatchObject({ text: '0.000000490073708229 ETH not explained', detail: 'The balance is lower than the stored transactions say.', open: true });
    expect(factOf(s, 2023, 'eth')).toMatchObject({ text: '0.006545760624164877 ETH not explained', detail: 'The balance is higher than the stored transactions say.', open: true });
    expect(factOf(s, 2026, 'not_stored')).toMatchObject({ text: '1', open: true });
    const y = yearOf(s, 2026);
    expect(y.notStored).toEqual({ label: 'Show the 1 hash not stored', hashes: s.years[0].not_stored, note: null });
    expect(y.notes[0]).toBe('Not listed: erc721 to the wallet, erc721 from the wallet (the RPC answered with error -32602: category erc721 is not supported on this network).');
    expect(y.notes[1]).toContain('the node has no receipt for it.');
    // A refused query: the list of a year with no hash waiting is still not read.
    expect(factOf(s, 2025, 'not_stored')).toMatchObject({ text: INVENTORY_NOT_CHECKED, open: true });
    expect(factOf(s, 2025, 'checked').text).toBe("The node's list: not checked yet; the sent count: block 46,898,696; the ETH balance: block 46,898,696");
    expect(inventoryKnown(s)).toMatchObject({ text: '1 transaction named elsewhere in this database is not stored.', open: true });
  });

  it('a check that stopped early is not checked, and the worker names the blocks', () => {
    const s = inventoryBody('half_checked');
    const sent = factOf(s, 2026, 'sent');
    expect(sent).toMatchObject({ text: INVENTORY_NOT_CHECKED, open: true });
    expect(sent.detail).toContain('Blocks 63700001 to 63700100 are not checked.');
    expect(factOf(s, 2026, 'eth')).toMatchObject({ text: INVENTORY_NOT_CHECKED, detail: 'Not computed: a balance or a fee was not read.', open: true });
    expect(factOf(s, 2026, 'checked')).toEqual({
      id: 'checked',
      label: 'Checked to',
      text: "The node's list: block 63,700,100; the sent count: block 63,700,000; the ETH balance: not checked yet",
      detail: 'The last read was at block 63,700,100.',
      open: true,
    });
  });

  it('nothing missing by count and still no proof does not read as accounted for', () => {
    const s = inventoryBody('edges_disagree');
    expect(s.years[0].nonces).toMatchObject({ missing_count: 0, none_missing: false });
    expect(factOf(s, 2026, 'sent')).toMatchObject({ text: 'Does not add up', open: true });
  });

  it('while no read has ended, nothing in the open year is proved, though the worker says swept and none_missing', () => {
    const s = inventoryBody('first_read_running');
    expect(s.years[0]).toMatchObject({ open: true, swept: true, nonces: { none_missing: true }, eth: { unexplained_wei: '0' } });
    expect(s.pinned_block).toBeNull();
    const y = yearOf(s, 2026);
    expect(y.facts!.filter((f) => !f.open).map((f) => f.id)).toEqual(['stored']);
    expect(y.facts!.map((f) => f.text)).toEqual(['16 transactions', INVENTORY_NOT_CHECKED, INVENTORY_NOT_CHECKED, 'None so far', 'Block 63,700,000']);
    expect(inventoryHeadline(s)).toBe('16 transactions stored. No read has ended yet.');
    expect(inventoryNeverRead(s)).toBe(false);
    expect(inventoryLeft(s, NOW)).toBeNull();
    expect(inventoryEarlierLine(s)).toBe('Years before 2026 have not been read yet.');
  });

  it('a try that did not reach the chain: the date and the block are the last read\'s, and the open year ends there in amber', () => {
    const s = inventoryBody('not_reached');
    expect(inventoryHeadline(s)).toBe('16 transactions stored. The last read was on 2026-12-23 14:05 UTC, at block 63,700,000. A later try did not reach the chain.');
    const open = yearOf(s, 2026);
    expect(open.title).toBe('2026, as read on 2026-12-23');
    expect(factOf(s, 2026, 'checked')).toEqual({ id: 'checked', label: 'Checked to', text: 'Block 63,700,000', detail: 'A later try did not reach the chain. Nothing after this block is checked.', open: true });
    expect(inventoryKnown(s)).toMatchObject({ text: 'Last compared with the transactions named elsewhere in this database at block 63,700,000. Not compared since.', open: true });
    expect(inventoryLeft(s, NOW)).toEqual({ label: 'What is left', text: 'The try of 2026-12-24 03:49:00 UTC did not reach the chain, so nothing was checked: the node limited the read (HTTP 429).', open: true });
    // A year that has ended is checked to its last block, whatever a later try did.
    expect(factOf(s, 2025, 'checked')).toMatchObject({ detail: null, open: false });
    // Not known is not fine either.
    for (const unknown of [null, undefined]) {
      expect(factOf({ ...inventoryBody('nothing_left'), last_try_reached_the_chain: unknown }, 2026, 'checked')).toMatchObject({ detail: 'Whether a later try failed is not known. Nothing after this block is checked.', open: true });
    }
  });

  it('the chain was never reached: no date and no block, and not "never read"', () => {
    const s = inventoryBody('never_reached');
    expect(inventoryHeadline(s)).toBe('0 transactions stored. No read has reached the chain yet.');
    expect(inventoryNeverRead(s)).toBe(false);
    expect(inventoryLeft(s, NOW)).toMatchObject({ text: expect.stringContaining('did not reach the chain'), open: true });
    expect(fine(s)).toEqual([]);
  });

  it('a read cut short: what was not reached is not checked, and no hash is forgotten', () => {
    const s = inventoryBody('limited');
    expect(factOf(s, 2026, 'sent')).toMatchObject({ text: INVENTORY_NOT_CHECKED, open: true });
    expect(factOf(s, 2026, 'not_stored')).toMatchObject({ text: '9', open: true });
    expect(yearOf(s, 2026).notStored!.hashes).toHaveLength(9);
    expect(inventoryEarlierLine(s)).toBe('Years before 2026 have not been read yet.');
    expect(inventoryKnown(s)).toMatchObject({ text: 'Not compared yet with the transactions named elsewhere in this database.', open: true });
  });

  it('with more hashes waiting than listed, the count is the worker\'s and the list says it is a part', () => {
    const s = inventoryBody('many_not_stored');
    expect(factOf(s, 2026, 'not_stored').text).toBe('60');
    expect(yearOf(s, 2026).notStored).toMatchObject({ label: 'Show the 50 hashes not stored', note: 'The worker lists 50 of 60.' });
  });

  it('newest first, whatever order the worker reads them in', () => {
    const s = inventoryBody('year_ended');
    expect(s.years.map((y) => y.year)).toEqual([2026, 2027, 2025, 2024, 2023]);
    const years = inventoryYears(s, Date.parse('2027-01-01T01:00:00Z'));
    expect(years.map((y) => y.title)).toEqual(['2027, as read on 2026-12-23', '2026', '2025', '2024', '2023']);
    expect(years[1].notes).toEqual(["The index was not yet listed whole a second time, a day or more after the year ended, with nothing new in it. A transfer it lists late could still be missing."]);
    expect(years[1].notOnChain).toMatchObject({ label: '1 listed once, then not found on the chain' });
  });

  it('a year the answer does not contain is shown as not read: a new year, and one between', () => {
    const s = inventoryBody('nothing_left');
    s.years = s.years.filter((y) => y.year !== 2024);
    const years = inventoryYears(s, Date.parse('2027-01-01T00:00:01Z'));
    expect(years.map((y) => [y.year, y.facts === null])).toEqual([[2027, true], [2026, false], [2025, false], [2024, true], [2023, false]]);
    // A device clock that is far off invents none.
    expect(inventoryYears(s, Date.parse('2099-01-01T00:00:00Z'))[0].year).toBe(2026);
    expect(inventoryYears(s, 0)[0].year).toBe(2026);
  });

  it('numbers in the count that no transaction used are said', () => {
    const s = inventoryBody('nothing_left');
    s.years[0].nonces!.used_by_no_transaction = [{ nonce: 3, block: 1 }];
    expect(factOf(s, 2026, 'sent')).toMatchObject({ text: 'All accounted for', detail: '1 number in the count belonged to no transaction.' });
  });
});

describe('null is never fine', () => {
  /** Null here is a statement (no error, still open), not a value that is not known. */
  const MEANS_NONE = /(^|\.)last_error$/;
  const paths = (v: unknown, at: (string | number)[] = []): (string | number)[][] =>
    v !== null && typeof v === 'object' ? Object.entries(v).flatMap(([k, inner]) => {
      const here = [...at, Array.isArray(v) ? Number(k) : k];
      return [here, ...paths(inner, here)];
    }) : [];
  const changed = (s: InventoryStatus, path: (string | number)[], value: unknown): InventoryStatus | null => {
    const copy = structuredClone(s) as unknown as Record<string | number, unknown>;
    let at = copy;
    for (const k of path.slice(0, -1)) at = at[k] as Record<string | number, unknown>;
    if (value === undefined && Array.isArray(at)) return null; // JSON has no such list
    if (value === undefined) delete at[path[path.length - 1]];
    else at[path[path.length - 1]] = value;
    return inventoryOf(copy);
  };

  it.each(INVENTORY_BODIES)('%s: no field set to null, dropped or of another type makes anything read as fine', (name) => {
    const s = inventoryBody(name);
    const before = new Set(fine(s));
    let tried = 0;
    for (const path of paths(s)) {
      // The hashes and the ten queries repeat one shape: the first of each is enough.
      if (path.some((k, i) => typeof k === 'number' && k > 0 && path[i - 1] !== 'years')) continue;
      const where = path.join('.');
      if (MEANS_NONE.test(where)) continue;
      for (const value of [null, undefined, 'x', {}]) {
        const other = changed(s, path, value);
        if (!other) continue; // not a status body: the card says it could not be read
        tried += 1;
        const more = fine(other).filter((f) => !before.has(f));
        // `pinned_block` and `last_block` say where a year ends; neither may prove more.
        expect(more, `${where} = ${JSON.stringify(value)}`).toEqual([]);
      }
    }
    expect(tried).toBeGreaterThan(20);
  });

  it.each([
    ['transactions', 'stored'],
    ['nonces', 'sent'],
    ['nonces.none_missing', 'sent'],
    ['checked_to_block', 'sent'],
    ['checked_to_block', 'checked'],
    ['eth', 'eth'],
    ['eth.unexplained_wei', 'eth'],
    ['eth.checked_to_block', 'eth'],
    ['eth.checked_to_block', 'checked'],
    ['backlog', 'not_stored'],
    ['swept', 'not_stored'],
    ['covered', 'not_stored'],
    ['covered.to_block', 'checked'],
  ] as const)('%s null: the line "%s" is open and says so', (path, id) => {
    for (const value of [null, undefined]) {
      const s = inventoryBody('nothing_left');
      expect(factOf(s, 2026, id).open).toBe(false);
      const other = changed(s, ['years', 0, ...path.split('.')], value)!;
      const f = factOf(other, 2026, id);
      expect(f.open).toBe(true);
      expect(f.text).toMatch(/not checked yet|not known|so far/i);
      expect(inventoryLeft(other, NOW)).toMatchObject({ open: true });
    }
  });

  it('a check that ended one block early is not a proof, whatever the flags say', () => {
    for (const [set, id] of [
      [(s: InventoryStatus) => (s.years[0].checked_to_block! -= 1), 'sent'],
      [(s: InventoryStatus) => (s.years[0].eth!.checked_to_block! -= 1), 'eth'],
      [(s: InventoryStatus) => (s.years[0].covered!.to_block! -= 1), 'not_stored'],
    ] as const) {
      const s = inventoryBody('nothing_left');
      set(s);
      expect(factOf(s, 2026, id).open, id).toBe(true);
      expect(factOf(s, 2026, 'checked').open, id).toBe(true);
    }
  });

  it('null as the last words is not a proof, and with something open it says so', () => {
    const s = inventoryBody('nothing_left');
    expect(s.last_error).toBeNull();
    // The worker's last words do not mention ETH that is not explained: 2023's is not.
    expect(inventoryLeft(s, NOW)).toEqual({ label: 'What is left', text: INVENTORY_NOTHING_LEFT_BUT_OPEN, open: true });
    s.years = s.years.map((y) => ({ ...y, eth: { ...y.eth, unexplained_wei: '0' } }));
    expect(inventoryLeft(s, NOW)).toEqual({ label: 'What is left', text: INVENTORY_NOTHING_LEFT, open: false });
    expect(INVENTORY_NOTHING_LEFT).toContain('That is not a proof');
    delete s.last_error;
    expect(inventoryLeft(s, NOW)).toMatchObject({ text: 'The worker did not say what is left.', open: true });
  });

  it('hashes of other tables compared before the last read are not compared since', () => {
    const s = inventoryBody('nothing_left');
    expect(inventoryKnown(s).open).toBe(false);
    s.pinned_block! += 1;
    expect(inventoryKnown(s)).toMatchObject({ text: 'Last compared with the transactions named elsewhere in this database at block 63,700,000. Not compared since.', open: true });
  });
});

describe('the worker sends what the card reads', () => {
  it('every field the card reads is in the worker\'s body: a renamed one would read as not checked for ever', () => {
    const s = inventoryBody('missing') as unknown as Record<string, unknown>;
    for (const k of ['status', 'reading', 'read', 'transactions', 'pinned_block', 'last_read_at', 'last_try_reached_the_chain', 'last_stored', 'last_error', 'known_hashes_the_index_missed', 'known_hashes', 'years', 'not_proved']) expect(s, k).toHaveProperty(k);
    const y = (s.years as Record<string, unknown>[])[0];
    for (const k of ['year', 'first_block', 'last_block', 'transactions', 'sent_by_the_wallet', 'failed', 'not_sent_by_the_wallet', 'covered', 'swept', 'listed_again.done', 'listed_again.text', 'checked_to_block', 'nonces.missing_count', 'nonces.none_missing', 'nonces.expected', 'nonces.used_by_no_transaction', 'nonces.text', 'eth.checked_to_block', 'eth.unexplained_wei', 'eth.text', 'backlog', 'not_stored.0.tx_hash', 'not_stored.0.block', 'not_stored.0.reason', 'not_on_chain', 'last_error', 'cursors.0.direction', 'cursors.0.category', 'cursors.0.last_error']) expect(y, k).toHaveProperty(k);
  });
});

describe('small words', () => {
  it('the worker\'s words are broken into lines and nothing else', () => {
    for (const name of INVENTORY_BODIES) {
      const said = inventoryBody(name).last_error ?? '';
      expect(inventoryLines(said).join(' ')).toBe(said);
    }
    expect(inventoryLines(inventoryBody('missing').last_error!).map((l) => l.slice(0, 13))).toEqual([
      '2026: erc721 ', '2026: 1 liste', '2026: 1 trans', '2026: 0x1fd49', '2025: erc721 ', '2024: erc721 ', '2023: erc721 ', '1 transaction',
    ]);
  });

  it('ETH is written from its wei by digits', () => {
    expect(ethOfWei('0')).toBe('0');
    expect(ethOfWei('-0')).toBe('0');
    expect(ethOfWei('1')).toBe('0.000000000000000001');
    expect(ethOfWei('-1500000000000000000')).toBe('1.5');
    expect(ethOfWei('123456789000000000000000001')).toBe('123456789.000000000000000001');
    for (const bad of ['', '1.5', '0x1', 'none']) expect(ethOfWei(bad)).toBeNull();
  });

  it('the headline states the time in UTC, and an unknown one as not known', () => {
    const s = inventoryBody('first_read');
    expect(inventoryHeadline(s)).toBe('16 transactions stored. The last read was on 2026-12-23 14:05 UTC, at block 63,700,000.');
    expect(inventoryHeadline({ ...s, last_read_at: null, transactions: null })).toBe('How many transactions are stored is not known. The last read was at a time that is not known, at block 63,700,000.');
    expect(inventoryHeadline({ ...s, last_read_at: null, pinned_block: null })).toBe('16 transactions stored. No read has reached the chain yet.');
    expect(inventoryHeadline({ ...s, last_try_reached_the_chain: null })).toMatch(/ Whether a later try failed is not known\.$/);
    expect(inventoryNeverRead(inventoryBody('never_read'))).toBe(true);
  });

  it('a gap in the node\'s list is named', () => {
    const s = inventoryBody('first_read');
    expect(inventoryIndexMissed(s)).toBeNull();
    expect(inventoryIndexMissed({ ...s, known_hashes_the_index_missed: ['0x1'] })).toBe("The node's list left out 1 transaction that this database already knew. It is stored.");
  });

  it('only a transaction hash becomes a link', () => {
    const hash = `0x${'a'.repeat(64)}`;
    expect(inventoryTxUrl(hash)).toBe(`https://basescan.org/tx/${hash}`);
    for (const bad of [null, 'javascript:alert(1)', '0x12', `${hash}/..`]) expect(inventoryTxUrl(bad)).toBeNull();
  });

  it('only a status body is one', () => {
    for (const bad of [null, undefined, '', [], {}, { status: 'ok', years: [] }, { status: 'read' }, { status: 'read', years: [null] }, { status: 'read', years: [{}] }]) expect(inventoryOf(bad)).toBeNull();
  });
});

// ------------------------------------------------------------------
// The controller
// ------------------------------------------------------------------

const refuse = (status: number, body: { error?: string; detail?: string } = {}) => async () => {
  throw Object.assign(new Error(body.detail ?? body.error ?? `HTTP ${status}`), { status, code: body.error, detail: body.detail });
};
const offline = async () => {
  throw new TypeError('Failed to fetch');
};
/** What GET answers after the read of a body: the same without `read`. */
const get = (name: Parameters<typeof inventoryBody>[0], over: Partial<InventoryStatus> = {}) => async () => {
  const { read: _read, ...body } = inventoryBody(name);
  return { ...body, ...over };
};
const post = (name: Parameters<typeof inventoryBody>[0]) => async () => inventoryBody(name);

function rig() {
  const gets: (() => Promise<unknown>)[] = [];
  const posts: (() => Promise<unknown>)[] = [];
  const calls: string[] = [];
  const clock = { now: INVENTORY_READ_AT };
  const token: { value: string | null } = { value: 'session-a' };
  let timer: { fn: () => void; ms: number } | null = null;
  const next = (kind: string, queue: (() => Promise<unknown>)[]) => {
    calls.push(kind);
    const answer = queue.shift();
    if (!answer) throw new Error(`no answer prepared for ${kind}`);
    return answer();
  };
  const controller = createInventoryController({
    api: { historyStatus: async () => next('GET', gets), historyBackfill: async () => next('POST', posts) },
    viewerToken: () => token.value,
    now: () => clock.now,
    later: (fn, ms) => {
      const mine = { fn, ms };
      timer = mine;
      return () => {
        if (timer === mine) timer = null;
      };
    },
    onChange: () => {},
  });
  return {
    controller,
    gets,
    posts,
    calls,
    clock,
    token,
    wait: () => timer?.ms ?? null,
    /** Let the timer fire and its request end. */
    fire: async () => {
      const t = timer!;
      timer = null;
      clock.now += t.ms;
      t.fn();
      await new Promise((r) => setTimeout(r, 0));
    },
  };
}

describe('the button', () => {
  it('a read that ends within its answer: the status is the new one, and the wait counts from the tap', async () => {
    const r = rig();
    r.gets.push(get('never_read'));
    await r.controller.load();
    expect(inventoryNeverRead(r.controller.state().status!)).toBe(true);
    expect(r.wait()).toBe(INVENTORY_IDLE_MS);
    r.posts.push(async () => {
      r.clock.now += 15_000;
      return inventoryBody('first_read');
    });
    await r.controller.tap();
    const s = r.controller.state();
    expect(s.status).toEqual(inventoryBody('first_read'));
    expect(s.message).toBe('The read ended: 16 new transactions stored.');
    expect(inventoryWait(s.notBeforeMs, r.clock.now)).toBe(45);
    expect(inventoryLeft(s.status!, NOW)!.text).toBe('The transfers of 2025, 2024, 2023 are listed again by another tap, in case the index left one out.');
    // A tap inside the wait asks for nothing.
    await r.controller.tap();
    expect(r.calls).toEqual(['GET', 'POST']);
    r.clock.now = INVENTORY_READ_AT + INVENTORY_COOLDOWN_MS;
    r.posts.push(post('nothing_left'));
    await r.controller.tap();
    expect(r.controller.state().message).toBe('The read ended: 0 new transactions stored.');
  });

  it('a read that runs on: the status is asked for until it ends, then its end is said', async () => {
    const r = rig();
    r.posts.push(post('first_read_running'));
    await r.controller.tap();
    expect(r.controller.state()).toMatchObject({ busy: false, message: null, status: { reading: true } });
    expect(r.wait()).toBe(INVENTORY_POLL_MS);
    r.gets.push(get('first_read_running'));
    await r.fire();
    expect(r.controller.state().status!.reading).toBe(true);
    // One answer that does not come changes nothing but the note; it is asked for again.
    r.gets.push(offline);
    await r.fire();
    expect(r.controller.state()).toMatchObject({ error: 'the worker did not answer (Failed to fetch)', status: { reading: true, transactions: 16 } });
    expect(r.wait()).toBe(INVENTORY_RETRY_MS);
    r.gets.push(get('limited'));
    await r.fire();
    expect(r.controller.state()).toMatchObject({ error: null, message: 'The read ended: 6 new transactions stored.', status: { reading: false } });
    expect(inventoryLeft(r.controller.state().status!, NOW)!.text).toBe('the node limited the read (HTTP 429) after 6 transactions were stored');
    expect(r.wait()).toBe(INVENTORY_IDLE_MS);
  });

  it('a read that is over without its end stored is not said to have ended well', async () => {
    const r = rig();
    r.gets.push(get('running'), get('running', { reading: false }));
    await r.controller.load();
    await r.fire();
    expect(r.controller.state().message).toBe('The read is over, and how it ended was not stored. Read again.');
  });

  it('a read that did not reach the chain is said so when it ends, and not as one whose end was not stored', async () => {
    const r = rig();
    r.gets.push(get('running'), get('not_reached'));
    await r.controller.load();
    await r.fire();
    expect(r.controller.state().message).toBe('The read did not reach the chain, so nothing was checked.');
    r.clock.now += INVENTORY_COOLDOWN_MS;
    r.posts.push(post('not_reached'));
    await r.controller.tap();
    expect(r.controller.state().message).toBe('The read did not reach the chain, so nothing was checked.');
  });

  it('a tap answered "running" whose read ended meanwhile says how it ended', async () => {
    const r = rig();
    r.gets.push(get('never_read'));
    await r.controller.load();
    r.posts.push(async () => ({ ...inventoryBody('first_read'), reading: false, read: { state: 'running' } }));
    await r.controller.tap();
    expect(r.controller.state().message).toBe('The read ended: 16 new transactions stored.');
    // The same before any status was seen.
    const first = rig();
    first.posts.push(async () => ({ ...inventoryBody('first_read'), reading: false, read: { state: 'running' } }));
    await first.controller.tap();
    expect(first.controller.state().message).toBe('The read ended: 16 new transactions stored.');
  });

  it('with no read running the status is still asked for: a read made elsewhere is seen, and an older message goes', async () => {
    const r = rig();
    r.posts.push(post('nothing_left'));
    await r.controller.tap();
    expect(r.controller.state().message).toBe('The read ended: 0 new transactions stored.');
    expect(r.wait()).toBe(INVENTORY_IDLE_MS);
    // Nothing new: the message stays.
    r.gets.push(get('nothing_left'));
    await r.fire();
    expect(r.controller.state().message).toBe('The read ended: 0 new transactions stored.');
    // Another device's read found something it could not store.
    r.gets.push(get('missing', { last_read_at: '2026-12-24T09:00:00+00:00' }));
    await r.fire();
    const s = r.controller.state();
    expect(s.message).toBeNull();
    expect(inventoryHeadline(s.status!)).toContain('2026-12-24 09:00 UTC');
    expect(factOf(s.status!, 2026, 'sent')).toMatchObject({ text: '1 missing', open: true });
    // Or did not reach the chain: its time is only in the words.
    r.gets.push(get('running', { last_read_at: '2026-12-24T09:00:00+00:00' }));
    await r.fire();
    expect(r.controller.state().status!.reading).toBe(true);
    expect(r.wait()).toBe(INVENTORY_POLL_MS);
  });

  it('why a tap failed stays said, though the status asked for after it is newer', async () => {
    const r = rig();
    r.gets.push(get('first_read'));
    await r.controller.load();
    r.posts.push(offline);
    r.gets.push(get('nothing_left', { last_read_at: '2026-12-24T09:00:00+00:00' }));
    await r.controller.tap();
    expect(r.controller.state().message).toMatch(/not known whether a read started\.$/);
  });

  it('coming back to the page asks at once, and not while a tap waits for its answer', async () => {
    const page = Object.assign(new EventTarget(), { visibilityState: 'visible' as DocumentVisibilityState });
    const r = rig();
    const stop = onPageVisible(page, () => void r.controller.load());
    const event = (state: DocumentVisibilityState) => {
      page.visibilityState = state;
      page.dispatchEvent(new Event('visibilitychange'));
    };
    event('hidden');
    expect(r.calls).toEqual([]);
    r.gets.push(get('first_read'));
    event('visible');
    expect(r.calls).toEqual(['GET']);
    let answer!: (body: unknown) => void;
    r.posts.push(() => new Promise((resolve) => (answer = resolve)));
    const tap = r.controller.tap();
    event('visible');
    expect(r.calls).toEqual(['GET', 'POST']);
    answer(inventoryBody('nothing_left'));
    await tap;
    expect(r.controller.state().status).toEqual(inventoryBody('nothing_left'));
    stop();
    event('visible');
    expect(r.calls).toEqual(['GET', 'POST']);
  });

  it('already running for someone else: no message of its own, and the poll', async () => {
    const r = rig();
    r.posts.push(post('running'));
    await r.controller.tap();
    expect(r.controller.state()).toMatchObject({ message: null, status: { reading: true } });
    expect(r.wait()).toBe(INVENTORY_POLL_MS);
    expect(inventoryLeft(r.controller.state().status!, NOW)!.label).toBe('Left by the read before this one');
  });

  it('inside the worker\'s wait: its seconds count, not the page\'s', async () => {
    const r = rig();
    r.posts.push(post('cooldown'));
    await r.controller.tap();
    const s = r.controller.state();
    expect(s.message).toBe('No new read: reads start at least a minute apart.');
    expect(inventoryWait(s.notBeforeMs, r.clock.now)).toBe(42);
    expect(inventoryWait(s.notBeforeMs, r.clock.now + 41_001)).toBe(1);
    expect(inventoryWait(s.notBeforeMs, r.clock.now + 42_000)).toBe(0);
  });

  it('a read whose task broke off says the worker\'s words', async () => {
    const r = rig();
    r.posts.push(async () => ({ ...inventoryBody('nothing_left'), read: { state: 'finished', stored: null, stopped: "the read's task stopped before it ended" } }));
    await r.controller.tap();
    expect(r.controller.state().message).toBe("The read broke off. It said: the read's task stopped before it ended");
  });

  it('401: the button goes until a new sign-in, and the figures stay', async () => {
    const r = rig();
    r.gets.push(get('first_read'));
    await r.controller.load();
    r.posts.push(refuse(INVENTORY_REFUSALS.signed_out.status, INVENTORY_REFUSALS.signed_out.body));
    await r.controller.tap();
    expect(r.controller.state()).toMatchObject({ refusedToken: 'session-a', message: 'The sign-in ended, so nothing was read.', status: { transactions: 16 }, notBeforeMs: null });
    expect(r.calls).toEqual(['GET', 'POST']);
  });

  it('429: said, a minute to wait, and the status is asked for again', async () => {
    const r = rig();
    r.posts.push(refuse(429));
    r.gets.push(get('first_read'));
    await r.controller.tap();
    const s = r.controller.state();
    expect(s.message).toBe('Too many requests (HTTP 429), so nothing was read. Wait a minute.');
    expect(inventoryWait(s.notBeforeMs, r.clock.now)).toBe(60);
    expect(s.status).toMatchObject({ transactions: 16 });
  });

  it('no answer to the tap: a read may run all the same, and the status is asked', async () => {
    const r = rig();
    r.posts.push(offline);
    r.gets.push(get('running'));
    await r.controller.tap();
    expect(r.controller.state()).toMatchObject({ busy: false, message: 'The worker did not answer (Failed to fetch), so it is not known whether a read started.', status: { reading: true } });
    expect(r.wait()).toBe(INVENTORY_POLL_MS);
  });

  it('a refusal in words is said in them', async () => {
    const r = rig();
    r.posts.push(refuse(INVENTORY_REFUSALS.no_rpc_key.status, INVENTORY_REFUSALS.no_rpc_key.body));
    r.gets.push(get('never_read'));
    await r.controller.tap();
    expect(r.controller.state().message).toBe('The worker refused or failed (HTTP 503): No RPC key is configured, so nothing was read.');
    expect(r.controller.state().notBeforeMs).toBeNull();
  });

  it('a worker too old for the route: on the page\'s opening and on a tap', async () => {
    const r = rig();
    r.gets.push(refuse(404));
    await r.controller.load();
    expect(r.controller.state()).toMatchObject({ tooOld: true, status: null, error: null });
    expect(r.wait()).toBeNull();
    await r.controller.tap();
    expect(r.calls).toEqual(['GET']);
    const back = rig();
    back.gets.push(get('first_read'));
    await back.controller.load();
    back.posts.push(refuse(404));
    await back.controller.tap();
    expect(back.controller.state()).toMatchObject({ tooOld: true, status: null, busy: false });
  });

  it('a status that cannot be had is an error, never an empty history, and is asked for again', async () => {
    const r = rig();
    r.gets.push(refuse(INVENTORY_REFUSALS.no_database.status, INVENTORY_REFUSALS.no_database.body), async () => ({ hello: 1 }), get('first_read'));
    await r.controller.load();
    expect(r.controller.state()).toMatchObject({ status: null, error: 'HTTP 503: The stored transactions could not be read, so nothing is said about them' });
    expect(r.wait()).toBe(INVENTORY_RETRY_MS);
    await r.fire();
    expect(r.controller.state().error).toBe('the worker answered with something that is not a status');
    await r.fire();
    expect(r.controller.state()).toMatchObject({ error: null, status: { transactions: 16 } });
  });

  it('an older answer never replaces a newer one, and nothing changes after the card is gone', async () => {
    const r = rig();
    let late!: (body: unknown) => void;
    r.gets.push(() => new Promise((resolve) => (late = resolve)));
    const opening = r.controller.load();
    r.posts.push(post('first_read'));
    await r.controller.tap();
    late(await get('never_read')());
    await opening;
    expect(r.controller.state().status!.transactions).toBe(16);
    r.controller.dispose();
    r.gets.push(get('never_read'));
    await r.controller.load();
    expect(r.controller.state().status!.transactions).toBe(16);
    expect(r.wait()).toBeNull();
  });

  it('two taps at once are one', async () => {
    const r = rig();
    r.posts.push(post('first_read'));
    await Promise.all([r.controller.tap(), r.controller.tap()]);
    expect(r.calls).toEqual(['POST']);
  });

  it('the POST carries no body and no parameter; the GET needs no session', () => {
    const client = readFileSync(new URL('./api/client.ts', import.meta.url), 'utf8');
    expect(client).toContain("historyBackfill: () => request<unknown>('/history/backfill', { method: 'POST', headers: viewerAuthHeader() })");
    expect(client).toContain("historyStatus: () => request<unknown>('/history/status', { cache: 'no-store' })");
  });
});

it('a year with no known end is never the last word on itself', () => {
  const { years } = inventoryBody('nothing_left');
  for (const y of years) {
    const v = inventoryYear({ ...y, last_block: null }, { pinned_block: null, last_read_at: null, last_try_reached_the_chain: true });
    expect(v.facts!.filter((f) => !f.open).map((f) => f.id)).toEqual(['stored']);
  }
});
