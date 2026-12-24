/**
 * Static renders of the transaction inventory card (#232), one per state, on the worker's
 * own bodies (../inventory.fixture.ts). What the card does is tested on its controller in
 * ../inventory.test.ts.
 */
import { readFileSync } from 'node:fs';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { INVENTORY_NEVER_READ, INVENTORY_TOKENS_LINE, INVENTORY_VIEW_START, type InventoryViewState } from '../inventory';
import { INVENTORY_BODIES, INVENTORY_READ_AT, inventoryBody, type InventoryBodyName } from '../inventory.fixture';
import { InventoryCard, InventoryCardView } from './InventoryCard';

const NOW = INVENTORY_READ_AT + 60_000;
const view = (state: Partial<InventoryViewState>, signedIn = true, nowMs = NOW, compact = false) =>
  renderToStaticMarkup(<InventoryCardView state={{ ...INVENTORY_VIEW_START, ...state }} signedIn={signedIn} nowMs={nowMs} onRead={() => {}} compact={compact} />);
const card = (name: InventoryBodyName, signedIn = true, over: Partial<InventoryViewState> = {}) => view({ status: inventoryBody(name), ...over }, signedIn);
const text = (html: string) => html.replace(/<[^>]+>/g, ' ').replace(/&#x27;/g, "'").replace(/&amp;/g, '&').replace(/\s+/g, ' ').trim();
const button = (html: string) => html.match(/<button[^>]*>([^<]*)<\/button>/);
const count = (html: string, needle: string) => html.split(needle).length - 1;

describe('the card in each state', () => {
  it('never read: one sentence and the button, and nothing else', () => {
    const html = card('never_read');
    expect(text(html)).toBe(`WALLET TRANSACTIONS ${INVENTORY_NEVER_READ} READ TRANSACTIONS`);
    expect(button(html)![0]).not.toContain('disabled');
    expect(text(card('never_read', false))).toBe(`WALLET TRANSACTIONS ${INVENTORY_NEVER_READ} Sign in with wallet to read more`);
  });

  it('signed out: the whole status and no button', () => {
    const html = card('missing', false);
    expect(button(html)).toBeNull();
    expect(html).toContain('inventory-sign-in-line');
    expect(count(html, 'data-testid="inventory-year"')).toBe(4);
    expect(text(html)).toContain('Sent by the wallet: 1 missing');
  });

  it('after a read: each year, what is left in the worker\'s words, and the wait', () => {
    const html = card('first_read', true, { message: 'The read ended: 16 new transactions stored.', notBeforeMs: NOW + 30_000 });
    expect(button(html)![1]).toBe('READ AGAIN IN 30 S');
    expect(button(html)![0]).toContain('disabled');
    expect([...html.matchAll(/data-year="(\d+)"/g)].map((m) => m[1])).toEqual(['2026', '2025', '2024', '2023']);
    expect(text(html)).toContain('What is left: The transfers of 2025, 2024, 2023 are listed again by another tap, in case the index left one out.');
    expect(text(html)).toContain('The read ended: 16 new transactions stored.');
    expect(text(html)).toContain('Checked to: Block 63,700,000');
  });

  it('while a read runs: said, with the button held, also to a viewer who is not signed in', () => {
    for (const name of ['running', 'first_read_running'] as const) {
      const html = card(name);
      expect(button(html)![0]).toContain('disabled');
      expect(button(html)![1]).toBe('READING THE CHAIN…');
      expect(text(html)).toContain('A read is running. The figures here can change until it ends.');
      expect(text(card(name, false))).toContain('A read is running.');
    }
    expect(button(view({ busy: true }))![1]).toBe('READING THE CHAIN…');
  });

  it('missing hashes: a count and a closed list of links with the reasons', () => {
    const html = card('missing');
    const stuck = `0x${'a'.repeat(64)}`;
    expect(html).toContain(`href="https://basescan.org/tx/${stuck}"`);
    expect(text(html)).toContain('Listed but not stored: 1');
    expect(text(html)).toContain('Block 63,640,000: the node has no receipt for it');
    expect(html).not.toMatch(/<details[^>]*\bopen\b/);
    expect(count(card('many_not_stored'), 'basescan.org/tx/')).toBe(50);
    expect(text(card('many_not_stored'))).toContain('The worker lists 50 of 60.');
    expect(text(card('year_ended'))).toContain('1 listed once, then not found on the chain');
  });

  it('a worker too old: said, no button, and no figure', () => {
    const html = view({ tooOld: true });
    expect(text(html)).toBe('WALLET TRANSACTIONS This worker is too old for the transaction inventory, which arrived with v0.13.0. Nothing is known here about what is stored.');
  });

  it('no status: never an empty history, and what is shown from before is said to be', () => {
    expect(text(view({ error: 'the worker did not answer (Failed to fetch)' }))).toContain('The status could not be read: the worker did not answer (Failed to fetch). Nothing is known here about what is stored.');
    expect(text(view({ error: 'HTTP 503: x', status: inventoryBody('first_read') }))).toContain('The status could not be read again: HTTP 503: x. What is below is from before.');
    expect(text(view({}))).toContain('Asking the worker what is stored…');
    expect(text(view({}))).not.toContain(INVENTORY_NEVER_READ);
  });

  it('a try that did not reach the chain never dates the older figures', () => {
    const html = card('not_reached');
    expect(text(html)).toContain('The last read was on 2026-12-23 14:05 UTC, at block 63,700,000. A later try did not reach the chain.');
    expect(text(html)).not.toMatch(/2026, so far|last read was on 2026-12-24/);
    expect(html).toMatch(/data-testid="inventory-checked" data-open="true"[^>]*><dt[^>]*>Checked to: <\/dt><dd style="[^"]*color:#d29922">Block 63,700,000/);
    expect(html).toMatch(/data-testid="inventory-left" data-open="true"/);
    expect(text(card('never_reached'))).toContain('0 transactions stored. No read has reached the chain yet.');
  });

  it('asks again on coming back to the page and after a sign-in', () => {
    const source = readFileSync(new URL('./InventoryCard.tsx', import.meta.url), 'utf8');
    expect(source).toContain('onPageVisible(document, () => void controller.load())');
    expect(source).toMatch(/controllerRef\.current\?\.load\(\);\n  \}, \[token\]\);/);
  });

  it('starts by asking, on the server too', () => {
    expect(renderToStaticMarkup(<InventoryCard />)).toContain('Asking the worker what is stored…');
  });
});

describe('what the card never does', () => {
  const every = INVENTORY_BODIES.flatMap((name) => [true, false].map((signedIn) => [name, signedIn] as const));

  it.each(every)('%s, signed in %s: no overall "complete", no input, no success colour, one button at most', (name, signedIn) => {
    const html = card(name, signedIn);
    // The word stands once: in the sentence that says what can never be proved so.
    const said = text(html).replace(INVENTORY_TOKENS_LINE, '');
    expect(said).not.toMatch(/\bcomplete|\bfully\b|up to date|all good|verified|no problem/i);
    expect(html).not.toMatch(/<input|<select|<form|<textarea|✓|✔|#10b981|#3fb950|#7ee787/i);
    expect(count(html, '<button')).toBe(signedIn ? 1 : 0);
    expect(html).not.toMatch(/undefined|NaN|\[object|>null</);
  });

  it('tokens others sent are said once to have no proof, whenever a year is shown', () => {
    for (const name of INVENTORY_BODIES) expect(count(card(name), INVENTORY_TOKENS_LINE), name).toBe(name === 'never_read' ? 0 : 1);
    expect(text(card('nothing_left'))).toContain('Nothing on the chain counts them, so none missing cannot be proved.');
  });

  it('every line that is not proved is marked and coloured apart', () => {
    const html = card('half_checked');
    expect(html).toMatch(/data-testid="inventory-sent" data-open="true"[^>]*><dt[^>]*>Sent by the wallet: <\/dt><dd style="[^"]*color:#d29922">Not checked yet/);
    expect(html).toMatch(/data-testid="inventory-eth" data-open="true"/);
  });

  it('stands after everything else on the dashboard, and low on the phone page', () => {
    const app = readFileSync(new URL('../App.tsx', import.meta.url), 'utf8');
    expect(app.indexOf('<InventoryCard />')).toBeGreaterThan(app.indexOf('</main>'));
    expect(app).toContain('bottom={<><InventoryCard compact /><LitePhoneSetup /></>}');
  });
});
