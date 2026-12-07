/**
 * Below the ladder bottom (issue #198): `derived_metrics.below_bottom` as the worker states
 * it. While NOCK is under the operator's `ladder_bottom_usd`: a one-time alert, the LP
 * tranche suggestion at the operator's multiple of the usual (what limits it, said), the
 * buy with the USDC saved by waiting, and descriptive bottom / falling-knife signals on
 * hourly closes. Every number is the worker's; nothing here computes an amount, asks for
 * input or signs anything. The signals never change an amount or the directive.
 *
 * Wording lives here and is unit-tested (belowBottom.test.ts).
 */

export const BELOW_BOTTOM_TITLE = 'BELOW THE LADDER BOTTOM';

export interface BelowBottomRule {
  rule: 'alert' | 'double' | 'reanchor' | 'buy' | 'signals' | string;
  status: 'on' | 'off' | 'invalid' | string;
  missing: string[];
  invalid: string[];
  text: string;
}

export interface BelowBottomAlert {
  active: boolean;
  bottom_usd: string;
  spot_usd: string;
  below_since: string | null;
  hours_below: string | null;
  episode_started_at: string | null;
  /** Since when the worker's reads are unbroken in this episode: the low and the stretch
   *  below are measured from it, never across a gap. */
  observed_since?: string | null;
  low_usd: string | null;
  low_at: string | null;
  above_since: string | null;
  rearm_hours_above: string;
  rearms_at: string | null;
  armed: boolean;
  text: string;
}

export interface BelowBottomDouble {
  status: 'applied' | 'usual_kept' | 'not_below' | 'lp_not_empty' | 'not_under_target' | 'no_positions' | 'nothing_eligible' | 'reserve_invalid' | string;
  multiplier: string;
  applied_multiple: string | null;
  limited_by: 'usdc' | 'nock' | 'usdc_and_nock' | string | null;
  label: string | null;
  usual_add_usd: string | null;
  doubled_add_usd: string | null;
  nock_above_floor: string | null;
  usdc_available: string | null;
  usdc_in_tranches: string | null;
  nock_in_tranches: string | null;
  text: string;
  /** Snapshot 2.16.0: `min_room_below_pct` as set; null when unset or invalid. */
  min_room_below_pct?: string | null;
  /** Snapshot 2.16.0: each concentrated USDC/NOCK range the double considered. */
  ranges?: BelowBottomRoom[];
}

/** A re-anchored range: the new position the doubled deposit opens (snapshot 2.16.0). */
export interface BelowBottomReanchor {
  lower_multiple: string;
  upper_multiple: string;
  tick_lower: number;
  tick_upper: number;
  tick_spacing: number;
  lower_usd: string;
  upper_usd: string;
  room_below_pct: string;
  usdc_share_pct: string | null;
  add_usd: string;
  usdc: string;
  nock: string;
  usdc_raw: string;
  nock_raw: string;
  liquidity_raw: string;
  limited_by: string | null;
  url: string | null;
  url_note: string | null;
}

/** One concentrated USDC/NOCK range of the double: its room below spot (1 − bottom/spot),
 *  its USDC share at spot and, when re-anchored, the new range (snapshot 2.16.0). */
export interface BelowBottomRoom {
  position_id: string;
  nft_id: number;
  label: string;
  range_lower_usd: string;
  range_upper_usd: string;
  spot_usd: string;
  in_range: boolean;
  room_below_pct: string;
  usdc_share_pct: string | null;
  status: 'kept' | 'reanchored' | 'out_of_range' | 'usual_kept' | 'reanchor_unavailable' | string;
  reanchor?: BelowBottomReanchor | null;
  text: string;
}

export interface BelowBottomSaved {
  position_id: string;
  label: string;
  nock: string;
  usdc_at_bottom: string | null;
  usdc_at_spot: string | null;
  saved_usdc: string | null;
  method: 'mint_math' | 'full_range_ratio' | 'mint_math_reanchored' | 'none' | string;
  note: string | null;
}

export interface BelowBottomBuy {
  status: 'stated' | 'nothing_saved' | 'no_usdc_left' | string;
  saved_usdc: string;
  usdc_left_after_tranches: string;
  buy_usdc: string;
  nock_at_spot: string;
  spot_usd: string;
  bottom_usd: string;
  limited_by: string | null;
  ranges: BelowBottomSaved[];
  venue: string | null;
  venue_note: string;
  text: string;
}

export interface BelowBottomSignals {
  status: 'measured' | 'insufficient' | 'unavailable' | string;
  reason: string | null;
  computed_at: string | null;
  through_hour: string | null;
  lookback_hours: string;
  /** The most recent NOCK close within knife_new_low_hours that was strictly below every
   *  close of the lookback_hours before it; null when none was. */
  nock_last_new_low_hour?: string | null;
  falling_knife: boolean;
  bottom_may_be_in: boolean;
  observed: string[];
  not_observed: string[];
  line: string;
  note: string;
  [key: string]: unknown;
}

export interface BelowBottom {
  settings: Record<string, string | null>;
  bottom_usd: string | null;
  spot_usd: string | null;
  below: boolean;
  rules: BelowBottomRule[];
  reserve_released: boolean;
  reserve_available_usdc: string | null;
  alert?: BelowBottomAlert | null;
  double?: BelowBottomDouble | null;
  buy?: BelowBottomBuy | null;
  signals?: BelowBottomSignals | null;
  statement: string;
}

export function belowBottomOf(data: { derived_metrics?: { below_bottom?: BelowBottom | null } | null } | null | undefined): BelowBottom | null {
  const b = data?.derived_metrics?.below_bottom;
  return b && Array.isArray(b.rules) ? b : null;
}

/** "×2 of the usual" / "×1.3: limited by USDC" on the REBUILD LP TRANCHES card, or null
 *  when the double did not change the suggestion (above the bottom, LP not empty, off). */
export function doubleLabel(b: BelowBottom | null | undefined): string | null {
  const d = b?.double;
  if (!d || !d.label) return null;
  if (d.status !== 'applied' && d.status !== 'usual_kept') return null;
  return d.label;
}

/** What limits the double, in words, or null when nothing did. */
export function limitedByText(limitedBy: string | null | undefined): string | null {
  switch (limitedBy) {
    case 'usdc':
      return 'USDC';
    case 'nock':
      return 'NOCK above the floor';
    case 'usdc_and_nock':
      return 'USDC and NOCK above the floor';
    default:
      return null;
  }
}

/** The double's concentrated ranges with their room below spot, in the worker's order;
 *  only while the double sized the deposits (applied, or the usual kept). */
export function roomRows(b: BelowBottom | null | undefined): BelowBottomRoom[] {
  const d = b?.double;
  if (!d || (d.status !== 'applied' && d.status !== 'usual_kept')) return [];
  return d.ranges ?? [];
}

/** "Room below spot 8.3% · USDC 6.4% at spot" for one range. */
export function roomFigures(r: BelowBottomRoom): string {
  const share = r.usdc_share_pct == null ? 'USDC share not priced' : `USDC ${r.usdc_share_pct}% at spot`;
  return `room below spot ${r.room_below_pct}% · ${share}${r.in_range ? '' : ' · out of range'}`;
}

/** One line per range of the saved-USDC arithmetic. */
export function savedLine(r: BelowBottomSaved): string {
  if (r.saved_usdc == null || r.usdc_at_bottom == null || r.usdc_at_spot == null) {
    return `${r.label}: ${r.nock} NOCK, not measured${r.note ? ` (${r.note})` : ''}.`;
  }
  return `${r.label}: ${r.nock} NOCK needs $${r.usdc_at_bottom} USDC at the bottom, $${r.usdc_at_spot} at spot: $${r.saved_usdc} saved.`;
}

/** The buy, in one sentence, or null when there is none to state. */
export function buyLine(b: BelowBottom | null | undefined): string | null {
  const buy = b?.buy;
  if (!buy) return null;
  if (buy.status !== 'stated') return buy.text;
  return `Buy NOCK with the USDC saved: $${buy.buy_usdc}, about ${buy.nock_at_spot} NOCK at $${buy.spot_usd}${
    buy.limited_by ? ` (capped by the $${buy.usdc_left_after_tranches} left after the deposits)` : ''
  }.`;
}

/** The rules a setting still holds off, each naming the keys. */
export function rulesOff(b: BelowBottom | null | undefined): BelowBottomRule[] {
  return (b?.rules ?? []).filter((r) => r.status !== 'on');
}

/** Whether the card has anything to show: below the bottom, an open episode, or a rule
 *  waiting on a setting. Above the bottom with every rule on and no episode: nothing. */
export function belowBottomVisible(b: BelowBottom | null | undefined): boolean {
  if (!b) return false;
  if (b.below) return true;
  if (b.alert && !b.alert.armed) return true;
  return rulesOff(b).length > 0;
}
