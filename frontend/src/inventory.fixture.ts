/**
 * The transaction inventory's status as the worker states it (#56, #232). Test code only.
 *
 * Nothing is copied here: each constant is the file
 * ingestion-worker/testdata/history/card_<name>.json, read when the tests start. The
 * worker's own handlers write those files and its tests pin them
 * (ingestion-worker/src/tests_history_card.rs), so the worker's body and the one this card
 * is tested on are the same bytes. The transactions are sixteen real ones; the node that
 * served them is a local test node.
 */
import { readFileSync } from 'node:fs';
import { inventoryOf, type InventoryStatus } from './inventory';

const file = (name: string): unknown => JSON.parse(readFileSync(new URL(`../../ingestion-worker/testdata/history/card_${name}.json`, import.meta.url), 'utf8'));

export const INVENTORY_BODIES = [
  /** GET of a database never read. */
  'never_read',
  /** POST, finished: sixteen stored, the closed years to be listed a second time. */
  'first_read',
  /** POST inside the 60 s wait: 42 s to go. */
  'cooldown',
  /** POST, 202: another read is under way; the figures are the last read's. */
  'running',
  /** POST, 202: the first read ever is under way, so no read has ended. */
  'first_read_running',
  /** POST, finished, `stopped` null. The ETH of 2023 is still not explained. */
  'nothing_left',
  /** POST, finished by HTTP 429 from the node: 2026 half listed, earlier years not begun. */
  'limited',
  /** A sent transaction missing, ETH not explained, a hash not stored, a query refused. */
  'missing',
  /** The count read to an earlier block than the list, the balance never. */
  'half_checked',
  /** 2026 closed, 2027 open, one hash that is not on the chain. */
  'year_ended',
  /** Sixty hashes not stored, fifty of them listed. */
  'many_not_stored',
  /** `missing_count` 0 and `none_missing` false. */
  'edges_disagree',
  /** After two whole reads, a try that got HTTP 429 on its first request. */
  'not_reached',
  /** The same as the first try ever. */
  'never_reached',
] as const;
export type InventoryBodyName = (typeof INVENTORY_BODIES)[number];

/** A fresh copy, so that a test may change it. */
export function inventoryBody(name: InventoryBodyName): InventoryStatus {
  const status = inventoryOf(file(name));
  if (!status) throw new Error(`card_${name}.json is not a status body`);
  return status;
}

/** The worker's refusals: HTTP status and body. */
export const INVENTORY_REFUSALS = file('refusals') as Record<'signed_out' | 'no_rpc_key' | 'no_wallet' | 'no_database', { status: number; body: { error: string; detail: string } }>;

/** When the bodies' last read ended. */
export const INVENTORY_READ_AT = Date.parse('2026-12-23T14:05:00Z');
