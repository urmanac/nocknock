/**
 * Frontend TypeScript types — mirror of snapshot.yaml DerivedMetrics
 * Generated from openapi-typescript in production; manual for now.
 */

export interface SnapshotMeta {
  generated_at: string;
  state_hash: string;
  version: string;
  snapshot_id: string;
}

export interface SnapshotEnvelope<T = unknown> {
  meta: SnapshotMeta;
  data: T;
  /** Backfill telemetry (v0.3.0); computed live by the API, not part of state_hash */
  data_provenance?: DataProvenance;
}

export interface DataProvenance {
  last_backfill_at: string | null;
  backfilled_points_count: number;
  /** Backfilled point count per provider (e.g. geckoterminal, dexscreener) */
  sources?: Record<string, number>;
}

// ============================================================
// Derived Metrics — "Storyboard Visual Layout" pre-computed
// ============================================================

export interface DerivedMetrics {
  global_status: GlobalStatus;
  asset_aggregation_series: AssetAggregationSeries;
  total_value_vs_baseline: TotalValueVsBaseline;
  tick_bracket_hypervisor: TickBracketHypervisor;
  portfolio_deviation_matrix: PortfolioDeviationMatrix;
  structural_channels: StructuralChannels;
  strategy_counterfactual: StrategyCounterfactual;
  velocity_gas_sandbox: VelocityGasSandbox;
  /** Dollar-cost-averaging plan status (2.1.0); null/absent when no plan is configured */
  accumulation_plan?: AccumulationPlanStatus | null;
  /** Standing LP-rebuild bias (2.1.0) */
  lp_rebuild?: LpRebuild;
  /** NOCK cost basis (v0.6.0, #98); null/absent from a worker that predates it */
  cost_basis?: import('../costBasis').CostBasis | null;
  /** The floor-crossing price (2.9.0, #165); null/absent from a worker that predates it */
  floor_breach?: import('../floor').FloorBreach | null;
  /** Fees per unit of liquidity measured on our own tracked ranges (2.10.0); absent from
   *  a worker that predates it. */
  fee_yield?: import('../feeYield').FeeYield;
  /** The operator's configured ladder shape, worked out and sized by the worker (2.10.0);
   *  absent when no shape is configured. */
  ladder_shape?: import('../feeYield').LadderShape;
  /** The ladder suggestion (2.9.0, #168): a top-of-page event; absent from a worker that predates it */
  ladder_suggestion?: import('../ladderSuggestion').LadderSuggestion | null;
  /** Ladder maintenance (2.11.0, #169): per tracked rung, its rule against the operator's
   *  restraint settings. Absent without a tracked ladder or from an older worker. */
  ladder_maintenance?: import('../events').LadderMaintenance | null;
  /** Calls to action as structured events (2.11.0, #169), top tier first. Absent from a
   *  worker that predates it: not reported, never "nothing needs you". */
  events?: import('../events').SnapshotEvent[] | null;
  /** The ladder shape (2.11.0, #169): bars whose area on a log price axis is their capital.
   *  Absent without a tracked ladder or from an older worker. */
  ladder_profile?: import('../ladderProfile').LadderProfile | null;
  /** The exit preview (2.16.0): where the NOCK is, built from the snapshot with no chain
   *  read. A measurement, not a plan. Absent from a worker that predates it. */
  exit_preview?: ExitPreview | null;
  /** Below the ladder bottom (2.15.0, #198): the alert, the doubled LP tranches, the buy
   *  with the USDC saved and the descriptive signals. Absent without
   *  `operator_profile.below_bottom` or from an older worker. */
  below_bottom?: import('../belowBottom').BelowBottom | null;
}

/** Plan progress, derived from config + receipt-verified buys only (2.1.0) */
export interface AccumulationPlanStatus {
  plan_id: string;
  status: 'pending' | 'tranche_due' | 'waiting' | 'paused' | 'blocked' | 'complete' | 'invalid';
  /**
   * The operator's own venue label, or null when none is set (2.8.1, issue #132).
   * NockNock never chooses a venue.
   */
  venue?: string | null;
  /** 1-based index of the next tranche (verified fills + 1) */
  tranche_index: number;
  tranches_total: number;
  /** Advised now, after guardrails ("0.00" unless a tranche is due) */
  tranche_usdc: string;
  nominal_tranche_usdc: string;
  next_due_at?: string | null;
  budget_usdc: string;
  spent_usdc: string;
  remaining_usdc: string;
  acquired_nock: string;
  fills: number;
  last_fill_at?: string | null;
  avg_price_usd?: string | null;
  /** NOCK the whole budget would have bought at the first fill's price */
  lump_sum_nock?: string | null;
  binding_constraint?: string | null;
  /** Protected cash reserve the plan never draws below */
  cash_reserve_usdc?: string | null;
  /**
   * Swaps found on-chain that look like plan buys, and whether the check ran (v0.6.0).
   * Offers are not progress: fills, spend and cadence count recorded buys only.
   * Null or absent in snapshots from before v0.6.0.
   */
  fill_detection?: FillDetection | null;
  /**
   * Read-only quotes for this exact tranche on Aero and on Uniswap (v0.7.0, issue #115).
   * Present only while a tranche is due and quoting is on; null or absent otherwise and
   * in older snapshots. Not part of state_hash.
   */
  route_quotes?: RouteQuotes | null;
  /**
   * True when the worker could not read the accumulation ledger this cycle (2.8.1,
   * issue #130). spent_usdc, remaining_usdc and acquired_nock then read "unknown", and
   * fills and tranche_index are not progress. Absent when the ledger was read.
   */
  progress_unknown?: boolean;
  /** The operator's NOCK target (2.18.0, #228). Absent without one, like the three below. */
  target_nock?: string;
  /** Target less the NOCK acquired; "unknown" when progress_unknown. */
  target_remaining_nock?: string;
  /** Share of the target acquired, one decimal, rounded down; "unknown" when progress_unknown. */
  target_progress_pct?: string;
  /** Which one ended a complete plan that has a target. */
  completed_by?: 'target' | 'budget';
  /** The dip rule at this snapshot's price (2.18.0, #228); absent without one. */
  dip_rule?: DipRuleStatus;
  /** A buy that is not due yet, before guardrails, with what limits it in words (2.18.0, #228). */
  next_buy?: { usdc: string; note?: string };
}

/** What the operator's dip rule asks for, before guardrails; the advice is `tranche_usdc`. */
export interface DipRuleStatus {
  reference_price_usd: string;
  /** Null when the price could not be read: no step applies then. */
  spot_price_usd?: string | null;
  /** Shallowest first. `price_usd` is where the step starts. */
  steps: { below_pct: string; multiple: string; price_usd: string; asks_usdc: string }[];
  /** `below_pct` of the step that applies now; null when none is reached. */
  reached_below_pct?: string | null;
  /** "1" when no step is reached. */
  multiple: string;
  asks_usdc: string;
}

/**
 * Quotes for one due tranche, both venues read at the same block (v0.7.0, issue #115).
 * A comparison of execution routes for a buy the plan already sized: not a
 * recommendation, and never an estimate. A venue that could not be quoted is
 * `unavailable` with its reason.
 */
export interface RouteQuotes {
  /** ok (both venues quoted) | partial (one) | unavailable (none) */
  status: 'ok' | 'partial' | 'unavailable';
  detail?: string | null;
  /** The plan's own tranche amount that was quoted, in USDC */
  amount_usdc: string;
  /** Block every quote was read at, and that block's time; null when nothing was read */
  block_number?: number | null;
  quoted_at?: string | null;
  /** The snapshot's NOCK/USD reference spot the costs are measured against */
  reference_spot_usd?: string | null;
  venues: VenueQuote[];
  /** Null unless both venues were quoted and their amounts differ */
  more_nock_venue?: string | null;
  more_nock_by_pct?: string | null;
  /** The comparison as one sentence of fact, written by the worker */
  comparison: string;
}

/** One venue's best verified route, or why it could not be quoted (v0.7.0) */
export interface VenueQuote {
  venue: string;
  status: 'quoted' | 'unavailable';
  reason?: string | null;
  /** The venue's own swap page; nothing is prefilled */
  swap_url: string;
  nock_out?: string | null;
  effective_price_usd?: string | null;
  /** (effective price / reference spot − 1) × 100; null without a reference spot */
  cost_over_spot_pct?: string | null;
  route?: string | null;
  hops?: RouteHop[];
  routes_tried?: RouteAttempt[];
}

export interface RouteHop {
  /** Pool address, or the pool id for a Uniswap v4 pool */
  pool: string;
  pool_kind: string;
  token_in: string;
  token_out: string;
  /** Swap fee in percent; null when the fee read failed */
  fee_pct?: string | null;
}

export interface RouteAttempt {
  route_id: string;
  route: string;
  nock_out?: string | null;
  reason?: string | null;
}

/**
 * The exit preview block (2.16.0): `derived_metrics.exit_preview`. Where the NOCK is and
 * what one swap could sell from the wallet now, from data already in the snapshot. It
 * carries no dollar proceeds; those exist only in a read a signed-in viewer asks for
 * (`ExitQuotes`). Left out of the state hash.
 */
export interface ExitPreview {
  /** wallet_nock_unknown: the snapshot's wallet NOCK is not a plain number, so the
   *  amount is not known (never read as zero) and no amount is quoted */
  status: 'ok' | 'no_wallet_nock' | 'wallet_nock_unknown';
  /** One plain sentence: a measurement, a preview, not a plan */
  statement: string;
  /** What one swap can sell now, as of the snapshot. Null only with status
   *  wallet_nock_unknown */
  wallet_nock: string | null;
  total_nock: string;
  /** NOCK that is not in the wallet (bets, ranges) and what it sits with */
  locked: ExitLockedPosition[];
  floor: {
    configured: boolean;
    target_nock: string | null;
    delta_nock: string | null;
    nock_after_wallet_sale: string | null;
    /** Numbers only: what remains against the operator's floor */
    text: string;
  };
  basis: {
    covered_nock: string | null;
    held_nock: string | null;
    cost_usd: string | null;
    /** The coverage line; never proceeds less cost */
    text: string;
  };
  /** The amounts a read would quote. `above_floor` only with a floor set and
   *  0 < the NOCK above the floor < wallet NOCK; it is worked out from the parts (the
   *  wallet's NOCK and the positions' NOCK, less the floor) and rounded down to a
   *  whole NOCK */
  sizes: Array<{ id: 'wallet' | 'above_floor'; nock: string }>;
}

export interface ExitLockedPosition {
  position_id: string;
  label: string;
  nock: string;
  other_token: string;
  staked_in_gauge: boolean;
  /** The position's own page in its venue's app (Uniswap). Null for an Aero position:
   *  the only page known for one is the pool's deposit page, which starts a new position */
  page_url: string | null;
}

/**
 * Exit quotes (2.16.0): NOCK in, USDC out, per place at one block. The body of
 * GET /exit/quotes/latest and POST /exit/quotes/refresh. Held in the worker's memory
 * only; read from the chain only on a signed-in viewer's tap, never in a cycle. A
 * comparison of routes: it sizes nothing and no transaction is built from it.
 */
export interface ExitQuotes {
  /** not_read: nothing was read since the worker started */
  status: 'ok' | 'partial' | 'unavailable' | 'not_read';
  detail: string | null;
  /** True only in an answer given inside the refresh cooldown: the held read, not a new one */
  cooldown: boolean;
  block_number: number | null;
  quoted_at: string | null;
  /** How old the read was, in seconds on the worker's clock, when this body was served.
   *  Null when no block was read (and in a body from a worker that does not state it) */
  age_seconds?: number | null;
  /** The snapshot the amounts were taken from */
  snapshot_generated_at: string | null;
  /** balanceOf(wallet) at the quote block: the exact amount one swap could sell */
  wallet_nock_at_block: string | null;
  /** The pool whose mid every figure is measured against */
  reference: { pool: string; label: string; mid_usd: string } | null;
  sizes: ExitQuoteSize[];
  supply: { total_nock: string; wallet_share_pct: string } | null;
  depth: {
    pool: string;
    label: string;
    nock_reserve: string;
    usdc_reserve: string;
    sale_share_of_nock_reserve_pct: string;
  } | null;
  holder_rank: { status: 'not_read'; reason: string };
  caveat: string;
}

export interface ExitQuoteSize {
  id: 'wallet' | 'above_floor';
  /** The exact NOCK amount quoted; the amount to enter in the venue's own app */
  nock_in: string;
  venues: ExitVenueQuote[];
  /** Null unless two or more places were quoted and their amounts differ */
  more_usdc_venue: string | null;
  more_usdc_by_usd: string | null;
  more_usdc_by_pct: string | null;
  /** The stated-fact sentence, written by the worker */
  comparison: string;
}

export interface ExitVenueQuote {
  venue: string;
  status: 'ok' | 'unavailable';
  /** Why it is unavailable; for a drained route, what "drained" means here */
  reason: string | null;
  usdc_out: string | null;
  effective_price_usd: string | null;
  /** Signed percent against the reference mid; negative is under the mid */
  vs_mid_pct: string | null;
  drained: boolean;
  /** The place's most-USDC route */
  route: { id: string; label: string; hops: ExitRouteHop[] } | null;
  routes_tried: ExitRouteTried[];
  /** The place's own swap page, nothing prefilled; null for an unavailable place and
   *  for a place no app was observed to trade (the Aerodrome v2 pool) */
  swap_url: string | null;
  /** Why a quoted place has no link; shown beside its figure, on a fresh read and an old one */
  swap_url_note: string | null;
}

export interface ExitRouteHop {
  /** Pool address, or the pool id for a Uniswap v4 pool */
  pool: string;
  kind: string;
  /** Swap fee in percent; null when the fee read failed */
  fee_pct: string | null;
}

export interface ExitRouteTried {
  id: string;
  label: string;
  status: 'ok' | 'unavailable';
  reason: string | null;
  usdc_out: string | null;
  drained: boolean;
}

/** One cycle's fill-detection result (v0.6.0, issue #118) */
export interface FillDetection {
  /** `unavailable` is "could not check", not "checked, nothing found" (`ok`, no offers) */
  status: 'ok' | 'partial' | 'unavailable' | 'not_run';
  /** Plain-words reason for partial, unavailable and not_run */
  detail?: string | null;
  /** How far back the transfer history was read (the plan anchor after a complete check) */
  checked_back_to?: string | null;
  /** Time of the last successful check; not part of state_hash */
  last_checked_at?: string | null;
  /** Detected swaps waiting for an answer: confirm, or mark as not part of the plan */
  offers: FillOffer[];
  /** Detected swaps marked "not part of the plan"; kept and restorable */
  dismissed: FillOffer[];
}

/** A detected USDC→NOCK swap, read from its receipt and block header */
export interface FillOffer {
  tx_hash: string;
  /** Block time of the swap */
  confirmed_at: string;
  block_number: number;
  usdc_spent: string;
  nock_received: string;
  effective_price_usd: string;
  /** early: less than one plan interval after the buy before it (a recorded fill or an older open offer) */
  timing: 'early' | 'on_schedule';
  /** Stored NOCK/USD price nearest the swap's block time; null when none was near */
  reference_spot_usd?: string | null;
  reference_spot_source?: string | null;
  /** (effective price / reference spot − 1) × 10,000; null without a reference */
  execution_cost_bps?: number | null;
}

/** LP weight vs target; rebuilding is a reposition with no net cash change (2.1.0) */
export interface LpRebuild {
  status: 'under_target' | 'on_target' | 'over_target' | 'no_positions' | 'no_target';
  target_usd: string;
  actual_usd: string;
  gap_usd: string;
  target_weight_bps: number;
  /** Concrete deposits that would close the gap (2.2.0) */
  suggestions?: LpSuggestion[];
  /** Tracked positions deliberately left out, with the reason (2.2.0) */
  excluded?: Array<{ position_id: string; nft_id: number; label: string; reason: string }>;
  /** NOCK tolerated below the floor in a full LP sell-out */
  floor_tolerance_nock?: string | null;
  /** Total NOCK left if every range sold all its NOCK */
  worst_case_nock?: string | null;
}

/** A suggested deposit into an existing tracked position (2.2.0) */
export interface LpSuggestion {
  position_id: string;
  nft_id: number;
  protocol: string;
  label: string;
  target_usd: string;
  current_usd: string;
  add_usd: string;
  token0_symbol: string;
  amount0: string;
  token1_symbol: string;
  amount1: string;
  limited_by?: string | null;
  /** Price multiple at which this range has sold all its NOCK (e.g. "1.44") */
  nock_sold_out_at_multiple?: string | null;
  /** The position's page in the Uniswap app; for a new position (2.16.0) the app's
   *  new-position page with the range filled in, or empty when no link is known. */
  url: string;
  /** Snapshot 2.16.0: this deposit opens a NEW position at a re-anchored range (a new
   *  NFT) instead of adding to `position_id`; `nft_id` is then 0. Absent otherwise. */
  new_position?: boolean;
}

export interface GlobalStatus {
  total_portfolio_usd: string;
  total_native_usd: string;
  total_stable_usd: string;
  total_fees_accrued_usd: string;
  total_fees_claimable_usd: string;
  gas_to_fee_delta_usd: string;
  high_water_mark_usd: string;
  high_water_mark_date: string;
  total_nock_amount?: string;
  nock_floor_delta?: string;
  nock_floor_target?: string;
  total_usdc_amount?: string;
  shot_advice_action?: string;
  shot_advice_details?: string;
  /** Market regime from daily RSI(14) overextension detection (v0.3.0) */
  regime?: 'normal' | 'overextended' | 'unknown';
  /** Wilder RSI(14) over 5-minute snapshot closes (short-term momentum) */
  rsi_14?: string | null;
  /** Wilder RSI(14) over daily closes — the "daily RSI"; drives `regime` */
  rsi_14_1d?: string | null;
  /** Live ETH/USD used to value gas and LP WETH (2.3.0); null when unpriced */
  eth_price_usd?: string | null;
  /** Wallet ETH + WETH in ETH: gas (2.3.0). Counted in the total; not cash, not deployable, no target */
  wallet_gas_eth?: string | null;
  /** wallet_gas_eth in USD (2.3.0) */
  wallet_gas_usd?: string | null;
  /** The ETH pillar in ETH: wallet gas + ETH/WETH legs of tracked LP (2.3.0) */
  total_eth_amount?: string | null;
  /** The ETH pillar in USD (2.3.0). native + stable + eth + wallet AERO = total */
  total_eth_usd?: string | null;
  /** AERO/USD from the AERO price pool (v0.6.0, #93); null when it could not be read */
  aero_price_usd?: string | null;
  /** Wallet AERO, the fourth pillar (v0.6.0, #93). Counted in the total; not cash, not
   *  deployable, no target, and no advice is given about it */
  wallet_aero_amount?: string | null;
  /** wallet_aero_amount in USD: the AERO pillar (v0.6.0, #93) */
  wallet_aero_usd?: string | null;
  /** AERO earned in the gauges of tracked staked positions and not claimed (v0.6.0, #93).
   *  NOT in total_portfolio_usd. Null when any Aero position's gauge was not read (a
   *  failed read, a gauge that pays another token, or no gauge_address): never a partial
   *  sum, never 0 for something not read */
  unclaimed_aero_amount?: string | null;
  unclaimed_aero_usd?: string | null;
  /** The worker's stated reason whenever an AERO figure above is null (v0.6.0, #93) */
  aero_note?: string | null;
  /** Collectible gauge rewards of the tracked staked positions in USD (#142): the gauges'
   *  summed amount at the cycle's AERO price, the same figure as unclaimed_aero_usd (it
   *  can differ by a cent from the sum of the rounded per-position values). Null when a
   *  gauge was not read or a reward is unpriced (collectible_rewards_note says which):
   *  never a partial sum. NOT in total_portfolio_usd; no directive reads it. Absent (or
   *  null with a null note) on an older snapshot: clients then add no reward line */
  collectible_rewards_usd?: string | null;
  /** Why collectible_rewards_usd and total_collectible_usd are null (#142) */
  collectible_rewards_note?: string | null;
  /** total_fees_claimable_usd (LP fees only) plus collectible_rewards_usd (#142). Null
   *  whenever the rewards part is null. NOT in total_portfolio_usd */
  total_collectible_usd?: string | null;
  /** How many configured positions are closed: the length of data.closed_positions.
   *  Absent when none is (2.8.0, #144) */
  closed_positions_count?: number;
  /** One statement naming the closed positions, that they are in no total and that
   *  their config entries can be removed. Absent when none is closed (2.8.0, #144) */
  closed_positions_note?: string;
  /** operator_profile.cash_reserve_usdc (2.8.3, #162); absent when none is set. */
  cash_reserve_usdc?: string;
  /** Wallet USDC + USDC in NOCK-pair LP (ladders included since 2.9.0, #167), the
   *  balance the reserve is measured on (2.8.3). */
  reserve_stable_usdc?: string;
  /** reserve_stable_usdc minus cash_reserve_usdc, signed (2.8.3). */
  reserve_headroom_usdc?: string;
  /** The USDC inside tracked ladders that reserve_stable_usdc includes (2.9.0, #167).
   *  Absent with no reserve or no ladder. */
  reserve_ladder_usdc?: string;
  /** Liquid dry powder, never above the headroom (2.8.3). */
  dry_powder_usdc?: string;
  /** Why a configured standing reserve is not applied (2.8.3). */
  reserve_note?: string;
  /** The NOCK that may go into LP: wallet NOCK - floor + the tolerated overage, the
   *  rebuild's "only N NOCK may go into LP". Signed, 4 dp; measured on wallet NOCK
   *  (2.9.0, #166). Absent before 2.9.0: unknown, never 0. */
  lp_nock_budget?: string;
  /** Why lp_nock_budget is not a plain budget: no floor set, or negative (2.9.0, #166). */
  lp_nock_budget_note?: string;
  /** operator_profile.lp_floor_tolerance_bps (2.9.0, #166). */
  lp_floor_tolerance_bps?: number;
  /** operator_profile.ladder_bottom_usd, 8 dp (2.10.0): where the ladder simulator reads
   *  its reserve gate when it is below a ladder's deepest bottom. No default. */
  ladder_bottom_usd?: string;
  /** Why ladder_bottom_usd is not applied (2.10.0). */
  ladder_bottom_note?: string;
  /** operator_profile.ladder_rungs as validated (2.10.0), top down. */
  ladder_rungs?: LadderRungSetting[];
  /** The configuration error of operator_profile.ladder_rungs, named (2.10.0). */
  ladder_rungs_note?: string;
}

/** One rung of the operator's ladder shape (2.10.0). */
export interface LadderRungSetting {
  rung: 'cap' | 'near' | 'deep';
  /** The share of the USDC left after the cap; null for the cap. */
  share: string | null;
  /** 'band' (the cap), 'spot' (the first other rung) or the rung above's bottom. */
  high: string;
  low_usd: string | null;
}

/** A gauge reward stated as collectible earnings (#142): what is there and where it is
 *  collected. Never advice, and not counted in the portfolio total. */
export interface CollectibleReward {
  /** 'not_read' has no amount and no USD value; note says why */
  status: 'read' | 'not_read';
  /** 'AERO' */
  token_symbol: string;
  token_address: string;
  /** Reward earned and not collected, 6 decimals; null when not read (never 0) */
  amount?: string | null;
  /** amount at the cycle's AERO/USD price; null when not read or unpriced */
  usd?: string | null;
  /** The gauge the reward is collected from; null when none is configured */
  gauge?: string | null;
  /** 'the Aero app' */
  collected_in: string;
  /** Always on app.aero.xyz */
  collect_url: string;
  note?: string | null;
}

export interface AssetAggregationSeries {
  time_points: string[];
  /** Wallet NOCK valued in USD */
  safe_haven_series: string[];
  /** Wallet NOCK in token units (v0.5.0); absent on older snapshots */
  wallet_nock_series?: string[];
  active_protocol_series: string[];
  /** NOCK units per tracked position (v2.0.0; replaces the retired tranche_1/2/3_nock series) */
  positions_nock?: Array<{ position_id: string; series: string[] }>;
}

export interface TotalValueVsBaseline {
  time_points: string[];
  portfolio_value_series: string[];
  token_price_series: string[];
  high_water_mark_series: string[];
}

export interface TickBracketHypervisor {
  current_price: string;
  brackets: TickBracket[];
}

export interface TickBracket {
  lower_price: string;
  upper_price: string;
  liquidity_usd: string;
  in_range: boolean;
  /** Null when the bracket's denomination differs from the USD/NOCK spot (ETH-pools). */
  distance_bps: number | null;
  /** True when the position spans every price (2.2.0): no bracket to draw. */
  full_range?: boolean;
  /** The position this bracket belongs to (2.8.2, #152). Absent in older snapshots,
   *  whose brackets are index-aligned with positions. */
  position_id?: string;
}

export interface PortfolioDeviationMatrix {
  allocations: AllocationDeviation[];
}

export interface AllocationDeviation {
  bucket_name: string;
  target_weight_bps: number;
  actual_weight_bps: number;
  deviation_bps: number;
  status: 'on_target' | 'over_funded' | 'under_funded' | 'fast_running' | 'no_target';
}

/**
 * `derived_metrics.structural_channels` (#200, snapshot 2.17.0): the channels on NOCK's USD
 * price at hourly closes, the closes themselves, the break rule's state and the windows.
 * Every field but `channels` is absent from a snapshot stored before the hourly-close
 * channels, whose one channel was on the stored total portfolio value: `series` tells the
 * two apart, and the dashboard never draws the old one on a NOCK price axis.
 */
export interface StructuralChannels {
  /** Oldest first: the ended channels (ghosts), then the live one last. */
  channels: RegressionChannel[];
  /** `nock_usd_hourly_close`. Absent before #200's channels (total portfolio value on stored rows). */
  series?: string;
  /**
   * The cycle's status. measured: it measured at least one channel (a row of GET
   * /v1/snapshot/historical keeps this with empty `channels` and `closes`). insufficient:
   * fewer than 20 closes, no channel. unavailable: the stored history could not be read
   * and nothing was carried, so no channel and no close. Null or absent before #200's
   * channels.
   */
  status?: 'measured' | 'insufficient' | 'unavailable' | null;
  /** Why the status is not measured, or that the hourly read failed and the last closes read are carried. */
  reason?: string | null;
  break_rule?: ChannelBreakRule | null;
  window?: ChannelWindow | null;
  /** The published hourly closes, oldest first; `time` is the END of the close's UTC hour. Empty in a stored row. */
  closes?: LinePoint[];
  /** When the hourly closes were read from the stored history. */
  computed_at?: string | null;
  /** The worker's statement of what the series and the lines are. */
  note?: string | null;
  /** Only in a stored row: that its line points and closes were removed. */
  detail_note?: string;
}

/**
 * The break rule's state, from `operator_profile.structural_channels` {band_sigma,
 * closes_outside}, which have no defaults. `on`: closes are compared with the band, so a
 * list with no ended channel is "measured, none found". `off` (a setting is not set) and
 * `invalid` (a setting is out of range): no close is compared with a band, so a null
 * `break_point` says nothing was measured. The two settings are echoed as written.
 */
export interface ChannelBreakRule {
  state: 'on' | 'off' | 'invalid';
  /** The worker's sentence: the rule as it runs, or what is missing or out of range. */
  reason: string;
  band_sigma: number | null;
  closes_outside: number | null;
}

/**
 * The windows of the channels: `loaded_hours` of hourly closes are used and the last
 * `published_hours` are published, `from` to `through` (close times, both included).
 */
export interface ChannelWindow {
  loaded_hours: number;
  published_hours: number;
  from: string | null;
  through: string | null;
  closes_loaded: number;
  closes_published: number;
  /**
   * With the rule on: true when nothing published depends on where the loaded window
   * starts (the channels are the ones counted from the first stored close), so a published
   * break does not move or vanish because the window slid an hour. False when that is not
   * shown for this hour. Null with the rule off.
   */
  settled: boolean | null;
}

/**
 * One channel on NOCK's hourly closes: the mean of its last 20 closes (of its closes since
 * it started, when it holds fewer) with bands at 1 and 2 standard deviations of the same
 * closes. The name is the spec's and is kept for its consumers: no regression is fitted.
 * Line values are USD per NOCK with 8 decimals; a stored row carries empty lines.
 */
export interface RegressionChannel {
  /** The time of its first published point. */
  start_time: string;
  /** The close it broke at (equal to `break_point`); null for the live channel. */
  end_time: string | null;
  center_line: LinePoint[];
  upper_1sd: LinePoint[];
  lower_1sd: LinePoint[];
  upper_2sd: LinePoint[];
  lower_2sd: LinePoint[];
  /** True for the last channel of the list, the live one; false for one that broke. */
  is_active: boolean;
  /**
   * The first close of the run outside the band that ended the channel; null for the live
   * one. With the rule off it is always null and says nothing was measured. A snapshot
   * stored before #200's channels carries the time of its last centre-line point here,
   * which never marked a break.
   */
  break_point: string | null;
  /** break: `start_time` is the break that started it. window: it started at or before the first published close. */
  started_by?: 'break' | 'window' | null;
  /** The first published point at which it holds 20 closes, from which it is tested; null while it holds fewer. */
  tested_from?: string | null;
  /** The side of the band its breaking run closed on; null for the live channel. */
  break_side?: 'above' | 'below' | null;
}

export interface LinePoint {
  time: string;
  value: string;
}

export interface StrategyCounterfactual {
  time_points: string[];
  active_portfolio_series: string[];
  passive_baseline_series: string[];
}

export interface VelocityGasSandbox {
  contracts: FeeCollectionIndex[];
}

export interface FeeCollectionIndex {
  contract_address: string;
  contract_name: string;
  claimable_usd: string;
  gas_break_even_usd: string;
  efficiency_ratio: number;
  /** What the worker emits; 'not_claimable' is an Aero pool whose claimFees() reverts,
   *  or (v0.6.0) an Aero CL position staked in its gauge (see note). */
  recommended_action: 'claim_now' | 'claim_recommended' | 'accumulate' | 'not_claimable';
  /** With 'not_claimable': the position's own reason, when it has one (v0.6.0),
   *  followed by its unclaimed AERO or why that was not read (#93). A claimable row
   *  carries no AERO statement: its action is about LP fees only. */
  note?: string;
  /** 'gauge_reward' when the row's reported earnings are the position's gauge reward,
   *  drawn as its own series (#142). Only ever beside 'not_claimable'; absent for a row
   *  whose earnings are LP fees. Never one of the harvest words */
  earnings_kind?: 'gauge_reward';
  /** The gauge reward the row reports as the position's earnings (#142) */
  reward?: CollectibleReward;
  /** With 'not_claimable': the reason alone, without the AERO statement (#142) */
  lp_fees_note?: string;
}

// ============================================================
// Raw snapshot data (for debugging / raw views)
// ============================================================

export interface WalletBalance {
  wallet_address: string;
  token_symbol: string;
  token_address: string;
  amount: string;
  amount_usd: string;
  updated_at: string;
}

export interface PoolMechanic {
  pool_id: string;
  platform: 'Aerodrome' | 'UniswapV4' | 'UniswapV3' | 'Velodrome' | 'Other';
  pool_type: 'volatile' | 'stable' | 'concentrated';
  /** The tracked wallet's amounts in this pool (not pool-wide reserves) */
  volatile_assets: PoolAsset[];
  liquidity_usd: string;
  fee_accrued_usd: string;
  fee_tier_bps: number;
  tick_current?: number;
  sqrt_price_x96?: string;
  /** The pool's in-range liquidity at its current tick, read at latest (2.10.0); absent
   *  when the read failed: unknown, never 0. */
  active_liquidity_raw?: string;
}

export interface PoolAsset {
  token_address: string;
  token_symbol: string;
  reserve_amount: string;
  reserve_usd: string;
}

export interface ConcentratedLiquidity {
  range_id: string;
  pool_id: string;
  lower_tick: number;
  upper_tick: number;
  lower_price: string;
  upper_price: string;
  liquidity_amount: string;
  tokens_owed_0: string;
  tokens_owed_1: string;
  in_range: boolean;
  fee_growth_inside_0_x128: string;
  fee_growth_inside_1_x128: string;
}

export interface ContractFee {
  contract_address: string;
  fee_token_address: string;
  fee_token_symbol: string;
  amount: string;
  amount_usd: string;
  claimable: boolean;
  gas_break_even_usd: string;
  /** 'gauge_reward' when the position's earnings are its gauge reward (#142) */
  earnings_kind?: 'gauge_reward';
  /** The position's gauge reward, when it has one (#142) */
  reward?: CollectibleReward;
  /** The reason alone why the LP fees are not LP-claimable (#142) */
  lp_fees_note?: string;
}

export interface PositionToken {
  address: string;
  symbol: string;
  decimals: number;
}

/** One tracked LP position (v2.0.0 — replaces the two-tranche model) */
export interface Position {
  position_id: string;
  network: string;
  wallet: string;
  /** 'aerodrome-cl' (v0.6.0): an Aero concentrated-liquidity NFT, staked in its gauge or not. */
  protocol: 'uniswap-v4' | 'uniswap-v3' | 'aerodrome' | 'aerodrome-cl';
  nft_id: number;
  pool_id: string;
  npm_address?: string | null;
  fee_tier_bps: number;
  token0: PositionToken;
  token1: PositionToken;
  amount0: string;
  amount1: string;
  amount_usd: string;
  tokens_owed_0: string;
  tokens_owed_1: string;
  fees_usd: string;
  lower_tick: number;
  upper_tick: number;
  lower_price: string;
  upper_price: string;
  liquidity_amount: string;
  in_range: boolean;
  is_price_source: boolean;
  /** False when the pool has no in-range liquidity (frozen price); null/absent = unknown (2.2.0) */
  pool_active?: boolean | null;
  /** True for a position spanning every price (Aerodrome volatile pool); bounds are not meaningful (2.2.0) */
  full_range?: boolean;
  /** The pool's tick spacing: aerodrome-cl (200 for a CL200 pool, v0.6.0) and, since
   *  2.9.0, uniswap-v4 (300 for the 3% pool, #166). Absent when not read. */
  tick_spacing?: number;
  /** aerodrome-cl only: the gauge holding the NFT, when this wallet staked it there (v0.6.0) */
  staked_in_gauge?: string;
  /** Present when tokens_owed_* and fees_usd are not a read of LP-claimable fees: the
   *  reason to show in their place, never "$0 earned" (v0.6.0) */
  fees_note?: string;
  /** AERO earned in this position's gauge and not claimed (v0.6.0, #93). Present only
   *  when the gauge was read. Not in amount_usd, fees_usd or the portfolio total */
  unclaimed_aero?: string;
  /** unclaimed_aero in USD; absent when AERO is unpriced (v0.6.0, #93) */
  unclaimed_aero_usd?: string;
  /** Why unclaimed_aero is absent for an Aero position that could earn AERO (v0.6.0, #93) */
  unclaimed_aero_note?: string;
  /** The position's gauge reward as collectible earnings: the same read as
   *  unclaimed_aero*, structured (#142). Present for every Aero position that can earn
   *  a reward, also when the gauge was not read (status 'not_read'). Absent otherwise
   *  and on an older snapshot */
  collectible_reward?: CollectibleReward;
  /** 'ladder' for a position configured role: ladder (2.9.0, #167): counted, not NOCK LP.
   *  Absent for every other position. */
  role?: 'ladder';
  /** A ladder's rung from config; absent when unset (2.9.0, #167). */
  rung?: 'cap' | 'near' | 'deep';
  /** Uniswap v4: the pool fee from poolKeys in hundredths of a bip, and the hooks address (2.9.0, #168). */
  fee_raw?: number;
  hooks?: string;
}

/** One tracked ladder, measured (2.9.0, #167): data.ladders[]. */
export interface LadderReading {
  position_id: string;
  config_id: string;
  label: string;
  rung: 'cap' | 'near' | 'deep' | null;
  rung_note: string | null;
  /** What the range holds, by its own pool's tick. */
  state: 'holds_only_usdc' | 'in_range' | 'holds_only_nock' | 'empty' | 'pool_stale';
  state_text: string;
  /** Null for a bound at the pool's usable extremes (open_end says which). */
  low_price_usd: string | null;
  high_price_usd: string | null;
  open_end: string | null;
  low_pct_of_spot: string | null;
  high_pct_of_spot: string | null;
  spot_price_usd: string | null;
  pool_price_usd: string | null;
  usdc_now: string;
  nock_now: string;
  value_usd: string | null;
  fees_usd: string;
  /** Holdings against the range's own all-USDC top: not trades. */
  vs_top: {
    usdc_at_top: string | null;
    nock_at_bottom: string | null;
    nock_held_vs_top: string;
    usdc_converted_vs_top: string | null;
    curve_avg_price_usd: string | null;
    converted_pct: string | null;
  };
  /** From the deposit_tx receipt only; every non-verified status has null figures. */
  since_deposit: {
    status: 'verified' | 'no_baseline' | 'refused' | 'unverified' | 'liquidity_changed';
    deposit_tx: string | null;
    deposit_block: number | null;
    deposited_at: string | null;
    deposited_usdc: string | null;
    deposited_nock: string | null;
    deposit_liquidity: string | null;
    current_liquidity: string;
    net_nock_bought: string | null;
    net_usdc_spent: string | null;
    avg_buy_price_usd: string | null;
    reason: string | null;
  };
}

/** One read that proved a position closed (2.8.0, #144). */
export interface ClosedEvidence {
  /** The call's signature, e.g. 'ownerOf(uint256)' */
  call: string;
  contract: string;
  outcome: 'reverted' | 'returned';
  /** The answer in words, e.g. 'Error("ERC721: owner query for nonexistent token")' */
  answer: string;
  /** Raw revert data or returned data, hex with 0x */
  raw: string;
}

/** A configured position whose NFT does not exist (2.8.0, #144): withdrawn and burned,
 *  or a mistyped nft_id. It carries no amount and no value: nothing was read from it,
 *  and its last known value is not a current one. */
export interface ClosedPosition {
  /** The entry's `id` in config.yaml, which the operator can remove */
  config_id: string;
  position_id: string;
  protocol: string;
  network: string;
  nft_id: number;
  pool_id?: string | null;
  position_manager: string;
  /** Built from the config entry alone: venue, pair when config states it, NFT id, config id */
  label: string;
  status: 'closed';
  reason: string;
  evidence: ClosedEvidence[];
  /** When this worker first recorded it as closed; not the time of the burn */
  first_seen_closed_at?: string | null;
  /** True when the entry's pool still supplies the NOCK/USD spot (Uniswap v4 only):
   *  another position must be flagged is_price_source before the entry is removed */
  supplies_spot_price?: boolean;
}

export interface RawSnapshotData {
  wallet_balances: WalletBalance[];
  positions: Position[];
  pool_mechanics: PoolMechanic[];
  /** DEPRECATED since v2.0.0 — superseded by positions; worker emits an empty array */
  concentrated_liquidity: ConcentratedLiquidity[];
  contract_fees: ContractFee[];
  /** Configured positions whose NFT provably no longer exists (2.8.0, #144). Never in
   *  `positions`; nothing of them is in any total. Absent when there are none and on
   *  every older snapshot */
  closed_positions?: ClosedPosition[];
  /** One reading per tracked ladder (2.9.0, #167). Absent when there is none. */
  ladders?: LadderReading[];
  derived_metrics: DerivedMetrics;
}