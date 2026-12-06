/**
 * Static renders of the exit preview card (snapshot 2.16.0). The frontend tests have no
 * DOM, so these check the markup the components produce. The block and its event are
 * the worker's own, built from its live snapshot of 2026-12-06; the quotes are one read
 * recorded at Base block 66880123, and the worker's partial answer on the same recorded
 * answers. What the card does (the held read on mount, the tap, the 401) is tested on
 * its controller in ../exit.test.ts.
 */
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { EVENT_CARDS, anchorId, stripRenders } from '../events';
import { EXIT_WALLET_NOCK_UNKNOWN } from '../exit';
import {
  EXIT_FIXTURE_QUOTED_AT,
  EXIT_PREVIEW_BLOCK,
  EXIT_PREVIEW_EVENT,
  EXIT_QUOTES_BLOCK_66880123,
  EXIT_QUOTES_NOT_READ,
  EXIT_QUOTES_PARTIAL_BLOCK_66880123,
} from '../exit.fixture';
import type { ExitPreview, ExitQuotes, ExitVenueQuote } from '../types/snapshot';
import { EventAnchors } from './EventAnchors';
import { ExitCardView, ExitQuietLine, ExitQuietLineView, type ExitCardViewProps } from './ExitCard';
import { TopOfPageEvents, TopOfPageLiteEvents } from './TopOfPage';

const QUOTED = Date.parse(EXIT_FIXTURE_QUOTED_AT);
const FRESH = QUOTED + 4 * 60_000;
const STALE = Date.parse('2026-12-06T14:27:30Z');
const NO_INPUT = /<input|<select|<form|<textarea/;
/** The words this feature never says to the operator. */
const CALL_WORDS = /\b(recommend\w*|should|best|must)\b|sell now/i;
const IMPERATIVE = /\b(you need to|please|make sure|pull now)\b/i;
const count = (html: string, needle: string) => html.split(needle).length - 1;
const text = (html: string) => html.replace(/<[^>]+>/g, ' ').replace(/&#x27;/g, "'").replace(/&amp;/g, '&').replace(/&gt;/g, '>').replace(/\s+/g, ' ');
const hrefs = (html: string) => [...html.matchAll(/href="([^"]*)"/g)].map((m) => m[1]);

const view = (over: Partial<ExitCardViewProps> = {}) =>
  renderToStaticMarkup(<ExitQuietLineView preview={EXIT_PREVIEW_BLOCK} quotes={null} nowMs={FRESH} signedIn={false} {...over} />);
const read = (over: Partial<ExitCardViewProps> = {}) => view({ quotes: EXIT_QUOTES_BLOCK_66880123, ...over });
/** The worker's partial answer: the v2 pool unavailable, no mid, no supply, no reserves, a fee not read. */
const partial = (over: Partial<ExitCardViewProps> = {}) => view({ quotes: EXIT_QUOTES_PARTIAL_BLOCK_66880123, ...over });
const POOL_NOTE =
  "No swap page is linked for this pool: app.aero.xyz did not list it on 2026-11-14, the Aero app's quoter reverted for it on 2026-12-06, and which app trades it was not established. The figure is the pool's own getAmountOut answer.";
/** The rows of one place, cut out of the markup: from its row to the next place or the end of the table. */
const placeRows = (html: string, venue: string): string[] =>
  html
    .split('<tr data-testid="exit-place" ')
    .slice(1)
    .filter((part) => part.startsWith(`data-venue="${venue}"`))
    .map((part) => part.split('</tbody>')[0]);

/** The recorded read with one place's link changed; every figure stays the worker's. */
const withVenue = (name: string, change: Partial<ExitVenueQuote>): ExitQuotes => ({
  ...EXIT_QUOTES_BLOCK_66880123,
  sizes: EXIT_QUOTES_BLOCK_66880123.sizes.map((s) => ({ ...s, venues: s.venues.map((v) => (v.venue === name ? { ...v, ...change } : v)) })),
});

/**
 * What is open when the card is opened: the card's markup with every fold inside it cut
 * out (each <details> after the quiet line's own, balanced).
 */
const openPart = (html: string): string => {
  const card = html.slice(html.indexOf('<section data-testid="exit-card"'));
  let out = '';
  let depth = 0;
  for (const piece of card.split(/(<details[^>]*>|<\/details>)/)) {
    if (piece.startsWith('<details')) depth += 1;
    else if (piece === '</details>') depth = Math.max(0, depth - 1);
    else if (depth === 0) out += piece;
  }
  return out;
};
/** The summary line of each fold inside the card, in order. */
const foldLines = (html: string): string[] =>
  [...html.slice(html.indexOf('<section data-testid="exit-card"')).matchAll(/<summary[^>]*>(.*?)<\/summary>/g)].map((m) => text(m[1]).trim());

/** The quiet event, as the worker pins it (testdata/exit/exit_preview_event.json). */
const EXIT_EVENT = EXIT_PREVIEW_EVENT;

describe('ExitCard: the folded line', () => {
  it('is folded by default, one line that states a measurement', () => {
    const html = view();
    expect(html).toMatch(/^<details data-testid="exit-quiet-line"[^>]*><summary[^>]*>Exit preview: 187,264\.2333 NOCK in the wallet · nothing is read until you ask<\/summary>/);
    expect(html).not.toContain('<details open');
    // The quiet line, and inside the card one fold: the details.
    expect(count(html, '<details')).toBe(2);
    expect(html).toContain('data-testid="exit-card"');
  });

  it('before a read, open shows the question, the wallet amount and the sign-in line; the rest is folded', () => {
    const open = text(openPart(view()));
    expect(open).toContain("If the wallet's 187,264.2333 NOCK were sold now, which place would return the most USDC, and how much less would the next place return?");
    expect(open).toContain('Sign in with wallet to read quotes');
    for (const folded of ['Floor:', 'Cost:', 'In the wallet:', 'Not in the wallet', 'Amounts a read would quote', EXIT_PREVIEW_BLOCK.statement, 'One tap asks the worker']) {
      expect(open, folded).not.toContain(folded);
    }
    expect(foldLines(view())).toEqual(['Details: where the NOCK is, the routes, the reference price, the caveat']);
    // Signed in, the button stands where the sign-in line was, with one short line beside it.
    const signed = text(openPart(view({ signedIn: true, onRead: () => {} })));
    expect(signed).toContain('READ EXIT QUOTES');
    expect(signed).toContain('Read-only: one read at one block; nothing is built, signed or sent.');
  });

  it('before a read, with the worker\'s "not read" answer, the answer is folded and nothing else opens', () => {
    const html = view({ quotes: EXIT_QUOTES_NOT_READ, signedIn: true, onRead: () => {} });
    const open = text(openPart(html));
    expect(open).toContain("If the wallet's 187,264.2333 NOCK were sold now");
    expect(open).not.toContain('Quotes: not read');
    expect(open).not.toContain('Selling');
    expect(text(html)).toContain(`Quotes: not read. ${EXIT_QUOTES_NOT_READ.detail}`);
    expect(html).not.toContain('<table');
    expect(html).not.toContain('data-testid="exit-headline"');
  });

  it('an older snapshot without the block renders nothing', () => {
    expect(renderToStaticMarkup(<ExitQuietLine data={{ derived_metrics: {} }} />)).toBe('');
    expect(renderToStaticMarkup(<ExitQuietLine data={{ derived_metrics: { exit_preview: null } }} />)).toBe('');
    expect(renderToStaticMarkup(<ExitQuietLine data={null} />)).toBe('');
    expect(renderToStaticMarkup(<ExitQuietLine data={undefined} compact />)).toBe('');
  });

  it('with the block its first markup is the folded line with no button and no quotes', () => {
    // A static render runs no effect, so this is the card before the worker was asked
    // for anything. What it asks and when is tested on its controller (exit.test.ts).
    const html = renderToStaticMarkup(<ExitQuietLine data={{ derived_metrics: { exit_preview: EXIT_PREVIEW_BLOCK } }} syncStatus="fresh" />);
    expect(html).toContain('data-testid="exit-quiet-line"');
    expect(html).not.toContain('<details open');
    // No viewer session here, so no button; and no quotes until the worker was asked.
    expect(html).not.toContain('<button');
    expect(html).toContain('Sign in with wallet to read quotes');
    expect(html).not.toContain('data-testid="exit-quotes"');
  });
});

describe('ExitCard: where the NOCK is', () => {
  it('states the wallet, each position that holds NOCK, the floor and the cost coverage', () => {
    const html = view();
    const t = text(html);
    expect(t).toContain(EXIT_PREVIEW_BLOCK.statement);
    expect(t).toContain('In the wallet: 187,264.2333 NOCK of 195,449 NOCK held. One swap sells only what is in the wallet.');
    expect(t).toContain("Not in the wallet (3 positions; NOCK in a position is not swappable until it is withdrawn in its venue's app):");
    expect(t).toContain('WETH/NOCK bet #6556250 (Aero CL): 3,893.3551 NOCK with WETH, staked in a gauge');
    expect(count(html, 'staked in a gauge')).toBe(3);
    // The staked Aero bets carry no link: the worker sends none (the only page known
    // for one is the pool's deposit page, which starts a new position).
    expect(hrefs(html)).toEqual([]);
    expect(html).not.toContain('/deposit');
    expect(t).not.toContain('open its page');
    expect(t).toContain(`Floor: ${EXIT_PREVIEW_BLOCK.floor.text}`);
    expect(t).toContain('a total below it brings the DEFENSIVE LOCK directive and a push');
    expect(t).toContain(`Cost: ${EXIT_PREVIEW_BLOCK.basis.text}`);
    expect(t).toContain("Amounts a read would quote: 187,264.2333 NOCK (the wallet's NOCK); 95,449 NOCK (the NOCK above your floor).");
  });

  it('a position page outside the two known apps gets no link, and a position not staked does not say staked', () => {
    const preview: ExitPreview = {
      ...EXIT_PREVIEW_BLOCK,
      locked: [{ ...EXIT_PREVIEW_BLOCK.locked[0], page_url: 'https://example.com/deposit', staked_in_gauge: false }, { ...EXIT_PREVIEW_BLOCK.locked[1], page_url: null }],
    };
    const html = view({ preview });
    expect(hrefs(html)).toEqual([]);
    expect(count(html, 'staked in a gauge')).toBe(1);
    expect(text(html)).toContain('Not in the wallet (2 positions;');
  });

  it('a Uniswap position is linked to its own page, labelled with the host', () => {
    const page = 'https://app.uniswap.org/positions/v4/base/2260170';
    const preview: ExitPreview = { ...EXIT_PREVIEW_BLOCK, locked: [{ ...EXIT_PREVIEW_BLOCK.locked[0], label: 'USDC/NOCK range #2260170 (Uniswap v4)', other_token: 'USDC', staked_in_gauge: false, page_url: page }] };
    const html = view({ preview });
    expect(hrefs(html)).toEqual([page]);
    expect(text(html)).toContain('open its page on app.uniswap.org ↗');
  });

  it('a wallet amount the snapshot does not state: no button, and it is not called "no NOCK"', () => {
    const preview: ExitPreview = {
      ...EXIT_PREVIEW_BLOCK,
      status: 'wallet_nock_unknown',
      wallet_nock: null,
      sizes: [],
      floor: { ...EXIT_PREVIEW_BLOCK.floor, nock_after_wallet_sale: null, text: `Your floor is 100,000 NOCK and you hold 195,449 NOCK, 95,449 above it. ${EXIT_WALLET_NOCK_UNKNOWN} While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push.` },
    };
    const html = view({ preview, signedIn: true, onRead: () => {} });
    const t = text(html);
    expect(html).toContain('data-testid="exit-card" data-status="wallet_nock_unknown"');
    expect(html).toContain("Exit preview: the wallet&#x27;s NOCK is not stated in this snapshot · there is nothing to quote</summary>");
    expect(html).not.toContain('<button');
    expect(t).toContain("In the wallet: not stated. The wallet's NOCK is not a plain number in this snapshot, so what one swap could sell is not stated. 195,449 NOCK held in total.");
    expect(t).toContain("The wallet's NOCK is not known from this snapshot, so there is no amount to quote and no quotes to read.");
    expect(t).toContain("Amounts a read would quote: none (the wallet's NOCK is not known from this snapshot).");
    expect(t).not.toMatch(/holds no NOCK|no NOCK in the wallet/);
    expect(t).not.toContain('n/a');
    // What the positions hold is still stated.
    expect(count(html, 'staked in a gauge')).toBe(3);
  });

  it('with no NOCK in the wallet there is no button, signed in or not', () => {
    const preview: ExitPreview = { ...EXIT_PREVIEW_BLOCK, status: 'no_wallet_nock', wallet_nock: '0', sizes: [] };
    const html = view({ preview, signedIn: true, onRead: () => {} });
    expect(html).toContain('Exit preview: no NOCK in the wallet · there is nothing to quote</summary>');
    expect(html).not.toContain('<button');
    expect(text(html)).toContain('The wallet holds no NOCK, so there is nothing one swap could sell and no quotes to read.');
    expect(text(html)).toContain('Amounts a read would quote: none (the wallet holds no NOCK).');
  });

  it('a snapshot that is not fresh says so', () => {
    expect(text(view({ syncStatus: 'stale' }))).toContain('As of the last snapshot: the sync is delayed, so this may be out of date.');
    expect(text(view({ syncStatus: 'fresh' }))).not.toContain('As of the last snapshot');
  });
});

describe('ExitCard: the one tap', () => {
  it('the button is absent when not signed in; a plain line stands there instead', () => {
    const html = view({ signedIn: false, onRead: () => {} });
    expect(html).not.toContain('<button');
    expect(html).not.toContain('READ EXIT QUOTES');
    expect(html).toContain('<div data-testid="exit-sign-in-line"');
    expect(text(html)).toContain('Sign in with wallet to read quotes');
  });

  it('signed in, there is exactly one button and it takes nothing typed', () => {
    const html = view({ signedIn: true, onRead: () => {} });
    expect(count(html, '<button')).toBe(1);
    expect(html).toMatch(/<button type="button" data-testid="exit-read-button"[^>]*>READ EXIT QUOTES<\/button>/);
    expect(html).not.toContain('exit-sign-in-line');
    expect(text(html)).toContain('It takes no amount, and nothing is built, signed or sent.');
    expect(html).not.toMatch(NO_INPUT);
    const busy = view({ signedIn: true, onRead: () => {}, busy: true });
    expect(busy).toMatch(/<button type="button" data-testid="exit-read-button" disabled=""[^>]*>READING THE CHAIN…<\/button>/);
  });

  it('a refusal, the cooldown and a lost worker are said under the button', () => {
    const html = view({ signedIn: false, message: 'The sign-in ended. Sign in with wallet to read quotes.' });
    expect(html).toContain('role="status"');
    expect(text(html)).toContain('The sign-in ended. Sign in with wallet to read quotes.');
    const held = read({ signedIn: true, onRead: () => {}, quotes: { ...EXIT_QUOTES_BLOCK_66880123, cooldown: true }, message: 'Inside the 60 s wait between reads: this is the read the worker already holds, not a new one.' });
    expect(text(held)).toContain('this is the read the worker already holds, not a new one');
    expect(text(held)).toContain('block 66,880,123');
    // A tap that brought no read: the worker's words under the button, the earlier figures below.
    const kept = read({
      signedIn: true,
      onRead: () => {},
      message: "Quotes: unavailable. the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted. The earlier read is still the one held. The figures shown here are from the earlier read.",
    });
    expect(text(kept)).toContain('so nothing was quoted. The earlier read is still the one held. The figures shown here are from the earlier read.');
    expect(kept).toContain('data-testid="exit-quotes" data-status="ok"');
    expect(text(kept)).toContain('1,793.870971 USDC');
  });

  it('before any read the card says so in the worker\'s words, and when the worker cannot be asked', () => {
    const none = view({ quotes: EXIT_QUOTES_NOT_READ });
    expect(none).toContain('data-testid="exit-quotes" data-status="not_read"');
    expect(text(none)).toContain(`Quotes: not read. ${EXIT_QUOTES_NOT_READ.detail}`);
    expect(none).not.toContain('<table');
    expect(none).not.toContain('exit-swap-link');
    const lost = view({ latestError: 'Worker unreachable: Failed to fetch' });
    expect(text(lost)).toContain('Quotes: the read the worker holds could not be had (Worker unreachable: Failed to fetch).');
  });
});

describe('ExitCard: after a read, at a glance', () => {
  it('the headline answers the question in one sentence: the place, its USDC, the difference and the next place', () => {
    const html = read();
    expect(count(html, 'data-testid="exit-headline"')).toBe(1);
    expect(html).toMatch(
      /<div data-testid="exit-headline"[^>]*>Selling the wallet&#x27;s 187,264\.2333 NOCK: Aerodrome v2 pool returns \$1,793\.87, \$102\.19 more than the next place \(Uniswap, \$1,691\.68\)\.<\/div>/,
    );
    // The difference is the worker's own figure, and the place is the one the worker named.
    expect(EXIT_QUOTES_BLOCK_66880123.sizes[0].more_usdc_by_usd).toBe('102.19');
    expect(EXIT_QUOTES_BLOCK_66880123.sizes[0].more_usdc_venue).toBe('Aerodrome v2 pool');
    // It is open, with the block and the age right under it.
    const open = text(openPart(html));
    expect(open).toContain("Selling the wallet's 187,264.2333 NOCK: Aerodrome v2 pool returns $1,793.87");
    expect(open).toContain('block 66,880,123 · 2026-12-06 14:13:20 UTC · read 4 minutes ago');
    // The other amount's headline is in its own fold.
    expect(text(html)).toContain('Selling the 95,449 NOCK above your floor: Aerodrome v2 pool returns $916.85, $37.12 more than the next place (Uniswap, $879.72).');
    expect(open).not.toContain('Selling the 95,449 NOCK');
  });

  it('with no place named by the worker the headline names none as returning more', () => {
    const tie: ExitQuotes = {
      ...EXIT_QUOTES_BLOCK_66880123,
      sizes: EXIT_QUOTES_BLOCK_66880123.sizes.map((s) => ({ ...s, more_usdc_venue: null, more_usdc_by_usd: null, more_usdc_by_pct: null })),
    };
    const html = read({ quotes: tie });
    expect(text(html)).toContain('no place returns more than the others');
    expect(html).not.toContain('data-testid="exit-returns-more"');
    expect(html).not.toContain('more than the next place');
  });

  it('a short table per amount: the places that take it, USDC to the cent and the figure against the reference price', () => {
    const html = read();
    expect(count(html, '<table data-testid="exit-places"')).toBe(2);
    for (const h of ['Place', 'USDC out', 'vs reference price']) expect(html).toContain(`>${h}</th>`);
    // Aero's reported route is marked too shallow at both amounts, so it has no row.
    expect(count(html, 'data-testid="exit-place" ')).toBe(4);
    expect(placeRows(html, 'Aero')).toEqual([]);
    const [poolWallet, poolAbove] = placeRows(html, 'Aerodrome v2 pool');
    const [uniWallet, uniAbove] = placeRows(html, 'Uniswap');
    expect(text(poolWallet)).toContain('$1,793.87');
    expect(text(poolWallet)).toContain('1.36% above');
    expect(text(uniWallet)).toContain('$1,691.68');
    expect(text(uniWallet)).toContain('4.41% under');
    expect(text(poolAbove)).toContain('$916.85');
    expect(text(uniAbove)).toContain('$879.72');
    // The most USDC first, and the worker's place marked, on no other row.
    expect(html.indexOf('data-venue="Aerodrome v2 pool"')).toBeLessThan(html.indexOf('data-venue="Uniswap"'));
    expect(count(html, 'data-testid="exit-returns-more"')).toBe(2);
    for (const u of [uniWallet, uniAbove]) expect(u).not.toContain('returns more');
    // No six-decimal figure and no price per NOCK is open; they are in Details.
    const open = text(openPart(html));
    expect(open).not.toContain('1,793.870971');
    expect(open).not.toContain('per NOCK');
    expect(open).not.toContain(EXIT_QUOTES_BLOCK_66880123.sizes[0].comparison);
  });

  it('routes too shallow for the amount fold into one line, each route and its reason inside, and "drained" is never said', () => {
    const html = read();
    const folds = foldLines(html);
    expect(folds).toContain('5 routes too shallow for this amount · 1 route not quoted');
    expect(folds).toContain('5 routes too shallow for this amount (each: the price for this amount is more than 50% under the reference price)');
    expect(count(html, 'data-testid="exit-set-aside"')).toBe(2);
    // Inside: every route, with the worker's reason in the card's words.
    expect(count(html, 'data-route-state="shallow"')).toBe(10);
    expect(count(html, 'data-route-state="not_quoted"')).toBe(1);
    const t = text(html);
    expect(t).toContain('Aero: too shallow for this amount; it has no row above');
    expect(t).toContain('NOCK → USDC [aero-basic-direct]: $452.04 · the price for this amount is more than 50% under the reference price');
    expect(t).toContain('NOCK → WETH → USDC [aero-cl50-weth]: $295.45 · the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give');
    expect(t).toContain('NOCK → WETH → USDC [uniswap-v3-weth]: not quoted · a pool on this route ran out of liquidity before the whole amount was swapped');
    // The fold is closed, and the word is gone from every state's text.
    expect(text(openPart(html))).not.toContain('aero-basic-direct');
    for (const h of [read(), read({ nowMs: STALE }), read({ compact: true }), partial(), partial({ compact: true })]) {
      expect(text(h)).not.toMatch(/drained/i);
    }
    // Every reason the worker sent says it, so the card is the one that drops it.
    expect(JSON.stringify(EXIT_QUOTES_BLOCK_66880123)).toContain('drained: the price for this amount');
  });

  it('what this sale would do: what would remain against the floor, and the cost coverage, in two lines', () => {
    const html = read();
    const open = text(openPart(html));
    expect(open).toContain('WHAT THIS SALE WOULD DO');
    expect(open).toContain('8,185 NOCK would remain (in 3 positions, not in this sale), below your 100,000 NOCK floor.');
    expect(open).toContain(EXIT_PREVIEW_BLOCK.basis.text);
    expect(html).toMatch(/<div data-testid="exit-remain"[^>]*>8,185 NOCK would remain/);
    // The worker's figures, as sent.
    expect(EXIT_PREVIEW_BLOCK.floor.nock_after_wallet_sale).toBe('8185');
    expect(EXIT_PREVIEW_BLOCK.floor.target_nock).toBe('100000');
    // The other amount is sized to keep the floor, and says so in its fold.
    expect(text(html)).toContain('This amount leaves the total at or above your 100,000 NOCK floor.');
  });

  it('the other amount is one fold, not a second list', () => {
    const html = read();
    expect(count(html, 'data-testid="exit-other-size"')).toBe(1);
    expect(foldLines(html)).toContain('Other amount: only the 95,449 NOCK above your floor');
    const open = openPart(html);
    expect(count(open, '<table data-testid="exit-places"')).toBe(1);
    expect(open).toContain('data-size="wallet"');
    expect(open).not.toContain('data-size="above_floor"');
  });

  it('details fold away: routes and hops, the reference price, the worker\'s sentences, supply, depth, rank and the caveat', () => {
    const html = read();
    const t = text(html);
    const open = text(openPart(html));
    const folded = [
      'Reference price (the mid): $0.00945088 per NOCK on the Uniswap v4 USDC/NOCK 3% pool (the price source).',
      'Wallet NOCK at that block: 187,264.2333.',
      'Amounts taken from the snapshot of 2026-12-06 13:48:27 UTC.',
      EXIT_QUOTES_BLOCK_66880123.sizes[0].comparison,
      EXIT_QUOTES_BLOCK_66880123.sizes[1].comparison,
      'Route: NOCK → USDC [aerodrome-v2-direct]',
      'Aerodrome v2 volatile · fee 0.3% · 0x85f1aa3a…d626',
      'Uniswap v4 · fee 1.5% · 0x42e0452e…0033',
      '$0.00957936 per NOCK',
      'Also read: NOCK → USDC [uniswap-v4-direct-150]: 1,687.028455 USDC',
      "Supply: the wallet's NOCK is 0.01172% of 1,597,440,086.0289 NOCK on Base.",
      "holds 33,297,567.2515 NOCK and 321,722.94 USDC; the wallet's NOCK is 0.56% of its NOCK reserve.",
      'Holder rank: not read (no keyless source of the NOCK holder list on Base answered on 2026-12-06; rank is not shown).',
      EXIT_QUOTES_BLOCK_66880123.caveat,
      EXIT_PREVIEW_BLOCK.statement,
      `Floor: ${EXIT_PREVIEW_BLOCK.floor.text}`,
    ];
    for (const line of folded) {
      expect(t, line).toContain(line);
      expect(open, line).not.toContain(line);
    }
    expect(t).toContain('it is not advice to sell');
    // One balance, one figure.
    expect(t).not.toContain('187,264.2332 ');
    expect(t).not.toContain('187,264.2332.');
  });

  it('the age shown is the one the worker stated, whatever the device\'s clock says', () => {
    // Served 14 minutes old to a phone whose clock is an hour behind the block.
    const behind = QUOTED - 3_600_000;
    const old = read({ quotes: { ...EXIT_QUOTES_BLOCK_66880123, age_seconds: 840 }, receivedAtMs: behind, nowMs: behind });
    expect(old).toContain('data-stale="true"');
    expect(text(old)).toContain('read 14 minutes ago; the swap links are withheld from a read this old');
    expect(old).not.toContain('exit-swap-link');
    expect(old).not.toContain('Amount to enter');
    // Served 30 s old to a phone whose clock is a day ahead: the links stay.
    const ahead = QUOTED + 86_400_000;
    const fresh = read({ quotes: { ...EXIT_QUOTES_BLOCK_66880123, age_seconds: 30 }, receivedAtMs: ahead, nowMs: ahead + 5_000 });
    expect(fresh).toContain('data-stale="false"');
    expect(text(fresh)).toContain('· read 35 seconds ago');
    expect(count(fresh, 'data-testid="exit-swap-link"')).toBe(2);
    // And it ages on screen: ten minutes after it arrived 30 s old, the links go.
    const later = read({ quotes: { ...EXIT_QUOTES_BLOCK_66880123, age_seconds: 30 }, receivedAtMs: ahead, nowMs: ahead + 571_000 });
    expect(count(later, 'data-testid="exit-swap-link"')).toBe(0);
    // With no age from the worker and a device clock behind the block, the read is not called fresh.
    const unknown = read({ nowMs: QUOTED - 30_000 });
    expect(unknown).toContain('data-stale="true"');
    expect(text(unknown)).toContain("its time is later than this device's clock, so its age is not known; the swap links are withheld");
    expect(unknown).not.toContain('exit-swap-link');
    expect(count(unknown, `title="${"Swap page: withheld (the read&#x27;s time is later than this device&#x27;s clock, so its age is not known)."}"`)).toBe(2);
  });

  it('stale: after ten minutes the read says its age, every swap link is withheld, and the figures stay', () => {
    const html = read({ nowMs: STALE, signedIn: true, onRead: () => {} });
    const t = text(html);
    expect(html).toContain('data-testid="exit-quotes" data-status="ok" data-stale="true"');
    expect(text(openPart(html))).toContain('block 66,880,123 · 2026-12-06 14:13:20 UTC · read 14 minutes ago; the swap links are withheld from a read this old');
    expect(html).not.toContain('exit-swap-link');
    expect(hrefs(html)).toEqual([]);
    expect(count(html, '>swap page withheld</span>')).toBe(2);
    expect(count(html, 'title="Swap page: withheld (the read is more than 10 minutes old)."')).toBe(2);
    expect(html).not.toContain('Amount to enter');
    // The headline, the figures and the button to read again stay.
    expect(t).toContain("Selling the wallet's 187,264.2333 NOCK: Aerodrome v2 pool returns $1,793.87, $102.19 more than the next place (Uniswap, $1,691.68).");
    expect(html).toContain('READ EXIT QUOTES');
    // The pool's reason for having no swap page stays: it is not about the read's age.
    expect(count(html, 'data-testid="exit-swap-note"')).toBe(2);
    expect(count(t, `Aerodrome v2 pool: ${POOL_NOTE}`)).toBe(2);
    for (const pool of placeRows(html, 'Aerodrome v2 pool')) expect(pool).not.toContain('withheld');
    // One second inside ten minutes the links are still there.
    expect(count(read({ nowMs: QUOTED + 600_000 }), 'data-testid="exit-swap-link"')).toBe(2);
    expect(count(read({ nowMs: QUOTED + 601_000 }), 'data-testid="exit-swap-link"')).toBe(0);
  });

  it('a place with a swap page links it, with the amount to enter once under the table; the pool has none and says why', () => {
    const html = read();
    expect(count(html, 'data-testid="exit-swap-link"')).toBe(2);
    expect(count(html, '<a data-testid="exit-swap-link" href="https://app.uniswap.org/swap" target="_blank" rel="noreferrer" aria-label="OPEN UNISWAP SWAP PAGE"')).toBe(2);
    expect(count(text(html), 'swap page on app.uniswap.org ↗')).toBe(2);
    expect(html).toMatch(/<strong data-testid="exit-amount"[^>]*>Amount to enter: 187264\.2332922150918107 NOCK<\/strong>/);
    expect(html).toMatch(/<strong data-testid="exit-amount"[^>]*>Amount to enter: 95449 NOCK<\/strong>/);
    expect(count(html, 'Nothing is prefilled')).toBe(2);
    // The pool: no link on its row, and the worker's reason under the table, at both amounts.
    for (const pool of placeRows(html, 'Aerodrome v2 pool')) {
      expect(pool).not.toContain('<a ');
      expect(text(pool)).toContain('no swap page (why: below)');
    }
    expect(count(html, 'data-testid="exit-no-link"')).toBe(2);
    expect(count(text(html), `Aerodrome v2 pool: ${POOL_NOTE}`)).toBe(2);
    expect(text(openPart(html))).toContain(`Aerodrome v2 pool: ${POOL_NOTE}`);
    expect(html).not.toContain('OPEN AERODROME');
    // No query string or fragment on any link of the card.
    for (const h of hrefs(html)) expect(h).not.toMatch(/[?#]/);
    expect(hrefs(html)).toEqual(['https://app.uniswap.org/swap', 'https://app.uniswap.org/swap']);
  });

  it('a place the worker marks too shallow keeps its link out of the table; a quoted Aero row links app.aero.xyz', () => {
    // The worker's partial answer did not mark Aero (no mid), so Aero has a row there.
    const html = partial();
    expect(count(html, 'href="https://app.aero.xyz/swap"')).toBe(2);
    const [aeroWallet, aeroAbove] = placeRows(html, 'Aero');
    expect(text(aeroWallet)).toContain('$452.04');
    expect(text(aeroAbove)).toContain('$364.25');
    for (const aero of [aeroWallet, aeroAbove]) expect(text(aero)).toContain('swap page on app.aero.xyz ↗');
    // In the full read Aero is marked at both amounts: no row, so no Aero link.
    expect(read()).not.toContain('href="https://app.aero.xyz');
  });

  it('every link of the card is https on app.aero.xyz or app.uniswap.org', () => {
    for (const html of [view(), read(), read({ nowMs: STALE }), read({ compact: true }), partial()]) {
      for (const h of hrefs(html)) expect(['app.aero.xyz', 'app.uniswap.org']).toContain(new URL(h).hostname);
      for (const h of hrefs(html)) expect(new URL(h).protocol).toBe('https:');
      expect(html).not.toContain('aerodrome.finance');
    }
  });

  it('a swap link outside the two known pages is not drawn', () => {
    for (const swap_url of ['https://example.com/swap', 'http://app.uniswap.org/swap', 'https://app.uniswap.org/swap?amount=187264', 'javascript:alert(1)']) {
      const html = read({ quotes: withVenue('Uniswap', { swap_url }) });
      expect(count(html, 'data-testid="exit-swap-link"'), swap_url).toBe(0);
      expect(hrefs(html), swap_url).toEqual([]);
      expect(count(html, 'Uniswap: No swap page is linked for this place.'), swap_url).toBe(2);
    }
    // A link sent for the pool that is not one of the two pages is not drawn either,
    // and a link sent for it that is one of them would be: the worker decides, and it sends none.
    const forged = read({ quotes: withVenue('Aerodrome v2 pool', { swap_url: 'https://aerodrome.finance/swap' }) });
    expect(count(forged, 'data-testid="exit-swap-link"')).toBe(2);
    expect(forged).not.toContain('aerodrome.finance');
  });

  it('a place that could not be quoted has no row; it is named in the fold with its reason', () => {
    // The worker's own partial answer: the v2 pool's quote was answered HTTP 429.
    const html = partial();
    expect(html).toContain('data-testid="exit-quotes" data-status="partial"');
    expect(placeRows(html, 'Aerodrome v2 pool')).toEqual([]);
    expect(foldLines(html)).toContain(
      'Aerodrome v2 pool: not quoted · 4 routes too shallow for this amount (each: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give) · 2 routes not quoted',
    );
    const t = text(html);
    expect(t).toContain('Aerodrome v2 pool: not quoted: its one route could not be quoted: the RPC answered HTTP 429');
    expect(t).toContain('NOCK → USDC [aerodrome-v2-direct]: not quoted · the RPC answered HTTP 429');
    // The headline names the place the worker named, against the next one.
    expect(t).toContain("Selling the wallet's 187,264.2333 NOCK: Uniswap returns $1,691.68, $1,239.65 more than the next place (Aero, $452.04).");
    expect(count(html, 'data-testid="exit-returns-more"')).toBe(2);
  });

  it('a partial read says so under the headline; what was not read is in Details in the worker\'s words', () => {
    const html = partial();
    const t = text(html);
    expect(text(openPart(html))).toContain('Partial read: not everything could be read; what was not is said under Details.');
    expect(html).toMatch(/<div data-testid="exit-status"[^>]*>Quotes: partial\. /);
    expect(t).toContain(`Quotes: partial. ${EXIT_QUOTES_PARTIAL_BLOCK_66880123.detail}`);
    expect(t).toContain('Reference price (the mid): not read, so no figure is given against it.');
    // Each quoted place says the reference price was not read, where its figure would be.
    expect(count(html, '>not read</td>')).toBe(4);
    expect(t).not.toMatch(/% (under|above)/);
    expect(t).toContain('Aero basic volatile · fee not read · 0x770fe8fc…9e0a');
    // No supply and no reserves were read, so neither line is drawn; the rank line and the caveat are.
    expect(t).not.toContain('Supply:');
    expect(t).not.toContain('Depth:');
    expect(t).toContain('Holder rank: not read');
    expect(t).toContain(EXIT_QUOTES_PARTIAL_BLOCK_66880123.caveat);
  });
});

describe('ExitCard: on a phone', () => {
  it('compact, after a read: the headline, its block and the button are open; everything else is behind one fold', () => {
    const html = read({ compact: true, signedIn: true, onRead: () => {} });
    const open = openPart(html);
    expect(text(open)).toContain("Selling the wallet's 187,264.2333 NOCK: Aerodrome v2 pool returns $1,793.87, $102.19 more than the next place (Uniswap, $1,691.68).");
    expect(text(open)).toContain('read 4 minutes ago');
    expect(open).toContain('data-testid="exit-read-button"');
    for (const folded of ['<table', 'exit-swap-link', 'WHAT THIS SALE WOULD DO', 'too shallow', 'Other amount', EXIT_QUOTES_BLOCK_66880123.caveat]) {
      expect(open, folded).not.toContain(folded);
    }
    expect(foldLines(html)[0]).toBe('The places, what the sale would do, the other amount, details');
    expect(count(html, 'data-testid="exit-more"')).toBe(1);
    // Everything is still there, behind the fold.
    expect(count(html, '<table data-testid="exit-places"')).toBe(2);
    expect(count(html, 'data-testid="exit-swap-link"')).toBe(2);
  });

  it('compact, before a read: the question and the button, and one fold', () => {
    const html = view({ compact: true, signedIn: true, onRead: () => {} });
    const open = text(openPart(html));
    expect(open).toContain("If the wallet's 187,264.2333 NOCK were sold now");
    expect(open).toContain('READ EXIT QUOTES');
    expect(open).not.toContain('Floor:');
    expect(foldLines(html)).toEqual(['Details: where the NOCK is, the routes, the reference price, the caveat']);
  });
});

describe('ExitCard: what it never is', () => {
  const states = () => [
    view(),
    view({ signedIn: true, onRead: () => {} }),
    view({ quotes: EXIT_QUOTES_NOT_READ }),
    read(),
    read({ signedIn: true, onRead: () => {}, busy: true }),
    read({ nowMs: STALE }),
    read({ compact: true }),
    partial(),
    partial({ compact: true, nowMs: STALE }),
    read({ quotes: { ...EXIT_QUOTES_BLOCK_66880123, age_seconds: 900 }, receivedAtMs: FRESH }),
    read({ nowMs: QUOTED - 30_000 }),
    view({ preview: { ...EXIT_PREVIEW_BLOCK, status: 'no_wallet_nock', wallet_nock: '0', sizes: [] } }),
    view({ preview: { ...EXIT_PREVIEW_BLOCK, status: 'wallet_nock_unknown', wallet_nock: null, sizes: [] }, signedIn: true, onRead: () => {} }),
    view({ latestError: 'HTTP 500', message: 'The worker did not answer, so nothing was read: Failed to fetch' }),
  ];

  it('has no field, no selector, no slider and no form in any state', () => {
    for (const html of states()) {
      expect(html).not.toMatch(NO_INPUT);
      expect(html).not.toMatch(/type="range"|contenteditable|<option|<datalist/);
    }
  });

  it('no text of the card is a call: no recommend, should, best, must or "sell now"', () => {
    for (const html of states()) {
      expect(text(html)).not.toMatch(CALL_WORDS);
      expect(text(html)).not.toMatch(IMPERATIVE);
    }
    const source = readFileSync(new URL('./ExitCard.tsx', import.meta.url), 'utf8');
    expect(source).not.toMatch(CALL_WORDS);
  });

  it('prints no gain or loss, no minimum-out, no tolerance and no rank figure', () => {
    for (const html of states()) {
      const t = text(html);
      expect(t).not.toMatch(/\b(gain|loss|profit|minimum.out|min\.? out|slippage|tolerance|buy.?back|re.?entry)\b/i);
      expect(t).not.toMatch(/rank (is|of|about|around|#)\s*\d/i);
      // Proceeds are never set against the recorded cost.
      expect(t).not.toMatch(/\$1,525\.05[^.]*USDC out/);
    }
  });

  it('wears neutral colours: no red, no green and no bright amber call styling', () => {
    for (const html of states()) {
      for (const colour of ['#10b981', '#065f46', '#ef4444', '#f85149', '#dc2626', '#da3633', '#fbbf24', '#f59e0b']) expect(html, colour).not.toContain(colour);
    }
    // Drained and failed rows are a muted amber, as on other cards.
    expect(read()).toContain('#d29922');
    expect(view()).not.toContain('#d29922');
  });

  it('on a phone every row wraps and long text breaks, so nothing leaks out', () => {
    const html = read({ compact: true });
    expect(html).toContain('overflow-wrap:anywhere');
    expect(html).toContain('min-width:0');
    expect(html).toContain('flex-wrap:wrap');
    expect(html).toContain('table-layout:fixed');
    expect(html).toMatch(/<a data-testid="exit-swap-link"[^>]*overflow-wrap:anywhere/);
  });
});

describe('ExitCard: its place on the page', () => {
  it('"exit" is a card the page knows, and its anchor is placed exactly once', () => {
    expect(EVENT_CARDS as readonly string[]).toContain('exit');
    const app = readFileSync(new URL('../App.tsx', import.meta.url), 'utf8');
    expect(count(app, '<EventAnchors events={pageEvents} card="exit" />')).toBe(1);
    // In the tracked-positions section, right after the bet's quiet line, anchor first.
    const bet = app.indexOf('<BetQuietLine bet={bet}');
    const anchor = app.indexOf('<EventAnchors events={pageEvents} card="exit" />');
    const line = app.indexOf('<ExitQuietLine data={rawData} syncStatus={freshness.syncStatus} />');
    expect(bet).toBeGreaterThan(app.indexOf('<LaddersCard data={rawData} />'));
    expect(anchor).toBeGreaterThan(bet);
    expect(line).toBeGreaterThan(anchor);
    expect(line).toBeLessThan(app.indexOf('Storyboard Canvas'));
    expect(count(app, '<ExitQuietLine')).toBe(1);
    // Never at the top of the page.
    expect(line).toBeGreaterThan(app.indexOf('TACTICAL SHOT ADVICE'));
    const phone = readFileSync(new URL('./LitePhoneCards.tsx', import.meta.url), 'utf8');
    expect(count(phone, '<ExitQuietLine data={snapshot.data}')).toBe(1);
    expect(phone.indexOf('<ExitQuietLine')).toBeGreaterThan(phone.indexOf('DIRECTIVE</div>'));
    expect(phone.indexOf('<ExitQuietLine')).toBeGreaterThan(phone.indexOf('data-testid="ladder-lite-section"'));
  });

  it("the worker's quiet event lands on the card and is never drawn at the top", () => {
    expect(stripRenders(EXIT_EVENT)).toBe(false);
    expect(renderToStaticMarkup(<EventAnchors events={[EXIT_EVENT]} card="exit" />)).toBe('<span id="event-exit-preview-nock" data-event-anchor="exit_preview"></span>');
    expect(anchorId(EXIT_EVENT)).toBe('event-exit-preview-nock');
    const data = { derived_metrics: { events: [EXIT_EVENT], exit_preview: EXIT_PREVIEW_BLOCK } };
    expect(renderToStaticMarkup(<TopOfPageEvents data={data} syncStatus="fresh" />)).toBe('');
    expect(renderToStaticMarkup(<TopOfPageLiteEvents data={data} syncStatus="fresh" />)).toBe('');
    // Exactly one card holds its anchor on the dashboard, and the phone's anchors hold it too.
    const page = EVENT_CARDS.map((c) => renderToStaticMarkup(<EventAnchors events={[EXIT_EVENT]} card={c} />)).join('');
    expect(count(page, 'id="event-exit-preview-nock"')).toBe(1);
    expect(count(renderToStaticMarkup(<EventAnchors events={[EXIT_EVENT]} />), 'id="event-exit-preview-nock"')).toBe(1);
  });

  it('the card alone is the same card inside the folded line', () => {
    const card = renderToStaticMarkup(<ExitCardView preview={EXIT_PREVIEW_BLOCK} quotes={EXIT_QUOTES_BLOCK_66880123} nowMs={FRESH} signedIn={false} />);
    expect(card).toMatch(/^<section data-testid="exit-card" data-status="ok"/);
    expect(read()).toContain(card);
  });
});
