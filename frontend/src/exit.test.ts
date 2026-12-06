/**
 * The exit preview's wording and guards (snapshot 2.16.0), on the worker's own payloads:
 * the snapshot block built from the live snapshot of 2026-12-06 and one read recorded at
 * Base block 66880123. Where the worker's MCP text golden is present, each line the
 * dashboard words is checked to be the line the worker prints.
 */
import { existsSync, readFileSync } from 'node:fs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { api } from './api/client';
import {
  EXIT_FIXTURE_BLOCK,
  EXIT_FIXTURE_QUOTED_AT,
  EXIT_PREVIEW_BLOCK,
  EXIT_PREVIEW_EVENT,
  EXIT_QUOTES_BLOCK_66880123,
  EXIT_QUOTES_NOT_READ,
  EXIT_QUOTES_PARTIAL_BLOCK_66880123,
} from './exit.fixture';
import {
  EXIT_COOLDOWN_NOTE,
  EXIT_EARLIER_READ_SHOWN,
  EXIT_LINK_WITHHELD,
  EXIT_LINK_WITHHELD_CLOCK,
  EXIT_LINK_WITHHELD_NO_TIME,
  EXIT_NO_SWAP_PAGE,
  EXIT_NO_SWAP_PAGE_NO_NOTE,
  EXIT_READ_LABEL,
  EXIT_READ_NOTE,
  EXIT_SIGN_IN_LINE,
  EXIT_STALE_SECONDS,
  EXIT_VIEW_START,
  EXIT_WALLET_NOCK_UNKNOWN,
  createExitController,
  cutDecimals,
  drainedNote,
  exitAge,
  exitAgeSeconds,
  exitAgeWords,
  exitAmountToEnter,
  exitAmountsLine,
  exitDepthLine,
  exitHolderRankLine,
  exitHopLine,
  exitIsStale,
  exitLatestErrorText,
  exitLockedHeader,
  exitLockedLine,
  exitMidLine,
  exitNoReadLine,
  exitPageLabel,
  exitPageUrl,
  exitPreviewOf,
  exitQuietLine,
  exitQuotesAfterTap,
  exitQuotesOf,
  exitQuotesRead,
  exitReadLine,
  exitRouteLine,
  exitSignedIn,
  exitSizeHeading,
  exitSnapshotLine,
  exitStaleNote,
  exitStatusLine,
  exitSupplyLine,
  exitSwapUrl,
  exitVenueRow,
  exitWalletAtBlockLine,
  exitWalletLine,
  exitWalletUnknown,
  exitWithheldLine,
  grouped,
  nockWords,
  readExitQuotes,
  roundDecimals,
  vsMidWords,
  exitAboveFloorLine,
  exitHeadline,
  exitQuestion,
  exitReferenceLine,
  exitRemainLine,
  exitSetAsideSummary,
  exitSizeView,
  shallowReason,
  usdCents,
  vsReferenceWords,
  type ExitViewState,
} from './exit';
import type { ExitPreview, ExitQuoteSize, ExitQuotes } from './types/snapshot';

const testdata = (name: string) => new URL(`../../ingestion-worker/testdata/exit/${name}`, import.meta.url);
const QUOTED = Date.parse(EXIT_FIXTURE_QUOTED_AT);
const WALLET = EXIT_QUOTES_BLOCK_66880123.sizes[0];
const ABOVE = EXIT_QUOTES_BLOCK_66880123.sizes[1];
const PARTIAL_WALLET = EXIT_QUOTES_PARTIAL_BLOCK_66880123.sizes[0];
const POOL = 'Aerodrome v2 pool';
const venue = (size: ExitQuoteSize, name: string) => size.venues.find((v) => v.venue === name)!;
/** The body the worker serves for the held read: the same read with its age stated. */
const served = (age_seconds: number, over: Partial<ExitQuotes> = {}): ExitQuotes => ({ ...EXIT_QUOTES_BLOCK_66880123, age_seconds, ...over });
/** The worker's block for a snapshot whose wallet NOCK is not a plain number (tests_exit.rs pins the words). */
const UNKNOWN_WALLET: ExitPreview = {
  ...EXIT_PREVIEW_BLOCK,
  status: 'wallet_nock_unknown',
  wallet_nock: null,
  sizes: [],
  floor: {
    ...EXIT_PREVIEW_BLOCK.floor,
    nock_after_wallet_sale: null,
    text: `Your floor is 100,000 NOCK and you hold 195,449 NOCK, 95,449 above it. ${EXIT_WALLET_NOCK_UNKNOWN} While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push.`,
  },
};
/** The words this feature never says to the operator. */
const CALL_WORDS = /\b(recommend\w*|should|best|must)\b|sell now/i;

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('exit fixtures', () => {
  it('are the files the worker pins', () => {
    if (!existsSync(testdata('exit_preview_block.json'))) return;
    const read = (name: string) => JSON.parse(readFileSync(testdata(name), 'utf8'));
    expect(EXIT_PREVIEW_BLOCK).toEqual(read('exit_preview_block.json'));
    expect(EXIT_PREVIEW_EVENT).toEqual(read('exit_preview_event.json'));
    expect(EXIT_QUOTES_BLOCK_66880123).toEqual(read('exit_quotes_payload_block_66880123.json'));
    expect(EXIT_QUOTES_PARTIAL_BLOCK_66880123).toEqual(read('exit_quotes_partial_block_66880123.json'));
    expect(EXIT_QUOTES_NOT_READ).toEqual(read('exit_quotes_not_read.json'));
    expect(EXIT_QUOTES_BLOCK_66880123.block_number).toBe(EXIT_FIXTURE_BLOCK);
    expect(EXIT_QUOTES_BLOCK_66880123.quoted_at).toBe(EXIT_FIXTURE_QUOTED_AT);
  });

  it('are the worker\'s three places, and its partial read is of the same block', () => {
    for (const size of [...EXIT_QUOTES_BLOCK_66880123.sizes, ...EXIT_QUOTES_PARTIAL_BLOCK_66880123.sizes]) {
      expect(size.venues.map((v) => v.venue)).toEqual(['Aero', 'Uniswap', POOL]);
    }
    expect(EXIT_QUOTES_PARTIAL_BLOCK_66880123.status).toBe('partial');
    expect(EXIT_QUOTES_PARTIAL_BLOCK_66880123.block_number).toBe(EXIT_FIXTURE_BLOCK);
    // As the worker holds them: the age is stated when a body is served.
    expect(EXIT_QUOTES_BLOCK_66880123.age_seconds).toBeNull();
    expect(EXIT_QUOTES_NOT_READ.age_seconds).toBeNull();
  });
});

describe('exit preview: the snapshot block', () => {
  it('is read from a snapshot, and nothing from one without it', () => {
    expect(exitPreviewOf({ derived_metrics: { exit_preview: EXIT_PREVIEW_BLOCK } })).toBe(EXIT_PREVIEW_BLOCK);
    expect(exitPreviewOf({ derived_metrics: {} })).toBeNull();
    expect(exitPreviewOf({ derived_metrics: { exit_preview: null } })).toBeNull();
    expect(exitPreviewOf({ derived_metrics: { exit_preview: { status: 'ok' } } })).toBeNull();
    expect(exitPreviewOf(null)).toBeNull();
    // The block of a snapshot whose wallet NOCK is not a plain number is still the block.
    expect(exitPreviewOf({ derived_metrics: { exit_preview: UNKNOWN_WALLET } })).toBe(UNKNOWN_WALLET);
    // A block that says "ok" with no wallet figure is not one the card can draw.
    expect(exitPreviewOf({ derived_metrics: { exit_preview: { ...EXIT_PREVIEW_BLOCK, wallet_nock: null } } })).toBeNull();
    expect(exitPreviewOf({ derived_metrics: { exit_preview: { ...EXIT_PREVIEW_BLOCK, wallet_nock: 187264 } } })).toBeNull();
  });

  it('groups digits, and cuts the USDC reserve without rounding', () => {
    expect(grouped('187264.2333')).toBe('187,264.2333');
    expect(grouped('-91815.2')).toBe('-91,815.2');
    expect(grouped('95449')).toBe('95,449');
    expect(grouped('n/a')).toBe('n/a');
    expect(cutDecimals('187264.2332922150918107', 4)).toBe('187264.2332');
    expect(cutDecimals('95449.0000', 4)).toBe('95449');
    expect(cutDecimals('321722.947058', 2)).toBe('321722.94');
  });

  it('words NOCK rounded half up to four decimals, as the snapshot and the worker do', () => {
    // The exact balance at the block and the snapshot's figure for it read the same.
    expect(nockWords('187264.2332922150918107')).toBe('187,264.2333');
    expect(nockWords(EXIT_PREVIEW_BLOCK.wallet_nock)).toBe('187,264.2333');
    expect(nockWords(EXIT_QUOTES_BLOCK_66880123.wallet_nock_at_block)).toBe(nockWords(EXIT_PREVIEW_BLOCK.wallet_nock));
    expect(nockWords(null)).toBe('n/a');
    // The worker's own cases (exit_text.rs round_decimals), digit by digit and never through a float.
    expect(roundDecimals('187264.2332922150918107', 4)).toBe('187264.2333');
    expect(roundDecimals('187264.23324', 4)).toBe('187264.2332');
    expect(roundDecimals('187264.23325', 4)).toBe('187264.2333');
    expect(roundDecimals('95449.0000', 4)).toBe('95449');
    expect(roundDecimals('95449', 4)).toBe('95449');
    expect(roundDecimals('999.99996', 4)).toBe('1000');
    expect(roundDecimals('0.99995', 4)).toBe('1');
    expect(roundDecimals('3660.201785', 4)).toBe('3660.2018');
    expect(roundDecimals('1597440086.02886962890625', 4)).toBe('1597440086.0289');
    expect(roundDecimals('33297567.2515376574089942', 4)).toBe('33297567.2515');
    expect(roundDecimals('-0.00004', 4)).toBe('0');
    expect(roundDecimals('-1.23456', 4)).toBe('-1.2346');
    expect(roundDecimals('0007.5', 0)).toBe('8');
    expect(roundDecimals('12345678901234567890.123456', 4)).toBe('12345678901234567890.1235');
    expect(roundDecimals('n/a', 4)).toBe('n/a');
    expect(roundDecimals('1.87e5', 4)).toBe('1.87e5');
  });

  it('the folded line is a measurement and says nothing is read until asked', () => {
    expect(exitQuietLine(EXIT_PREVIEW_BLOCK)).toBe('Exit preview: 187,264.2333 NOCK in the wallet · nothing is read until you ask');
    expect(exitQuietLine({ ...EXIT_PREVIEW_BLOCK, status: 'no_wallet_nock', wallet_nock: '0', sizes: [] })).toBe(
      'Exit preview: no NOCK in the wallet · there is nothing to quote',
    );
  });

  it('a wallet amount the snapshot does not state is said to be not stated, never "no NOCK"', () => {
    expect(exitWalletUnknown(UNKNOWN_WALLET)).toBe(true);
    expect(exitWalletUnknown(EXIT_PREVIEW_BLOCK)).toBe(false);
    expect(exitWalletUnknown({ status: 'no_wallet_nock', wallet_nock: '0' })).toBe(false);
    expect(exitQuietLine(UNKNOWN_WALLET)).toBe("Exit preview: the wallet's NOCK is not stated in this snapshot · there is nothing to quote");
    expect(exitWalletLine(UNKNOWN_WALLET)).toBe(
      "In the wallet: not stated. The wallet's NOCK is not a plain number in this snapshot, so what one swap could sell is not stated. 195,449 NOCK held in total.",
    );
    expect(exitAmountsLine(UNKNOWN_WALLET)).toBe("Amounts a read would quote: none (the wallet's NOCK is not known from this snapshot).");
    expect(exitNoReadLine(UNKNOWN_WALLET)).toBe("The wallet's NOCK is not known from this snapshot, so there is no amount to quote and no quotes to read.");
    expect(exitNoReadLine({ status: 'no_wallet_nock', wallet_nock: '0' })).toBe('The wallet holds no NOCK, so there is nothing one swap could sell and no quotes to read.');
    expect(exitNoReadLine(EXIT_PREVIEW_BLOCK)).toBeNull();
    for (const line of [exitQuietLine(UNKNOWN_WALLET), exitWalletLine(UNKNOWN_WALLET), exitAmountsLine(UNKNOWN_WALLET), exitNoReadLine(UNKNOWN_WALLET)!]) {
      expect(line).not.toMatch(/no NOCK|holds no/);
      expect(line).not.toContain('n/a');
    }
  });

  it('where the NOCK is, and what is not in the wallet', () => {
    expect(exitWalletLine(EXIT_PREVIEW_BLOCK)).toBe('In the wallet: 187,264.2333 NOCK of 195,449 NOCK held. One swap sells only what is in the wallet.');
    expect(exitLockedHeader(EXIT_PREVIEW_BLOCK)).toBe("Not in the wallet (3 positions; NOCK in a position is not swappable until it is withdrawn in its venue's app):");
    expect(EXIT_PREVIEW_BLOCK.locked.map(exitLockedLine)).toEqual([
      'WETH/NOCK bet #6543553 (Aero CL): 631.6231 NOCK with WETH, staked in a gauge',
      'WETH/NOCK bet #6556250 (Aero CL): 3,893.3551 NOCK with WETH, staked in a gauge',
      'WETH/NOCK bet #6565296 (Aero CL): 3,660.2018 NOCK with WETH, staked in a gauge',
    ]);
    expect(exitLockedLine({ ...EXIT_PREVIEW_BLOCK.locked[0], staked_in_gauge: false })).toBe('WETH/NOCK bet #6543553 (Aero CL): 631.6231 NOCK with WETH');
    expect(exitLockedHeader({ ...EXIT_PREVIEW_BLOCK, locked: [] })).toBe('Not in the wallet: no tracked position holds NOCK.');
    expect(exitLockedHeader({ ...EXIT_PREVIEW_BLOCK, locked: [EXIT_PREVIEW_BLOCK.locked[0]] })).toContain('(1 position;');
  });

  it('a position page link is https on a known app, or none; the staked Aero bets have none', () => {
    // The worker sends no page for an Aero position: the only page known for one is the
    // pool's deposit page, which starts a new position.
    for (const l of EXIT_PREVIEW_BLOCK.locked) expect(l.page_url).toBeNull();
    expect(JSON.stringify(EXIT_PREVIEW_BLOCK)).not.toContain('/deposit');
    const url = 'https://app.uniswap.org/positions/v4/base/2260170';
    expect(exitPageUrl(url)).toBe(url);
    expect(exitPageLabel(url)).toBe('open its page on app.uniswap.org ↗');
    expect(exitPageUrl(null)).toBeNull();
    expect(exitPageUrl('http://app.aero.xyz/deposit/1')).toBeNull();
    expect(exitPageUrl('https://aerodrome.finance/deposit/1')).toBeNull();
    expect(exitPageUrl('javascript:alert(1)')).toBeNull();
  });

  it('the amounts a read would quote come from the block, with what each is', () => {
    expect(exitAmountsLine(EXIT_PREVIEW_BLOCK)).toBe("Amounts a read would quote: 187,264.2333 NOCK (the wallet's NOCK); 95,449 NOCK (the NOCK above your floor).");
    expect(exitAmountsLine({ ...EXIT_PREVIEW_BLOCK, sizes: [] })).toBe('Amounts a read would quote: none (the wallet holds no NOCK).');
  });

  it("each line is the worker's own MCP line", () => {
    const golden = testdata('golden_exit_preview_text.json');
    if (!existsSync(golden)) return;
    const text: string = JSON.parse(readFileSync(golden, 'utf8')).not_read.text;
    expect(text).toContain(`• ${EXIT_PREVIEW_BLOCK.statement}\n`);
    expect(text).toContain(`• ${exitWalletLine(EXIT_PREVIEW_BLOCK)}\n`);
    expect(text).toContain(`• ${exitLockedHeader(EXIT_PREVIEW_BLOCK)}\n`);
    for (const l of EXIT_PREVIEW_BLOCK.locked) expect(text).toContain(`   – ${exitLockedLine(l)}\n`);
    expect(text).not.toContain('/deposit');
    expect(text).toContain(`• Floor: ${EXIT_PREVIEW_BLOCK.floor.text}\n`);
    expect(text).toContain(`• Cost: ${EXIT_PREVIEW_BLOCK.basis.text}\n`);
    expect(text).toContain(`• ${exitAmountsLine(EXIT_PREVIEW_BLOCK)}\n`);
    expect(text).toContain(`• ${exitStatusLine(EXIT_QUOTES_NOT_READ)}\n`);
  });
});

describe('exit quotes: guards and the age of a read', () => {
  it('a body is quotes only with a status and a list of amounts', () => {
    expect(exitQuotesOf(EXIT_QUOTES_BLOCK_66880123)).toBe(EXIT_QUOTES_BLOCK_66880123);
    expect(exitQuotesOf(EXIT_QUOTES_NOT_READ)).toBe(EXIT_QUOTES_NOT_READ);
    expect(exitQuotesOf({ error: 'NOT_FOUND' })).toBeNull();
    expect(exitQuotesOf(null)).toBeNull();
    expect(exitQuotesOf('<html>')).toBeNull();
    expect(exitQuotesRead(EXIT_QUOTES_BLOCK_66880123)).toBe(true);
    expect(exitQuotesRead(EXIT_QUOTES_NOT_READ)).toBe(false);
    expect(exitQuotesRead(null)).toBe(false);
  });

  it('before any read the status is said in the worker\'s words', () => {
    expect(exitStatusLine(EXIT_QUOTES_NOT_READ)).toBe(`Quotes: not read. ${EXIT_QUOTES_NOT_READ.detail}`);
    expect(exitStatusLine(EXIT_QUOTES_BLOCK_66880123)).toBeNull();
    expect(exitStatusLine({ status: 'unavailable', detail: 'the block header could not be read' })).toBe('Quotes: unavailable. the block header could not be read');
    expect(exitStatusLine({ status: 'partial', detail: null })).toBe('Quotes: partial. Not every place could be quoted.');
  });

  it('the age is the one the worker states, plus the time since the page received it', () => {
    const received = 1_800_000_000_000;
    // Served 4 minutes after the block; looked at 90 s later.
    expect(exitAge(served(240), received + 90_000, received)).toEqual({ seconds: 330, source: 'worker' });
    expect(exitReadLine(served(240), received, received)).toBe('block 66,880,123 · 2026-12-06 14:13:20 UTC · read 4 minutes ago');
    expect(exitReadLine(served(45), received, received)).toBe('block 66,880,123 · 2026-12-06 14:13:20 UTC · read 45 seconds ago');
    expect(exitIsStale(served(240), received + 90_000, received)).toBe(false);
    // Exactly ten minutes is still within; one second more is old.
    expect(exitIsStale(served(600), received, received)).toBe(false);
    expect(exitIsStale(served(240), received + 360_000, received)).toBe(false);
    expect(exitIsStale(served(240), received + 361_000, received)).toBe(true);
    expect(exitIsStale(served(601), received, received)).toBe(true);
  });

  it('a device whose clock is wrong cannot make an old read look new, nor a new one old', () => {
    // The worker served this read 14 minutes after its block. The phone's clock is an
    // hour behind: against the block time alone the read would look like it is from
    // the future, and the links would stay.
    const behind = QUOTED - 3_600_000;
    expect(exitAge(served(840), behind, behind)).toEqual({ seconds: 840, source: 'worker' });
    expect(exitIsStale(served(840), behind, behind)).toBe(true);
    expect(exitReadLine(served(840), behind, behind)).toBe(
      'block 66,880,123 · 2026-12-06 14:13:20 UTC · read 14 minutes ago; the swap links are withheld from a read this old',
    );
    expect(exitVenueRow(venue(WALLET, 'Uniswap'), WALLET, exitIsStale(served(840), behind, behind)).swapUrl).toBeNull();
    // A phone three days ahead does not withhold the links of a read served 45 s old.
    const ahead = QUOTED + 3 * 86_400_000;
    expect(exitIsStale(served(45), ahead, ahead)).toBe(false);
    expect(exitReadLine(served(45), ahead + 10_000, ahead)).toBe('block 66,880,123 · 2026-12-06 14:13:20 UTC · read 55 seconds ago');
    // A clock that jumps backwards after the body arrived never makes the read younger than served.
    expect(exitAgeSeconds(served(500), ahead - 60_000, ahead)).toBe(500);
    // A negative or fractional age from a body is not taken as stated.
    expect(exitAgeSeconds(served(-5), ahead, ahead)).toBe(0);
    expect(exitAgeSeconds(served(59.9), ahead, ahead)).toBe(59);
  });

  it('with no age from the worker the block time is set against the device, and a time from the future is not called fresh', () => {
    // The held read as the fixture has it: age_seconds null.
    expect(exitAge(EXIT_QUOTES_BLOCK_66880123, QUOTED + 5 * 60_000)).toEqual({ seconds: 300, source: 'device' });
    expect(exitReadLine(EXIT_QUOTES_BLOCK_66880123, QUOTED + 5 * 60_000)).toBe('block 66,880,123 · 2026-12-06 14:13:20 UTC · read 5 minutes ago');
    expect(exitIsStale(EXIT_QUOTES_BLOCK_66880123, QUOTED + 5 * 60_000)).toBe(false);
    expect(exitIsStale(EXIT_QUOTES_BLOCK_66880123, QUOTED + EXIT_STALE_SECONDS * 1000)).toBe(false);
    // The worker stated an age but the page did not note when it received the body: the
    // stated age alone would stand still, so the block time is used.
    expect(exitAge(served(240), QUOTED + 5 * 60_000).source).toBe('device');
    // The device's clock is behind the block: its age is not known, so it is old.
    expect(exitAge(EXIT_QUOTES_BLOCK_66880123, QUOTED - 30_000)).toEqual({ seconds: null, source: 'not_comparable' });
    expect(exitAgeSeconds(EXIT_QUOTES_BLOCK_66880123, QUOTED - 30_000)).toBeNull();
    expect(exitIsStale(EXIT_QUOTES_BLOCK_66880123, QUOTED - 30_000)).toBe(true);
    expect(exitReadLine(EXIT_QUOTES_BLOCK_66880123, QUOTED - 30_000)).toBe(
      "block 66,880,123 · 2026-12-06 14:13:20 UTC · its time is later than this device's clock, so its age is not known; the swap links are withheld",
    );
    expect(exitWithheldLine(exitAge(EXIT_QUOTES_BLOCK_66880123, QUOTED - 30_000))).toBe(EXIT_LINK_WITHHELD_CLOCK);
  });

  it('the age is said in seconds, minutes, hours and days, as the worker says it', () => {
    expect(exitAgeWords(0)).toBe('read 0 seconds ago');
    expect(exitAgeWords(1)).toBe('read 1 second ago');
    expect(exitAgeWords(59)).toBe('read 59 seconds ago');
    expect(exitAgeWords(60)).toBe('read 1 minute ago');
    expect(exitAgeWords(850)).toBe('read 14 minutes ago');
    expect(exitAgeWords(7_199)).toBe('read 119 minutes ago');
    expect(exitAgeWords(7_200)).toBe('read 2 hours ago');
    expect(exitAgeWords(93_600)).toBe('read 26 hours ago');
    expect(exitAgeWords(172_799)).toBe('read 47 hours ago');
    expect(exitAgeWords(172_800)).toBe('read 2 days ago');
    expect(exitAgeWords(86_400 * 30)).toBe('read 30 days ago');
    // A read left on screen overnight is not "1440 minutes".
    expect(exitReadLine(served(86_400), 0, 0)).toContain('read 24 hours ago; the swap links are withheld from a read this old');
  });

  it('after ten minutes it says "read N minutes ago" and that the links are withheld', () => {
    expect(exitStaleNote(600)).toBeNull();
    expect(exitStaleNote(601)).toBe('read 10 minutes ago');
    expect(exitStaleNote(7_200)).toBe('read 2 hours ago');
    expect(exitStaleNote(null)).toBeNull();
    // The worker's stale golden is read at 14:27:30, 14 min 10 s after the block.
    const at = Date.parse('2026-12-06T14:27:30Z');
    expect(exitIsStale(EXIT_QUOTES_BLOCK_66880123, at)).toBe(true);
    expect(exitReadLine(EXIT_QUOTES_BLOCK_66880123, at)).toBe(
      'block 66,880,123 · 2026-12-06 14:13:20 UTC · read 14 minutes ago; the swap links are withheld from a read this old',
    );
    expect(exitWithheldLine(exitAge(EXIT_QUOTES_BLOCK_66880123, at))).toBe(EXIT_LINK_WITHHELD);
    const golden = testdata('golden_exit_preview_text.json');
    if (existsSync(golden)) {
      const texts = JSON.parse(readFileSync(golden, 'utf8'));
      const stale: string = texts.stale.text;
      expect(stale).toContain('read 14 minutes ago; the swap links are withheld from a read this old');
      expect(stale).toContain(`swap page: withheld (the read is more than 10 minutes old).`);
      expect(EXIT_LINK_WITHHELD).toBe('Swap page: withheld (the read is more than 10 minutes old).');
      // The fresh text says its age in the same words the card does.
      expect(texts.fresh.text).toContain(`, ${exitAgeWords(300)}:\n`);
    }
    // A read with no time is treated as old: no link is offered on it.
    expect(exitIsStale({ quoted_at: null }, at)).toBe(true);
    expect(exitAge({ quoted_at: 'not a time' }, at)).toEqual({ seconds: null, source: 'not_reported' });
    expect(exitReadLine({ block_number: 66880123, quoted_at: null }, at)).toBe('block 66,880,123 · its time was not reported; the swap links are withheld');
    expect(exitWithheldLine(exitAge({ quoted_at: null }, at))).toBe(EXIT_LINK_WITHHELD_NO_TIME);
    expect(EXIT_LINK_WITHHELD_NO_TIME).toBe("Swap page: withheld (the read's time was not reported).");
  });
});

describe('exit quotes: per place', () => {
  it('against the mid: under, above, at, not read', () => {
    expect(vsMidWords('-4.41')).toBe('4.41% under the mid');
    expect(vsMidWords('1.36')).toBe('1.36% above the mid');
    expect(vsMidWords('+1.36')).toBe('1.36% above the mid');
    expect(vsMidWords('0.00')).toBe('at the mid');
    expect(vsMidWords('-0.00')).toBe('at the mid');
    expect(vsMidWords(null)).toBe('the mid was not read');
  });

  it('the reference, the wallet at the block and the amount headings', () => {
    expect(exitMidLine(EXIT_QUOTES_BLOCK_66880123)).toBe('Mid: $0.00945088 per NOCK on the Uniswap v4 USDC/NOCK 3% pool (the price source).');
    expect(exitMidLine({ reference: null })).toBe('Mid: not read, so no figure is given against it.');
    expect(exitWalletAtBlockLine(EXIT_QUOTES_BLOCK_66880123)).toBe('Wallet NOCK at that block: 187,264.2333.');
    expect(exitWalletAtBlockLine(EXIT_QUOTES_NOT_READ)).toBeNull();
    expect(exitSizeHeading(WALLET)).toBe("For 187,264.2333 NOCK (the wallet's NOCK)");
    expect(exitSizeHeading(ABOVE)).toBe('For 95,449 NOCK (the NOCK above your floor)');
    expect(exitSnapshotLine(EXIT_QUOTES_BLOCK_66880123)).toBe('Amounts taken from the snapshot of 2026-12-06 13:48:27 UTC.');
    expect(exitSnapshotLine(EXIT_QUOTES_NOT_READ)).toBeNull();
  });

  it('the place that returns more USDC is the one the worker named: the pool, with its difference and no link', () => {
    const pool = exitVenueRow(venue(WALLET, POOL), WALLET, false);
    expect(pool).toMatchObject({
      venue: 'Aerodrome v2 pool',
      ok: true,
      returnsMore: true,
      returnsMoreBy: 'by $102.19 (6.04%)',
      usdcOut: '1,793.870971 USDC',
      price: '$0.00957936 per NOCK',
      vsMid: '1.36% above the mid',
      drained: false,
      reason: null,
      route: 'NOCK → USDC [aerodrome-v2-direct]',
      hops: ['Aerodrome v2 volatile · fee 0.3% · 0x85f1aa3a…d626'],
      otherRoutes: [],
      // No app was observed to trade this pool: no link, and the worker's reason.
      swapUrl: null,
      swapWithheld: false,
      noLinkLine: 'Swap page: none.',
    });
    expect(pool.swapNote).toBe(venue(WALLET, POOL).swap_url_note);
    expect(pool.swapNote).toBe(
      "No swap page is linked for this pool: app.aero.xyz did not list it on 2026-11-14, the Aero app's quoter reverted for it on 2026-12-06, and which app trades it was not established. The figure is the pool's own getAmountOut answer.",
    );
    expect(exitVenueRow(venue(ABOVE, POOL), ABOVE, false).returnsMoreBy).toBe('by $37.12 (4.22%)');
    // Aero is what the Aero app's own quoter answers: its link sits beside that figure.
    const aero = exitVenueRow(venue(WALLET, 'Aero'), WALLET, false);
    expect(aero).toMatchObject({
      venue: 'Aero',
      ok: true,
      returnsMore: false,
      returnsMoreBy: '',
      usdcOut: '452.036896 USDC',
      price: '$0.00241390 per NOCK',
      vsMid: '74.46% under the mid',
      drained: true,
      reason: 'drained: the price for this amount is more than 50% under the mid',
      route: 'NOCK → USDC [aero-basic-direct]',
      hops: ['Aero basic volatile · fee 0.3% · 0x770fe8fc…9e0a'],
      swapUrl: 'https://app.aero.xyz/swap',
      swapWithheld: false,
      swapLabel: 'OPEN AERO SWAP PAGE',
      noLinkLine: null,
      swapNote: null,
      amountToEnter: 'Amount to enter: 187264.2332922150918107 NOCK',
    });
    const uni = exitVenueRow(venue(WALLET, 'Uniswap'), WALLET, false);
    expect(uni).toMatchObject({
      returnsMore: false,
      returnsMoreBy: '',
      usdcOut: '1,691.683056 USDC',
      vsMid: '4.41% under the mid',
      route: 'NOCK → USDC [uniswap-v4-direct]',
      hops: ['Uniswap v4 · fee 3% · 0x064a5df2…6b13'],
      swapUrl: 'https://app.uniswap.org/swap',
      swapLabel: 'OPEN UNISWAP SWAP PAGE',
      noLinkLine: null,
      swapNote: null,
    });
    // The smaller amount: its own figures, and the other Uniswap pool is the place's route.
    const above = exitVenueRow(venue(ABOVE, 'Uniswap'), ABOVE, false);
    expect(above.route).toBe('NOCK → USDC [uniswap-v4-direct-150]');
    expect(above.hops).toEqual(['Uniswap v4 · fee 1.5% · 0x42e0452e…0033']);
    expect(above.amountToEnter).toBe('Amount to enter: 95449 NOCK');
    // In every size of both worker payloads, the place named as returning more is never
    // "Aero", and a link to the Aero app sits only on a row whose route the Aero quoter answered.
    for (const size of [...EXIT_QUOTES_BLOCK_66880123.sizes, ...EXIT_QUOTES_PARTIAL_BLOCK_66880123.sizes]) {
      expect(size.more_usdc_venue).not.toBe('Aero');
      for (const v of size.venues) {
        const row = exitVenueRow(v, size, false);
        if (row.swapUrl === 'https://app.aero.xyz/swap') expect(row.route).toMatch(/\[aero-/);
        if (v.route?.id === 'aerodrome-v2-direct') expect(row.swapUrl).toBeNull();
      }
    }
  });

  it('every other route stays listed: drained ones and the partial fill, each with its reason', () => {
    const aero = exitVenueRow(venue(WALLET, 'Aero'), WALLET, false);
    expect(aero.otherRoutes.map((r) => r.id)).toEqual(['aero-cl50-weth', 'aero-cl100-weth', 'aero-usdt-weth']);
    expect(aero.otherRoutes.every((r) => r.state === 'drained')).toBe(true);
    expect(aero.otherRoutes[0]).toEqual({
      id: 'aero-cl50-weth',
      text: 'NOCK → WETH → USDC [aero-cl50-weth]: 295.447292 USDC',
      state: 'drained',
      note: 'drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give',
    });
    const uni = exitVenueRow(venue(WALLET, 'Uniswap'), WALLET, false);
    expect(uni.otherRoutes).toEqual([
      {
        id: 'uniswap-v3-weth',
        text: 'NOCK → WETH → USDC [uniswap-v3-weth]: unavailable',
        state: 'unavailable',
        note: 'a pool on this route ran out of liquidity before the whole amount was swapped',
      },
      {
        id: 'uniswap-v4-eth',
        text: 'NOCK → ETH → USDC [uniswap-v4-eth]: 211.40498 USDC',
        state: 'drained',
        note: 'drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give',
      },
      { id: 'uniswap-v4-direct-150', text: 'NOCK → USDC [uniswap-v4-direct-150]: 1,687.028455 USDC', state: 'ok', note: null },
    ]);
    // The same lines the worker's MCP text prints as "also read".
    const golden = testdata('golden_exit_preview_text.json');
    if (existsSync(golden)) {
      const fresh: string = JSON.parse(readFileSync(golden, 'utf8')).fresh.text;
      for (const r of [...aero.otherRoutes, ...uni.otherRoutes]) expect(fresh).toContain(`also read: ${r.text}${r.note ? ` (${r.note})` : ''}\n`);
      const pool = exitVenueRow(venue(WALLET, POOL), WALLET, false);
      expect(fresh).toContain(`Aerodrome v2 pool: 1,793.870971 USDC at $0.00957936 per NOCK (${pool.vsMid}) via ${pool.route}\n`);
      expect(fresh).toContain(`Aero: 452.036896 USDC at $0.00241390 per NOCK (${aero.vsMid}) via ${aero.route} [${aero.reason}]\n`);
      expect(fresh).toContain(`(enter ${WALLET.nock_in} NOCK → USDC yourself; nothing is prefilled)`);
      // The pool's line in the MCP text is the card's two lines, joined.
      expect(fresh).toContain(`swap page: none. ${pool.swapNote}\n`);
      expect(`${pool.noLinkLine} ${pool.swapNote}`.replace(/^Swap/, 'swap')).toBe(`swap page: none. ${pool.swapNote}`);
    }
  });

  it('a route line and a hop line word a missing fee, a missing reason and a bare drained flag', () => {
    expect(exitHopLine({ pool: '0x957256c98d61a714081de2ee70ae3a96c9b40874', kind: 'Aero concentrated', fee_pct: null })).toBe('Aero concentrated · fee not read · 0x957256c9…0874');
    expect(exitRouteLine({ id: 'x', label: 'NOCK → USDC', status: 'unavailable', reason: null, usdc_out: null, drained: false }).note).toBe('no reason given');
    expect(drainedNote(null)).toBe('drained');
    expect(drainedNote('the pool has little left')).toBe('drained: the pool has little left');
    expect(drainedNote('drained: already said')).toBe('drained: already said');
  });

  it('a place that could not be quoted is unavailable with its reason, never a number or a link', () => {
    // The worker's own partial read: the v2 pool's quote was answered HTTP 429.
    const unavailable = venue(PARTIAL_WALLET, POOL);
    expect(unavailable.status).toBe('unavailable');
    const row = exitVenueRow(unavailable, PARTIAL_WALLET, false);
    expect(row).toMatchObject({
      venue: 'Aerodrome v2 pool',
      ok: false,
      returnsMore: false,
      returnsMoreBy: '',
      usdcOut: 'UNAVAILABLE',
      price: null,
      vsMid: null,
      drained: false,
      reason: 'its one route could not be quoted: the RPC answered HTTP 429',
      route: '',
      hops: [],
      swapUrl: null,
      swapWithheld: false,
      noLinkLine: null,
      swapNote: null,
    });
    // The route it was asked along is still listed, with the worker's reason.
    expect(row.otherRoutes).toEqual([{ id: 'aerodrome-v2-direct', text: 'NOCK → USDC [aerodrome-v2-direct]: unavailable', state: 'unavailable', note: 'the RPC answered HTTP 429' }]);
    expect(exitVenueRow({ ...unavailable, reason: null }, PARTIAL_WALLET, false).reason).toBe('no reason given');
    // The two places that were quoted are compared; the one that was not is not named.
    expect(PARTIAL_WALLET.more_usdc_venue).toBe('Uniswap');
    expect(exitVenueRow(venue(PARTIAL_WALLET, 'Uniswap'), PARTIAL_WALLET, false).returnsMoreBy).toBe('by $1,239.65 (274.24%)');
    expect(PARTIAL_WALLET.comparison).toBe(
      'Uniswap returns more USDC by 274.24% ($1,239.65) for 187,264.2333 NOCK at block 66880123: 1,691.683056 USDC against 452.036896 on Aero.',
    );
  });

  it('a read without a mid, a supply, reserves or a fee says each of those, and gives no figure for them', () => {
    const q = EXIT_QUOTES_PARTIAL_BLOCK_66880123;
    expect(exitStatusLine(q)).toBe(`Quotes: partial. ${q.detail}`);
    expect(q.detail).toContain('the mid of the reference pool was not read, so no figure is given against it');
    expect(exitMidLine(q)).toBe('Mid: not read, so no figure is given against it.');
    expect(exitSupplyLine(q)).toBeNull();
    expect(exitDepthLine(q)).toBeNull();
    const aero = exitVenueRow(venue(PARTIAL_WALLET, 'Aero'), PARTIAL_WALLET, false);
    expect(aero.vsMid).toBe('the mid was not read');
    expect(aero.hops).toEqual(['Aero basic volatile · fee not read · 0x770fe8fc…9e0a']);
    // With no mid the one-amount rule cannot mark the basic pool, and the worker did not.
    expect(aero.drained).toBe(false);
    expect(aero.reason).toBeNull();
    // The pair rule still marks the routes that return the same USDC for twice the NOCK.
    expect(aero.otherRoutes.map((r) => r.state)).toEqual(['drained', 'drained', 'drained']);
  });

  it('a place whose reported route is drained says so, with the reason', () => {
    // The worker's own answer for Aero at this block: its most-USDC route is a drained one.
    for (const size of [WALLET, ABOVE]) {
      const row = exitVenueRow(venue(size, 'Aero'), size, false);
      expect(row.ok).toBe(true);
      expect(row.drained).toBe(true);
      expect(row.reason).toBe('drained: the price for this amount is more than 50% under the mid');
    }
  });

  it('a swap link is one of the two known pages with nothing prefilled, or none', () => {
    expect(exitSwapUrl('https://app.aero.xyz/swap')).toBe('https://app.aero.xyz/swap');
    expect(exitSwapUrl('https://app.uniswap.org/swap')).toBe('https://app.uniswap.org/swap');
    expect(exitSwapUrl(null)).toBeNull();
    expect(exitSwapUrl('')).toBeNull();
    expect(exitSwapUrl('http://app.aero.xyz/swap')).toBeNull();
    expect(exitSwapUrl('https://aerodrome.finance/swap')).toBeNull();
    expect(exitSwapUrl('https://app.aero.xyz.evil.example/swap')).toBeNull();
    expect(exitSwapUrl('https://app.aero.xyz/swap?from=0x9B5E262cF9bb04869ab40b19AF91D2dc85761722&amount=187264')).toBeNull();
    expect(exitSwapUrl('https://app.uniswap.org/swap#/send')).toBeNull();
    expect(exitSwapUrl('https://app.aero.xyz/deposit/8453-0x957256c98d61a714081de2ee70ae3a96c9b40874')).toBeNull();
    expect(exitSwapUrl('javascript:alert(1)')).toBeNull();
    // A link the worker did not send is never made up from the place's name.
    const none = exitVenueRow({ ...venue(WALLET, 'Aero'), swap_url: null }, WALLET, false);
    expect(none.swapUrl).toBeNull();
    expect(none.noLinkLine).toBe(EXIT_NO_SWAP_PAGE_NO_NOTE);
    expect(exitVenueRow({ ...venue(WALLET, 'Aero'), swap_url: 'https://example.com/swap' }, WALLET, false).swapUrl).toBeNull();
    // The pool the worker sent no link for gets none, whatever its name is.
    expect(exitVenueRow(venue(WALLET, POOL), WALLET, false).swapUrl).toBeNull();
    expect(EXIT_NO_SWAP_PAGE).toBe('Swap page: none.');
  });

  it('an old read withholds every swap link and keeps the figures and the worker\'s note', () => {
    const row = exitVenueRow(venue(WALLET, 'Uniswap'), WALLET, true);
    expect(row.swapUrl).toBeNull();
    expect(row.swapWithheld).toBe(true);
    expect(row.noLinkLine).toBe(EXIT_LINK_WITHHELD);
    expect(row.usdcOut).toBe('1,691.683056 USDC');
    expect(exitVenueRow(venue(WALLET, 'Uniswap'), WALLET, true, EXIT_LINK_WITHHELD_NO_TIME).noLinkLine).toBe(EXIT_LINK_WITHHELD_NO_TIME);
    expect(exitAmountToEnter(WALLET.nock_in)).toBe('Amount to enter: 187264.2332922150918107 NOCK');
    // The pool had no link to withhold: it says the same old as fresh, and keeps its
    // note beside the figure and the marker.
    const fresh = exitVenueRow(venue(WALLET, POOL), WALLET, false);
    const old = exitVenueRow(venue(WALLET, POOL), WALLET, true);
    expect(old).toEqual(fresh);
    expect(old.returnsMore).toBe(true);
    expect(old.swapWithheld).toBe(false);
    expect(old.swapNote).toContain('which app trades it was not established');
  });

  it('supply, depth and holder rank are stated as the worker states them', () => {
    const supply = exitSupplyLine(EXIT_QUOTES_BLOCK_66880123)!;
    const depth = exitDepthLine(EXIT_QUOTES_BLOCK_66880123)!;
    const rank = exitHolderRankLine(EXIT_QUOTES_BLOCK_66880123);
    expect(supply).toBe("Supply: the wallet's NOCK is 0.01172% of 1,597,440,086.0289 NOCK on Base.");
    expect(depth).toBe(
      "Depth: the Aerodrome v2 volatile USDC/NOCK pool (0x85f1aa3a70fedd1c52705c15baed143e675cd626) holds 33,297,567.2515 NOCK and 321,722.94 USDC; the wallet's NOCK is 0.56% of its NOCK reserve.",
    );
    expect(rank).toBe('Holder rank: not read (no keyless source of the NOCK holder list on Base answered on 2026-12-06; rank is not shown).');
    expect(exitSupplyLine(EXIT_QUOTES_NOT_READ)).toBeNull();
    expect(exitDepthLine(EXIT_QUOTES_NOT_READ)).toBeNull();
    expect(exitHolderRankLine(EXIT_QUOTES_NOT_READ)).toBe(rank);
    const golden = testdata('golden_exit_preview_text.json');
    if (existsSync(golden)) {
      const fresh: string = JSON.parse(readFileSync(golden, 'utf8')).fresh.text;
      expect(fresh).toContain(`   ${supply}\n`);
      expect(fresh).toContain(`   ${depth}\n`);
      expect(fresh).toContain(`   ${rank}\n`);
      expect(fresh).toContain(`   ${exitWalletAtBlockLine(EXIT_QUOTES_BLOCK_66880123)}\n`);
      expect(fresh).toContain(`   ${exitMidLine(EXIT_QUOTES_BLOCK_66880123)}\n`);
      expect(fresh).toContain(`   ${exitSizeHeading(WALLET)}:\n`);
      expect(fresh).toContain(`   ${exitSizeHeading(ABOVE)}:\n`);
    }
  });
});

describe('exit quotes: the tap and the two requests', () => {
  it('a read comes back as the worker answered it', async () => {
    const r = await readExitQuotes({ refreshExitQuotes: async () => EXIT_QUOTES_BLOCK_66880123 });
    expect(r).toEqual({ quotes: EXIT_QUOTES_BLOCK_66880123, message: null, signedOut: false });
  });

  it('inside the cooldown the answer is said to be the held read', async () => {
    const held: ExitQuotes = served(30, { cooldown: true });
    const r = await readExitQuotes({ refreshExitQuotes: async () => held });
    expect(r.quotes).toBe(held);
    expect(r.message).toBe(EXIT_COOLDOWN_NOTE);
    expect(r.message).toContain('not a new one');
  });

  it('an answer that is not a read is said in the worker\'s words, never as "the read the worker already holds"', async () => {
    // A second tap while the first read is still running: nothing is held yet.
    const underWay: ExitQuotes = {
      ...EXIT_QUOTES_NOT_READ,
      cooldown: true,
      detail: 'A read of the exit quotes was started moments ago and has not answered yet. Nothing is held to show.',
    };
    const r = await readExitQuotes({ refreshExitQuotes: async () => underWay });
    expect(r.quotes).toBe(underWay);
    expect(r.message).toBe('Quotes: not read. A read of the exit quotes was started moments ago and has not answered yet. Nothing is held to show.');
    expect(r.message).not.toContain('already holds');
    // A read that failed after an earlier one: the worker says what happened and that the earlier read stands.
    const failed: ExitQuotes = {
      ...EXIT_QUOTES_NOT_READ,
      status: 'unavailable',
      detail: "the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted. The earlier read is still the one held.",
    };
    const f = await readExitQuotes({ refreshExitQuotes: async () => failed });
    expect(f.message).toBe("Quotes: unavailable. the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted. The earlier read is still the one held.");
    expect(f.signedOut).toBe(false);
    // The same failure answered again inside the wait is still not "the read the worker holds".
    const again = await readExitQuotes({ refreshExitQuotes: async () => ({ ...failed, cooldown: true }) });
    expect(again.message).toBe(f.message);
  });

  it('a tap that brought no read never replaces a read on screen', () => {
    const shown = served(120);
    const failed: ExitQuotes = { ...EXIT_QUOTES_NOT_READ, status: 'unavailable', detail: 'the latest block could not be read, so nothing was quoted' };
    expect(exitQuotesAfterTap(shown, failed)).toEqual({ quotes: shown, kept: true });
    expect(exitQuotesAfterTap(shown, EXIT_QUOTES_NOT_READ)).toEqual({ quotes: shown, kept: true });
    // A read replaces a read; a partial read is a read.
    const newer = served(0, { block_number: EXIT_FIXTURE_BLOCK + 40 });
    expect(exitQuotesAfterTap(shown, newer)).toEqual({ quotes: newer, kept: false });
    expect(exitQuotesAfterTap(shown, EXIT_QUOTES_PARTIAL_BLOCK_66880123)).toEqual({ quotes: EXIT_QUOTES_PARTIAL_BLOCK_66880123, kept: false });
    // With no read on screen the answer is shown, so its words are.
    expect(exitQuotesAfterTap(null, failed)).toEqual({ quotes: failed, kept: false });
    expect(exitQuotesAfterTap(EXIT_QUOTES_NOT_READ, failed)).toEqual({ quotes: failed, kept: false });
    // No answer at all changes nothing.
    expect(exitQuotesAfterTap(shown, null)).toEqual({ quotes: shown, kept: false });
  });

  it('a 401 asks for the sign-in; a refusal is said in the worker\'s words; nothing is thrown', async () => {
    const fail = (status: number | undefined, message: string) => async () => {
      throw Object.assign(new Error(message), status === undefined ? {} : { status });
    };
    const signedOut = await readExitQuotes({ refreshExitQuotes: fail(401, 'Sign in with the tracked wallet to refresh') });
    expect(signedOut).toEqual({ quotes: null, message: 'The sign-in ended. Sign in with wallet to read quotes.', signedOut: true });
    const noNock = 'The latest snapshot shows no NOCK in the wallet, so there is nothing one swap could sell. Nothing was read.';
    expect((await readExitQuotes({ refreshExitQuotes: fail(409, noNock) })).message).toBe(`The worker did not read (HTTP 409): ${noNock}`);
    const noSnapshot = 'No snapshot yet, so it is not known how much NOCK the wallet holds. Nothing was read.';
    expect((await readExitQuotes({ refreshExitQuotes: fail(503, noSnapshot) })).message).toBe(`The worker did not read (HTTP 503): ${noSnapshot}`);
    const down = await readExitQuotes({ refreshExitQuotes: fail(undefined, 'Failed to fetch') });
    expect(down).toEqual({ quotes: null, message: 'The worker did not answer, so nothing was read: Failed to fetch', signedOut: false });
    const odd = await readExitQuotes({ refreshExitQuotes: async () => ({ ok: true }) });
    expect(odd.quotes).toBeNull();
    expect(odd.message).toContain('not exit quotes');
  });

  it('why the held read could not be had is said in words', () => {
    expect(exitLatestErrorText(Object.assign(new Error('Not Found'), { status: 404 }))).toBe('this worker answers 404 for the exit quotes, a route that arrived with snapshot 2.16.0');
    expect(exitLatestErrorText(new TypeError('Failed to fetch'))).toBe('the worker did not answer: Failed to fetch');
    expect(exitLatestErrorText(Object.assign(new Error('HTTP 500'), { status: 500 }))).toBe('HTTP 500');
    expect(exitLatestErrorText(Object.assign(new Error('the worker is starting'), { status: 503 }))).toBe('HTTP 503: the worker is starting');
  });

  it('the held read is a GET that is never cached; the tap is a POST with no body and the viewer\'s session', async () => {
    const calls: Array<{ url: string; init: RequestInit | undefined }> = [];
    vi.stubGlobal('fetch', vi.fn(async (url: string, init?: RequestInit) => {
      calls.push({ url, init });
      return new Response(JSON.stringify(EXIT_QUOTES_NOT_READ), { status: 200, headers: { 'content-type': 'application/json' } });
    }));
    vi.stubGlobal('localStorage', { getItem: (k: string) => (k === 'nocknock.viewer.token' ? 'session-token-for-this-test' : null), setItem: () => {}, removeItem: () => {} });
    expect(await api.exitQuotesLatest()).toEqual(EXIT_QUOTES_NOT_READ);
    expect(calls[0].url).toBe('/v1/exit/quotes/latest');
    expect(calls[0].init?.method).toBeUndefined();
    expect(calls[0].init?.cache).toBe('no-store');
    expect(calls[0].init?.body).toBeUndefined();
    expect((calls[0].init?.headers as Record<string, string>).Authorization).toBeUndefined();
    await api.refreshExitQuotes();
    expect(calls[1].url).toBe('/v1/exit/quotes/refresh');
    expect(calls[1].init?.method).toBe('POST');
    expect(calls[1].init?.body).toBeUndefined();
    expect((calls[1].init?.headers as Record<string, string>).Authorization).toBe('Bearer session-token-for-this-test');
    // The same header ingestNow sends: one session, one way to send it.
    await api.ingestNow();
    expect((calls[2].init?.headers as Record<string, string>).Authorization).toBe((calls[1].init?.headers as Record<string, string>).Authorization);
    expect(calls).toHaveLength(3);
  });

  it('a refusal keeps its status and the worker\'s words through the client', async () => {
    const answer = (status: number, body: unknown) =>
      vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })));
    answer(401, { error: 'SIGN_IN_REQUIRED', detail: 'Sign in with the tracked wallet to refresh: reading the chain on demand is for a signed-in viewer.' });
    const r = await readExitQuotes(api);
    expect(r).toEqual({ quotes: null, message: 'The sign-in ended. Sign in with wallet to read quotes.', signedOut: true });
    // 409 and 503, as the worker words them (tests_exit.rs pins each body).
    const noNock = 'The latest snapshot shows no NOCK in the wallet, so there is nothing one swap could sell. Nothing was read.';
    answer(409, { error: 'NO_WALLET_NOCK', detail: noNock });
    expect(await readExitQuotes(api)).toEqual({ quotes: null, message: `The worker did not read (HTTP 409): ${noNock}`, signedOut: false });
    const unknown = "The latest snapshot's wallet NOCK is not a plain number, so how much NOCK the wallet holds is not known from it. Nothing was read.";
    answer(409, { error: 'WALLET_NOCK_NOT_REPORTED', detail: unknown });
    expect(await readExitQuotes(api)).toEqual({ quotes: null, message: `The worker did not read (HTTP 409): ${unknown}`, signedOut: false });
    const noSnapshot = 'No snapshot yet, so it is not known how much NOCK the wallet holds. Nothing was read.';
    answer(503, { error: 'NO_SNAPSHOT', detail: noSnapshot });
    expect(await readExitQuotes(api)).toEqual({ quotes: null, message: `The worker did not read (HTTP 503): ${noSnapshot}`, signedOut: false });
    // A cross-site refusal reads the same way.
    answer(403, { error: 'CROSS_SITE_REFUSED', detail: 'This request came from another site.' });
    expect((await readExitQuotes(api)).message).toBe('The worker did not read (HTTP 403): This request came from another site.');
  });
});

describe('exit card: the held read on mount, the tap and the sign-in', () => {
  /** A stand-in for the worker: counts each request and answers what the test queued. */
  const worker = () => {
    const calls: string[] = [];
    const latest: Array<() => Promise<unknown>> = [];
    const refresh: Array<() => Promise<unknown>> = [];
    return {
      calls,
      latest,
      refresh,
      api: {
        exitQuotesLatest: () => {
          calls.push('GET latest');
          return (latest.shift() ?? (async () => EXIT_QUOTES_NOT_READ))();
        },
        refreshExitQuotes: () => {
          calls.push('POST refresh');
          return (refresh.shift() ?? (async () => served(0)))();
        },
      },
    };
  };
  const card = (w: ReturnType<typeof worker>, token: { value: string | null } = { value: 'session-a' }, clock = { ms: 1_800_000_000_000 }) => {
    const seen: ExitViewState[] = [];
    const controller = createExitController({ api: w.api, viewerToken: () => token.value, now: () => clock.ms, onChange: (s) => seen.push(s) });
    return { controller, seen, token, clock };
  };
  const refuse = (status: number, message: string) => async () => {
    throw Object.assign(new Error(message), { status });
  };

  it('on mount it asks once for the held read and reads nothing from the chain', async () => {
    const w = worker();
    w.latest.push(async () => served(180));
    const { controller, seen, clock } = card(w);
    expect(controller.state()).toEqual(EXIT_VIEW_START);
    await controller.loadHeld();
    // Exactly one GET, and no POST: nothing reads the chain until the tap.
    expect(w.calls).toEqual(['GET latest']);
    expect(controller.state()).toEqual({ ...EXIT_VIEW_START, quotes: served(180), receivedAtMs: clock.ms });
    expect(seen).toHaveLength(1);
    // The age the card shows is the worker's, from when the body arrived.
    expect(exitAgeSeconds(controller.state().quotes!, clock.ms + 30_000, controller.state().receivedAtMs)).toBe(210);
  });

  it('a worker that cannot be asked for the held read is said in words, and nothing is shown as a read', async () => {
    const w = worker();
    w.latest.push(refuse(404, 'Not Found'));
    const a = card(w);
    await a.controller.loadHeld();
    expect(a.controller.state()).toEqual({ ...EXIT_VIEW_START, latestError: 'this worker answers 404 for the exit quotes, a route that arrived with snapshot 2.16.0' });
    w.latest.push(async () => '<html>');
    const b = card(w);
    await b.controller.loadHeld();
    expect(b.controller.state().latestError).toBe('the worker answered with something that is not exit quotes');
    expect(b.controller.state().quotes).toBeNull();
    expect(w.calls).toEqual(['GET latest', 'GET latest']);
  });

  it('one tap is one POST; the answer is shown and the button is busy only meanwhile', async () => {
    const w = worker();
    const { controller, seen, clock } = card(w);
    await controller.loadHeld();
    expect(controller.state().quotes).toBe(EXIT_QUOTES_NOT_READ);
    let answer!: (body: unknown) => void;
    w.refresh.push(() => new Promise((resolve) => (answer = resolve)));
    const tapped = controller.tap();
    expect(controller.state().busy).toBe(true);
    // A second tap while the first is under way sends nothing.
    await controller.tap();
    expect(w.calls).toEqual(['GET latest', 'POST refresh']);
    clock.ms += 4_000;
    answer(served(2));
    await tapped;
    expect(w.calls).toEqual(['GET latest', 'POST refresh']);
    expect(controller.state()).toEqual({ ...EXIT_VIEW_START, quotes: served(2), receivedAtMs: clock.ms });
    expect(seen.map((s) => s.busy)).toEqual([false, true, false]);
  });

  it('inside the wait the held read is shown and said to be the held one', async () => {
    const w = worker();
    w.refresh.push(async () => served(20, { cooldown: true }));
    const { controller } = card(w);
    await controller.tap();
    expect(controller.state().message).toBe(EXIT_COOLDOWN_NOTE);
    expect(controller.state().quotes).toEqual(served(20, { cooldown: true }));
  });

  it('a tap that brings no read keeps the read on screen and says what the worker said', async () => {
    const w = worker();
    w.latest.push(async () => served(120));
    const { controller, clock } = card(w);
    await controller.loadHeld();
    const receivedAt = controller.state().receivedAtMs;
    clock.ms += 90_000;
    const detail = "the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted. The earlier read is still the one held.";
    w.refresh.push(async () => ({ ...EXIT_QUOTES_NOT_READ, status: 'unavailable', detail }));
    await controller.tap();
    // The figures and their age stay; the attempt is said under the button.
    expect(controller.state().quotes).toEqual(served(120));
    expect(controller.state().receivedAtMs).toBe(receivedAt);
    expect(controller.state().message).toBe(`Quotes: unavailable. ${detail} ${EXIT_EARLIER_READ_SHOWN}`);
    expect(exitAgeSeconds(controller.state().quotes!, clock.ms, controller.state().receivedAtMs)).toBe(210);
    // With nothing read on screen, the same answer is shown as the status.
    const fresh = card(w);
    w.refresh.push(async () => ({ ...EXIT_QUOTES_NOT_READ, status: 'unavailable', detail: 'no RPC key is configured' }));
    await fresh.controller.tap();
    expect(fresh.controller.state().quotes).toMatchObject({ status: 'unavailable', detail: 'no RPC key is configured' });
    expect(fresh.controller.state().message).toBe('Quotes: unavailable. no RPC key is configured');
  });

  it('a 401 hides the button for that token; a new sign-in brings it back', async () => {
    const w = worker();
    w.latest.push(async () => served(60));
    const { controller, token } = card(w);
    await controller.loadHeld();
    expect(exitSignedIn(token.value, controller.state().refusedToken)).toBe(true);
    w.refresh.push(refuse(401, 'Sign in with the tracked wallet to refresh'));
    await controller.tap();
    expect(controller.state().refusedToken).toBe('session-a');
    expect(controller.state().message).toBe('The sign-in ended. Sign in with wallet to read quotes.');
    expect(exitSignedIn(token.value, controller.state().refusedToken)).toBe(false);
    // The read that was on screen stays.
    expect(controller.state().quotes).toEqual(served(60));
    token.value = 'session-b';
    expect(exitSignedIn(token.value, controller.state().refusedToken)).toBe(true);
    expect(exitSignedIn(null, null)).toBe(false);
    expect(w.calls).toEqual(['GET latest', 'POST refresh']);
  });

  it('a refusal in words (409, 503) is said under the button and nothing on screen changes', async () => {
    const w = worker();
    const { controller } = card(w);
    const unknown = "The latest snapshot's wallet NOCK is not a plain number, so how much NOCK the wallet holds is not known from it. Nothing was read.";
    w.refresh.push(refuse(409, unknown));
    await controller.tap();
    expect(controller.state()).toEqual({ ...EXIT_VIEW_START, message: `The worker did not read (HTTP 409): ${unknown}` });
    w.refresh.push(refuse(503, 'No snapshot yet, so it is not known how much NOCK the wallet holds. Nothing was read.'));
    await controller.tap();
    expect(controller.state().message).toBe('The worker did not read (HTTP 503): No snapshot yet, so it is not known how much NOCK the wallet holds. Nothing was read.');
    expect(controller.state().refusedToken).toBeNull();
  });

  it("the mount's late answer never replaces the answer to a tap", async () => {
    const w = worker();
    let late!: (body: unknown) => void;
    w.latest.push(() => new Promise((resolve) => (late = resolve)));
    const { controller } = card(w);
    const mounting = controller.loadHeld();
    w.refresh.push(async () => served(1));
    await controller.tap();
    expect(controller.state().quotes).toEqual(served(1));
    late(EXIT_QUOTES_NOT_READ);
    await mounting;
    expect(controller.state().quotes).toEqual(served(1));
    expect(controller.state().latestError).toBeNull();
    // The same when the late answer is a failure.
    const w2 = worker();
    let fail!: (e: unknown) => void;
    w2.latest.push(() => new Promise((_, reject) => (fail = reject)));
    const second = card(w2);
    const mounting2 = second.controller.loadHeld();
    await second.controller.tap();
    fail(new TypeError('Failed to fetch'));
    await mounting2;
    expect(second.controller.state().latestError).toBeNull();
    expect(second.controller.state().quotes).toEqual(served(0));
  });

  it('after the card is gone an answer on its way changes nothing', async () => {
    const w = worker();
    let late!: (body: unknown) => void;
    w.latest.push(() => new Promise((resolve) => (late = resolve)));
    const { controller, seen } = card(w);
    const mounting = controller.loadHeld();
    controller.dispose();
    late(served(5));
    await mounting;
    expect(seen).toEqual([]);
    expect(controller.state()).toEqual(EXIT_VIEW_START);
  });

  it('the component holds no request of its own: the controller is its only way to the worker', () => {
    const source = readFileSync(new URL('./components/ExitCard.tsx', import.meta.url), 'utf8');
    expect(source).not.toMatch(/api\.(exitQuotesLatest|refreshExitQuotes)/);
    expect(source).not.toContain('fetch(');
    expect(source.split('createExitController(').length - 1).toBe(1);
    expect(source).toContain('void controller.loadHeld();');
    expect(source).toContain('await controllerRef.current?.tap();');
    expect(source.split('.loadHeld(').length - 1).toBe(1);
    expect(source.split('.tap(').length - 1).toBe(1);
  });
});

describe('exit card at a glance: the headline, the table, the fold, the sale', () => {
  it('rounds USDC to the cent for display only, half up, by digits', () => {
    expect(usdCents('1793.870971')).toBe('$1,793.87');
    expect(usdCents('916.846548')).toBe('$916.85');
    expect(usdCents('102.19')).toBe('$102.19');
    expect(usdCents('1239.65')).toBe('$1,239.65');
    expect(usdCents('0.005')).toBe('$0.01');
    expect(usdCents('999.995')).toBe('$1,000.00');
    expect(usdCents('12')).toBe('$12.00');
    expect(usdCents(null)).toBe('n/a');
  });

  it('says the figure against the reference price as under, above or at it', () => {
    expect(vsReferenceWords('-4.41')).toBe('4.41% under');
    expect(vsReferenceWords('1.36')).toBe('1.36% above');
    expect(vsReferenceWords('0.00')).toBe('at it');
    expect(vsReferenceWords(null)).toBe('not read');
  });

  it('words a shallow route\'s reason without "drained", and calls the mid the reference price', () => {
    expect(shallowReason('drained: the price for this amount is more than 50% under the mid')).toBe('the price for this amount is more than 50% under the reference price');
    expect(shallowReason('drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give')).toBe(
      'the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give',
    );
    expect(shallowReason('drained')).toBe('too shallow for this amount (no reason given)');
    expect(shallowReason(null)).toBe('too shallow for this amount (no reason given)');
  });

  it('the headline names the worker\'s place, its USDC, the worker\'s difference and the next place', () => {
    expect(exitHeadline(WALLET)).toBe("Selling the wallet's 187,264.2333 NOCK: Aerodrome v2 pool returns $1,793.87, $102.19 more than the next place (Uniswap, $1,691.68).");
    expect(exitHeadline(ABOVE)).toBe('Selling the 95,449 NOCK above your floor: Aerodrome v2 pool returns $916.85, $37.12 more than the next place (Uniswap, $879.72).');
    expect(exitHeadline(PARTIAL_WALLET)).toBe("Selling the wallet's 187,264.2333 NOCK: Uniswap returns $1,691.68, $1,239.65 more than the next place (Aero, $452.04).");
    const none = { ...WALLET, more_usdc_venue: null, more_usdc_by_usd: null, more_usdc_by_pct: null };
    expect(exitHeadline(none)).toContain('no place returns more than the others');
    const one = { ...WALLET, more_usdc_venue: null, venues: WALLET.venues.filter((v) => v.venue === 'Uniswap') };
    expect(exitHeadline(one)).toBe("Selling the wallet's 187,264.2333 NOCK: Uniswap returns $1,691.68; no other place was quoted.");
    expect(exitHeadline({ ...WALLET, venues: [] })).toBe("Selling the wallet's 187,264.2333 NOCK: no place could be quoted at this block.");
    expect(exitQuestion(EXIT_PREVIEW_BLOCK)).toBe(
      "If the wallet's 187,264.2333 NOCK were sold now, which place would return the most USDC, and how much less would the next place return?",
    );
  });

  it('the table holds the places that take the amount, the most USDC first; the rest is set aside with reasons', () => {
    const w = exitSizeView(WALLET, false);
    expect(w.rows.map((r) => [r.venue, r.usdcCents, r.vsReference])).toEqual([
      ['Aerodrome v2 pool', '$1,793.87', '1.36% above'],
      ['Uniswap', '$1,691.68', '4.41% under'],
    ]);
    expect(w.shallowCount).toBe(5);
    expect(w.notQuotedCount).toBe(1);
    expect(w.setAside.map((p) => [p.venue, p.placeNote, p.routes.length])).toEqual([
      ['Aero', 'too shallow for this amount; it has no row above', 4],
      ['Uniswap', null, 2],
    ]);
    expect(exitSetAsideSummary(w)).toBe('5 routes too shallow for this amount · 1 route not quoted');
    expect(exitSetAsideSummary(exitSizeView(ABOVE, false))).toBe('5 routes too shallow for this amount (each: the price for this amount is more than 50% under the reference price)');
    const p = exitSizeView(PARTIAL_WALLET, false);
    expect(p.rows.map((r) => r.venue)).toEqual(['Uniswap', 'Aero']);
    expect(p.setAside.find((x) => x.venue === POOL)?.placeNote).toBe('not quoted: its one route could not be quoted: the RPC answered HTTP 429');
    expect(JSON.stringify([w, p, exitSizeView(ABOVE, false)].map((v) => v.setAside))).not.toMatch(/drained/i);
    // A stale read keeps the rows and withholds their links.
    expect(exitSizeView(WALLET, true).rows.map((r) => [r.swapUrl, r.swapWithheld])).toEqual([
      [null, false],
      [null, true],
    ]);
    // Nothing set aside, no fold line.
    expect(exitSetAsideSummary({ shallowCount: 0, notQuotedCount: 0, setAside: [] })).toBeNull();
  });

  it('what the sale would do: the worker\'s remaining NOCK against its floor, and the reference price line', () => {
    expect(exitRemainLine(EXIT_PREVIEW_BLOCK)).toBe('8,185 NOCK would remain (in 3 positions, not in this sale), below your 100,000 NOCK floor.');
    expect(exitRemainLine({ ...EXIT_PREVIEW_BLOCK, floor: { ...EXIT_PREVIEW_BLOCK.floor, configured: false, target_nock: null } })).toBe(
      '8,185 NOCK would remain (in 3 positions, not in this sale); no floor is set.',
    );
    expect(exitRemainLine({ ...EXIT_PREVIEW_BLOCK, floor: { ...EXIT_PREVIEW_BLOCK.floor, target_nock: '5000' } })).toContain('above your 5,000 NOCK floor');
    expect(exitRemainLine(UNKNOWN_WALLET)).toBeNull();
    expect(exitAboveFloorLine(EXIT_PREVIEW_BLOCK)).toBe('This amount leaves the total at or above your 100,000 NOCK floor.');
    expect(exitReferenceLine(EXIT_QUOTES_BLOCK_66880123)).toBe('Reference price (the mid): $0.00945088 per NOCK on the Uniswap v4 USDC/NOCK 3% pool (the price source).');
    expect(exitReferenceLine(EXIT_QUOTES_PARTIAL_BLOCK_66880123)).toBe('Reference price (the mid): not read, so no figure is given against it.');
  });
});

describe('exit preview: wording law', () => {
  it('no sentence of the helpers, and no sentence the worker sent, is a call', () => {
    const source = readFileSync(new URL('./exit.ts', import.meta.url), 'utf8');
    expect(source).not.toMatch(CALL_WORDS);
    const said = [
      EXIT_READ_LABEL,
      EXIT_READ_NOTE,
      EXIT_COOLDOWN_NOTE,
      EXIT_EARLIER_READ_SHOWN,
      EXIT_SIGN_IN_LINE,
      EXIT_LINK_WITHHELD,
      EXIT_LINK_WITHHELD_NO_TIME,
      EXIT_LINK_WITHHELD_CLOCK,
      EXIT_NO_SWAP_PAGE,
      EXIT_NO_SWAP_PAGE_NO_NOTE,
      EXIT_WALLET_NOCK_UNKNOWN,
      exitQuietLine(EXIT_PREVIEW_BLOCK),
      exitQuietLine(UNKNOWN_WALLET),
      exitWalletLine(UNKNOWN_WALLET),
      exitAmountsLine(UNKNOWN_WALLET),
      exitNoReadLine(UNKNOWN_WALLET),
      exitQuestion(EXIT_PREVIEW_BLOCK),
      exitRemainLine(EXIT_PREVIEW_BLOCK),
      exitAboveFloorLine(EXIT_PREVIEW_BLOCK),
      ...[...EXIT_QUOTES_BLOCK_66880123.sizes, ...EXIT_QUOTES_PARTIAL_BLOCK_66880123.sizes].flatMap((s) => [exitHeadline(s), exitSetAsideSummary(exitSizeView(s, false))]),
      JSON.stringify(EXIT_PREVIEW_BLOCK),
      JSON.stringify(EXIT_PREVIEW_EVENT),
      JSON.stringify(EXIT_QUOTES_BLOCK_66880123),
      JSON.stringify(EXIT_QUOTES_PARTIAL_BLOCK_66880123),
      JSON.stringify(EXIT_QUOTES_NOT_READ),
    ].join('\n');
    expect(said).not.toMatch(CALL_WORDS);
    // The rule itself catches each word.
    for (const w of ['we recommend Aero', 'recommended', 'you should', 'the best place', 'you must', 'sell now']) expect(w).toMatch(CALL_WORDS);
  });

  it('a place is named only by the stated fact, and no proceeds-less-cost figure exists', () => {
    expect(WALLET.comparison).toBe(
      'Aerodrome v2 pool returns more USDC by 6.04% ($102.19) for 187,264.2333 NOCK at block 66880123: 1,793.870971 USDC against 1,691.683056 on Uniswap and 452.036896 on Aero.',
    );
    expect(ABOVE.comparison).toBe(
      'Aerodrome v2 pool returns more USDC by 4.22% ($37.12) for 95,449 NOCK at block 66880123: 916.846548 USDC against 879.723192 on Uniswap and 364.249885 on Aero.',
    );
    // The amounts in the sentence subtract to the difference it states, to the cent.
    for (const size of [WALLET, ABOVE, PARTIAL_WALLET]) {
      const [, by, first, second] = /\(\$([\d,.]+)\).*: ([\d,.]+) USDC against ([\d,.]+) on /.exec(size.comparison)!;
      const micro = (v: string) => {
        const [whole, frac = ''] = v.replace(/,/g, '').split('.');
        return BigInt(whole + frac.padEnd(6, '0'));
      };
      const diff = micro(first) - micro(second);
      const cents = (diff + 5_000n) / 10_000n;
      expect(`${cents / 100n}.${String(cents % 100n).padStart(2, '0')}`).toBe(by.replace(/,/g, ''));
    }
    const source = readFileSync(new URL('./exit.ts', import.meta.url), 'utf8');
    expect(source).not.toMatch(/\b(gain|loss|profit|minimum.out|slippage|tolerance|buy.?back|re.?entry)\b/i);
  });
});
