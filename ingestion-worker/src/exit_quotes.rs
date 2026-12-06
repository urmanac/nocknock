use crate::exit_text as xt;
use crate::*;

// ============================================================
// The exit preview (snapshot 2.13.0)
// ============================================================
// Two things, kept apart on purpose:
//
// 1. `derived_metrics.exit_preview`: where the NOCK is, what one swap could sell from the
//    wallet, what remains against the operator's floor, and what the recorded cost covers.
//    Built every full cycle by a pure function from the assembled snapshot. It reads
//    nothing: `attach_exit_preview` takes the snapshot and no HTTP client.
//
// 2. Exit quotes: what selling the wallet's NOCK for USDC returns on several routes at one
//    block, and which place returns more. Read only when a signed-in viewer asks
//    (POST /v1/exit/quotes/refresh), never in a cycle and never by an MCP tool. Held in
//    memory only: not in the database, not in a history row, not in the state hash, gone
//    on restart.
//
// What this never does:
//   - sign, build or send anything. Every call is an `eth_call` or the block header read.
//     There is no swap calldata, no approval, no unstake, no withdrawal, no slippage or
//     minimum-out value anywhere in this file.
//   - choose an amount. The amounts quoted are measurements: the NOCK the wallet holds at
//     the quote's block and, while a floor is set and that amount is smaller, the NOCK
//     above the operator's floor. The endpoint takes no body and no parameter.
//   - estimate. A route that fails or reverts is "unavailable" with the reason. A route
//     whose pool is drained stays listed and says so.
//   - advise. "Returns more USDC by X%" is a fact about contract reads at one block. The
//     wallet app's own router may route differently.
//
// The buy quotes (route_quotes.rs) are untouched: tranche only, USDC in, NOCK out. The
// routes here are that table reversed by `reversed`, plus two pools that table does not
// hold. Three places are compared: Aero and Uniswap (what each app's own quoter answers)
// and the Aerodrome v2 pool, which is its own place with no link because neither app's
// quoter gives a figure for it. Every address and selector was verified by live read-only calls on Base on
// 2026-12-06 (ONCHAIN_INTEGRATION.md §17); the fixture under testdata/exit is one whole
// read and its answers, recorded by this file's own read path.

// ---------------- Verified contracts (Base mainnet) ----------------

/// The Aerodrome v2 volatile USDC/NOCK pool ("vAMM-USDC/NOCK"). `factory()` is the
/// Aerodrome PoolFactory below, `stable()` is false, token0 is USDC and token1 is NOCK.
/// The Aero Metaquoter reverts "IP" for it and app.aero.xyz answered "Pool not found" for
/// it on 2026-11-14, so it is quoted with the pool's own `getAmountOut` and is not filed
/// under Aero.
pub(crate) const AERODROME_V2_USDC_NOCK: &str = "0x85f1aa3a70fedd1c52705c15baed143e675cd626";
/// The Aerodrome v2 PoolFactory: `isPool(pool)` is true and `getPool(USDC, NOCK, false)`
/// is the pool above. `getFee(pool, false)` is the pool's swap fee in basis points.
pub(crate) const AERODROME_V2_POOL_FACTORY: &str = "0x420DD381b31aEf6683db6B902084cB0FFECe40Da";
/// The second Uniswap v4 USDC/NOCK pool: fee 15000 (1.5%), tick spacing 150, no hooks.
/// The id is keccak256 of that pool key; `tests_exit.rs` recomputes it.
pub(crate) const UNISWAP_V4_USDC_NOCK_15PCT_ID: &str =
    "0x42e0452e7ce8557b889af78f0fefff309f193028824910ebbce863a06c240033";

pub(crate) const POOL_GET_AMOUNT_OUT: &str = "0xf140a35a"; // getAmountOut(uint256,address)
pub(crate) const POOL_GET_RESERVES: &str = "0x0902f1ac"; // getReserves()
pub(crate) const FACTORY_GET_FEE: &str = "0xcc56b2c5"; // getFee(address,bool)
pub(crate) const ERC20_TOTAL_SUPPLY: &str = "0x18160ddd"; // totalSupply()

const KIND_AERODROME_V2: &str = "Aerodrome v2 volatile";
const NOCK_DECIMALS: i32 = 16;
const USDC_DECIMALS: i32 = 6;

/// The Aerodrome v2 pool as a place of its own.
pub(crate) const VENUE_AERODROME_V2: &str = xt::EXIT_PLACE_V2_POOL;
/// The places an exit read compares, in display order. Its own list: the buy quotes'
/// `QUOTE_VENUES` stays the two apps.
pub(crate) const EXIT_PLACES: [&str; 3] = [VENUE_AERO, VENUE_UNISWAP, VENUE_AERODROME_V2];

/// The swap page of a place, for the two places that have one. The v2 pool has none: no
/// app was observed to trade it. Never `venue_swap_url`'s default arm, which answers the
/// Uniswap page for any name it does not know. Pure.
pub(crate) fn exit_swap_url(venue: &str) -> Option<&'static str> {
    (venue == VENUE_AERO || venue == VENUE_UNISWAP).then(|| venue_swap_url(venue))
}

/// The two amounts a read can quote.
pub(crate) const SIZE_WALLET: &str = "wallet";
pub(crate) const SIZE_ABOVE_FLOOR: &str = "above_floor";

// ---------------- Route table (pure) ----------------

/// Where a hop's fee comes from: as in the buy table, or the Aerodrome v2 factory.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ExitFee {
    Table(HopFee),
    /// `getFee(pool, false)` on the Aerodrome v2 PoolFactory, in basis points.
    AerodromeV2Factory,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExitHop {
    /// Pool address, or the pool id for a Uniswap v4 pool.
    pub(crate) pool: &'static str,
    pub(crate) kind: &'static str,
    pub(crate) token_in: &'static str,
    pub(crate) token_out: &'static str,
    pub(crate) fee: ExitFee,
}

/// How a sell route is asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ExitCall {
    /// One of the venue quoters, as the buy table calls it, in the sell direction.
    Quoter(QuoteCall),
    /// `getAmountOut(amountIn, tokenIn)` on the pool itself.
    PoolGetAmountOut,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExitRoute {
    pub(crate) id: &'static str,
    pub(crate) venue: &'static str,
    pub(crate) hops: Vec<ExitHop>,
    pub(crate) call: ExitCall,
}

impl ExitRoute {
    /// "NOCK → WETH → USDC"
    pub(crate) fn label(&self) -> String {
        let mut out = self.hops.first().map(|h| h.token_in.to_string()).unwrap_or_default();
        for h in &self.hops {
            out.push_str(" → ");
            out.push_str(h.token_out);
        }
        out
    }
}

/// A buy route turned round: the same pools in the opposite order, each hop's tokens
/// swapped, and the quoter call for the opposite direction. Reversing twice gives the
/// route back. Pure.
pub(crate) fn reversed(spec: &RouteSpec) -> RouteSpec {
    let hops = spec
        .hops
        .iter()
        .rev()
        .map(|h| HopSpec { pool: h.pool, kind: h.kind, token_in: h.token_out, token_out: h.token_in, fee: h.fee })
        .collect();
    let call = match &spec.call {
        // The Metaquoter takes the pools in order and the input token: the order is the
        // hops', reversed above.
        QuoteCall::AeroMetaquoter => QuoteCall::AeroMetaquoter,
        QuoteCall::UniswapV3 { tokens, fees } => QuoteCall::UniswapV3 {
            tokens: tokens.iter().rev().copied().collect(),
            fees: fees.iter().rev().copied().collect(),
        },
        QuoteCall::UniswapV4Single { currency0, currency1, fee, tick_spacing, zero_for_one } => QuoteCall::UniswapV4Single {
            currency0,
            currency1,
            fee: *fee,
            tick_spacing: *tick_spacing,
            zero_for_one: !*zero_for_one,
        },
        QuoteCall::UniswapV4Path { currency_in, hops } => {
            // The currencies the path visits, then the same walk backwards: each hop
            // names the currency it ends in and carries its own pool's fee and spacing.
            let mut currencies: Vec<&'static str> = vec![currency_in];
            currencies.extend(hops.iter().map(|h| h.0));
            let last = currencies.len() - 1;
            QuoteCall::UniswapV4Path {
                currency_in: currencies[last],
                hops: hops.iter().enumerate().rev().map(|(i, h)| (currencies[i], h.1, h.2)).collect(),
            }
        }
    };
    RouteSpec { id: spec.id, venue: spec.venue, hops, call }
}

/// The second Uniswap v4 USDC/NOCK pool as a buy route, so `reversed` turns it round like
/// the others. It is not in the buy table (route_quotes.rs is unchanged). Pure.
fn uniswap_v4_15pct_buy_route() -> RouteSpec {
    RouteSpec {
        id: "uniswap-v4-direct-150",
        venue: VENUE_UNISWAP,
        hops: vec![HopSpec {
            pool: UNISWAP_V4_USDC_NOCK_15PCT_ID,
            kind: "Uniswap v4",
            token_in: "USDC",
            token_out: "NOCK",
            fee: HopFee::Fixed(15_000),
        }],
        call: QuoteCall::UniswapV4Single { currency0: USDC_BASE, currency1: NOCK_BASE, fee: 15_000, tick_spacing: 150, zero_for_one: true },
    }
}

fn from_reversed(spec: RouteSpec) -> ExitRoute {
    ExitRoute {
        id: spec.id,
        venue: spec.venue,
        hops: spec
            .hops
            .iter()
            .map(|h| ExitHop { pool: h.pool, kind: h.kind, token_in: h.token_in, token_out: h.token_out, fee: ExitFee::Table(h.fee) })
            .collect(),
        call: ExitCall::Quoter(spec.call),
    }
}

/// Every route an exit read quotes, NOCK in and USDC out: the seven routes of the buy
/// table reversed (never a second hand-written copy), the Aerodrome v2 volatile USDC/NOCK
/// pool asked directly, and the second Uniswap v4 USDC/NOCK pool. The v2 pool is a place
/// of its own (`VENUE_AERODROME_V2`), not Aero: its factory is Aerodrome's v2 PoolFactory
/// and the Aerodrome Router answers `getAmountsOut` for it with the pool's own figure, but
/// the Aero app's quoter (the Metaquoter) reverts for it and app.aero.xyz did not list it,
/// so "Aero" reports only what the Metaquoter answers and this pool carries no link.
/// Nothing is discovered at runtime. Pure.
pub(crate) fn exit_route_table() -> Vec<ExitRoute> {
    let mut table: Vec<ExitRoute> = route_table().iter().map(|spec| from_reversed(reversed(spec))).collect();
    table.push(ExitRoute {
        id: "aerodrome-v2-direct",
        venue: VENUE_AERODROME_V2,
        hops: vec![ExitHop {
            pool: AERODROME_V2_USDC_NOCK,
            kind: KIND_AERODROME_V2,
            token_in: "NOCK",
            token_out: "USDC",
            fee: ExitFee::AerodromeV2Factory,
        }],
        call: ExitCall::PoolGetAmountOut,
    });
    table.push(from_reversed(reversed(&uniswap_v4_15pct_buy_route())));
    table
}

// ---------------- Calldata (pure) ----------------

/// The contract and calldata for one route and one NOCK amount (raw, 16 decimals). Pure.
pub(crate) fn exit_quote_request(route: &ExitRoute, amount_nock_raw: u128) -> (&'static str, String) {
    match &route.call {
        ExitCall::Quoter(QuoteCall::AeroMetaquoter) => {
            let pools: Vec<&str> = route.hops.iter().map(|h| h.pool).collect();
            (AERO_METAQUOTER, metaquoter_exact_input_calldata(&pools, NOCK_BASE, amount_nock_raw))
        }
        ExitCall::Quoter(QuoteCall::UniswapV3 { tokens, fees }) => {
            (UNISWAP_V3_QUOTER_V2, v3_exact_input_calldata(tokens, fees, amount_nock_raw))
        }
        ExitCall::Quoter(QuoteCall::UniswapV4Single { currency0, currency1, fee, tick_spacing, zero_for_one }) => (
            UNISWAP_V4_QUOTER,
            v4_exact_input_single_calldata(currency0, currency1, *fee, *tick_spacing, *zero_for_one, amount_nock_raw),
        ),
        ExitCall::Quoter(QuoteCall::UniswapV4Path { currency_in, hops }) => {
            (UNISWAP_V4_QUOTER, v4_exact_input_calldata(currency_in, hops, amount_nock_raw))
        }
        ExitCall::PoolGetAmountOut => {
            (route.hops[0].pool, pool_get_amount_out_calldata(NOCK_BASE, amount_nock_raw))
        }
    }
}

/// `getAmountOut(uint256 amountIn, address tokenIn)` on an Aerodrome v2 pool. Pure.
pub(crate) fn pool_get_amount_out_calldata(token_in: &str, amount_in: u128) -> String {
    format!("{POOL_GET_AMOUNT_OUT}{}{}", abi_word(amount_in), abi_address(token_in))
}

/// `balanceOf(address)`. Pure.
pub(crate) fn balance_of_calldata(holder: &str) -> String {
    format!("{ERC20_BALANCE_OF}{}", abi_address(holder))
}

/// `getFee(address pool, bool stable)` with stable false. Pure.
pub(crate) fn factory_get_fee_calldata(pool: &str) -> String {
    format!("{FACTORY_GET_FEE}{}{}", abi_address(pool), abi_word(0))
}

/// `getSlot0(bytes32 poolId)` on the Uniswap v4 StateView. Pure.
pub(crate) fn state_view_slot0_calldata(pool_id: &str) -> String {
    format!("{V4_STATE_VIEW_GET_SLOT0}{}", pool_id.trim_start_matches("0x").to_lowercase())
}

// ---------------- Answers (pure) ----------------

/// What one route's quote for one amount came to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ExitOutcome {
    /// USDC out, raw (6 decimals).
    Quoted(u128),
    Unavailable(String),
}

/// Turn a call's result into an outcome. The partial-fill check of the buy path is kept:
/// QuoterV2 answers a partial amount with the price at its bound and no error, and the
/// Metaquoter answers in the same shape, so both are read with `pool_exhausted`. The
/// V4Quoter reverts instead. The v2 pool's `getAmountOut` returns one word. Pure.
pub(crate) fn exit_outcome(route: &ExitRoute, result: std::result::Result<String, QuoteCallFailure>) -> ExitOutcome {
    let asked = match route.call {
        ExitCall::PoolGetAmountOut => "pool",
        ExitCall::Quoter(_) => "quoter",
    };
    match result {
        Ok(hex) => {
            let reports_prices =
                matches!(route.call, ExitCall::Quoter(QuoteCall::AeroMetaquoter) | ExitCall::Quoter(QuoteCall::UniswapV3 { .. }));
            if reports_prices {
                match pool_exhausted(&hex) {
                    Some(false) => {}
                    Some(true) => {
                        return ExitOutcome::Unavailable(
                            "a pool on this route ran out of liquidity before the whole amount was swapped".to_string(),
                        )
                    }
                    None => return ExitOutcome::Unavailable("the quoter's answer was not understood".to_string()),
                }
            }
            match decode_amount_out(&hex) {
                Ok(out) => ExitOutcome::Quoted(out),
                // The shared decoder words its errors for the buy direction.
                Err(why) => ExitOutcome::Unavailable(
                    why.replace("the quoter returned zero NOCK", &format!("the {asked} returned zero USDC")).replace("the quoter's", &format!("the {asked}'s")),
                ),
            }
        }
        Err(QuoteCallFailure::Reverted(Some(reason))) => ExitOutcome::Unavailable(format!(
            "the {asked} reverted ({reason}): this route cannot fill the amount at this block"
        )),
        Err(QuoteCallFailure::Reverted(None)) => {
            ExitOutcome::Unavailable(format!("the {asked} reverted: this route cannot fill the amount at this block"))
        }
        Err(QuoteCallFailure::NoAnswer(why)) => ExitOutcome::Unavailable(why),
    }
}

/// USDC per NOCK for `nock_in_raw` in and `usdc_out_raw` out. Pure.
pub(crate) fn exit_effective_price(nock_in_raw: u128, usdc_out_raw: u128) -> Option<f64> {
    if nock_in_raw == 0 || usdc_out_raw == 0 {
        return None;
    }
    let price = (usdc_out_raw as f64 / 1e6) / (nock_in_raw as f64 / 1e16);
    price.is_finite().then_some(price)
}

/// (effective price / mid − 1) × 100: negative when the route returns less than the mid
/// of the reference pool, positive when it returns more (the reference is one pool, not
/// the market). None without a usable mid. Pure.
pub(crate) fn vs_mid_pct(effective_price: f64, mid: Option<f64>) -> Option<f64> {
    let mid = mid.filter(|m| m.is_finite() && *m > 0.0)?;
    let pct = (effective_price / mid - 1.0) * 100.0;
    pct.is_finite().then_some(pct)
}

/// A signed percent to two decimals; "-0.00" is written "0.00". Pure.
pub(crate) fn signed_pct(pct: f64) -> String {
    let s = format!("{pct:.2}");
    if s == "-0.00" {
        "0.00".to_string()
    } else {
        s
    }
}

/// USD per NOCK from the price-source pool's `getSlot0` answer (USDC is token0, NOCK is
/// token1). None when the answer is not a price. Pure.
pub(crate) fn mid_from_slot0(hex: &str) -> Option<f64> {
    let clean = hex.trim_start_matches("0x");
    // An answer with a multi-byte character is not a price (and must never be sliced).
    if !clean.is_ascii() {
        return None;
    }
    let word = clean.get(..64)?;
    let sqrt_price = U256::from_hex_be(word).ok()?;
    let raw = sqrt_price_x96_to_raw(sqrt_price);
    let mid = 1.0 / raw * 1e10;
    (raw > 0.0 && mid.is_finite() && mid > 0.0).then_some(mid)
}

/// The larger amount returns almost the same USDC as the smaller one: with at least 1.9
/// times the NOCK in, less than 1.05 times the USDC out. Integer arithmetic. Pure.
pub(crate) fn drained_by_pair(small_in: u128, small_out: u128, large_in: u128, large_out: u128) -> bool {
    small_in > 0 && small_out > 0 && large_in.saturating_mul(10) >= small_in.saturating_mul(19) && large_out.saturating_mul(100) < small_out.saturating_mul(105)
}

/// The effective price is more than 50% under the mid. Pure.
pub(crate) fn drained_by_mid(vs_mid: Option<f64>) -> bool {
    vs_mid.is_some_and(|p| p < -50.0)
}

/// For each amount and each route, why the route is marked drained there, or None.
///
/// `sizes` are (NOCK in, the outcome of every route of the table, in table order). Two
/// rules, and a route that meets neither is not drained:
///   - with two amounts, the larger at least 1.9 times the smaller: a route is drained at
///     the larger amount when it returns less than 1.05 times the USDC there;
///   - at any amount, a route is drained when its effective price is more than 50% under
///     the mid. With one amount this is the only rule that can apply, so a pool that has
///     little left to give but still prices the one amount within 50% of the mid is not
///     labelled (ONCHAIN_INTEGRATION.md §17 records the case; a second, undisplayed
///     amount would close it and is the operator's call).
///
/// The first is checked first, so its reason is the one stated when both hold. Pure.
pub(crate) fn mark_drained(sizes: &[(u128, Vec<ExitOutcome>)], mid: Option<f64>) -> Vec<Vec<Option<&'static str>>> {
    sizes
        .iter()
        .map(|(nock_in, outcomes)| {
            outcomes
                .iter()
                .enumerate()
                .map(|(r, outcome)| {
                    let ExitOutcome::Quoted(out) = outcome else { return None };
                    let by_pair = sizes.iter().any(|(other_in, other)| match other.get(r) {
                        Some(ExitOutcome::Quoted(other_out)) => other_in < nock_in && drained_by_pair(*other_in, *other_out, *nock_in, *out),
                        _ => false,
                    });
                    if by_pair {
                        return Some(xt::EXIT_DRAINED_SAME_USDC);
                    }
                    let vs_mid = exit_effective_price(*nock_in, *out).and_then(|p| vs_mid_pct(p, mid));
                    drained_by_mid(vs_mid).then_some(xt::EXIT_DRAINED_UNDER_MID)
                })
                .collect()
        })
        .collect()
}

/// The amounts a read quotes: always the wallet's NOCK, and the NOCK above the floor only
/// when a floor is set and that amount is positive and smaller than the wallet's NOCK.
/// `floor_delta_raw` is the NOCK above the floor as `above_floor_raw` works it out (None:
/// no floor is set). No fractions and no typed amount: both are measurements. Pure.
pub(crate) fn exit_sizes(wallet_nock_raw: u128, floor_delta_raw: Option<i128>) -> Vec<(&'static str, u128)> {
    if wallet_nock_raw == 0 {
        return Vec::new();
    }
    let mut sizes = vec![(SIZE_WALLET, wallet_nock_raw)];
    if let Some(delta) = floor_delta_raw {
        if delta > 0 && (delta as u128) < wallet_nock_raw {
            sizes.push((SIZE_ABOVE_FLOOR, delta as u128));
        }
    }
    sizes
}

// ---------------- The payload ----------------

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitHopOut {
    pub(crate) pool: String,
    pub(crate) kind: String,
    /// Percent; null when the fee read failed (never a default).
    pub(crate) fee_pct: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitRouteOut {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) hops: Vec<ExitHopOut>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitRouteTried {
    pub(crate) id: String,
    pub(crate) label: String,
    /// ok | unavailable
    pub(crate) status: String,
    /// Why it is unavailable, or why it is marked drained; null otherwise.
    pub(crate) reason: Option<String>,
    pub(crate) usdc_out: Option<String>,
    pub(crate) drained: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub(crate) struct ExitVenue {
    pub(crate) venue: String,
    /// ok | unavailable
    pub(crate) status: String,
    /// Why the place is unavailable, or why its quoted route is marked drained.
    pub(crate) reason: Option<String>,
    pub(crate) usdc_out: Option<String>,
    pub(crate) effective_price_usd: Option<String>,
    /// Signed: negative is under the mid.
    pub(crate) vs_mid_pct: Option<String>,
    pub(crate) drained: bool,
    /// The place's route that returns the most USDC.
    pub(crate) route: Option<ExitRouteOut>,
    pub(crate) routes_tried: Vec<ExitRouteTried>,
    pub(crate) swap_url: Option<String>,
    pub(crate) swap_url_note: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitSizeQuotes {
    /// wallet | above_floor
    pub(crate) id: String,
    pub(crate) nock_in: String,
    pub(crate) venues: Vec<ExitVenue>,
    pub(crate) more_usdc_venue: Option<String>,
    pub(crate) more_usdc_by_usd: Option<String>,
    pub(crate) more_usdc_by_pct: Option<String>,
    pub(crate) comparison: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitReference {
    pub(crate) pool: String,
    pub(crate) label: String,
    pub(crate) mid_usd: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitSupply {
    pub(crate) total_nock: String,
    pub(crate) wallet_share_pct: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitDepth {
    pub(crate) pool: String,
    pub(crate) label: String,
    pub(crate) nock_reserve: String,
    pub(crate) usdc_reserve: String,
    pub(crate) sale_share_of_nock_reserve_pct: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitHolderRank {
    pub(crate) status: String,
    pub(crate) reason: String,
}

/// One read of the exit quotes, or the statement that none was made.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(crate) struct ExitQuotes {
    /// ok | partial | unavailable | not_read
    pub(crate) status: String,
    pub(crate) detail: Option<String>,
    /// True only in an answer given inside the refresh cooldown.
    pub(crate) cooldown: bool,
    pub(crate) block_number: Option<i64>,
    pub(crate) quoted_at: Option<String>,
    /// Seconds from `quoted_at` to the moment the worker served this body, on the
    /// worker's own clock: the dashboard counts a read's age from this, not from the
    /// device's clock. Null in a body with no read, and in a read not yet served.
    #[serde(default)]
    pub(crate) age_seconds: Option<i64>,
    pub(crate) snapshot_generated_at: Option<String>,
    pub(crate) wallet_nock_at_block: Option<String>,
    pub(crate) reference: Option<ExitReference>,
    pub(crate) sizes: Vec<ExitSizeQuotes>,
    pub(crate) supply: Option<ExitSupply>,
    pub(crate) depth: Option<ExitDepth>,
    pub(crate) holder_rank: ExitHolderRank,
    pub(crate) caveat: String,
}

fn holder_rank_not_read() -> ExitHolderRank {
    ExitHolderRank { status: "not_read".to_string(), reason: xt::EXIT_HOLDER_RANK_REASON.to_string() }
}

/// A body with no figure in it: nothing was read. Pure.
fn exit_quotes_without_a_read(status: &str, detail: &str, snapshot_generated_at: Option<String>) -> ExitQuotes {
    ExitQuotes {
        status: status.to_string(),
        detail: Some(detail.to_string()),
        cooldown: false,
        block_number: None,
        quoted_at: None,
        age_seconds: None,
        snapshot_generated_at,
        wallet_nock_at_block: None,
        reference: None,
        sizes: Vec::new(),
        supply: None,
        depth: None,
        holder_rank: holder_rank_not_read(),
        caveat: xt::EXIT_CAVEAT.to_string(),
    }
}

/// What GET /v1/exit/quotes/latest answers before any read. Pure.
pub(crate) fn exit_quotes_not_read() -> ExitQuotes {
    exit_quotes_without_a_read("not_read", xt::EXIT_NOT_READ_DETAIL, None)
}

/// A read that could not be made, for one stated reason. No block and no number. Pure.
pub(crate) fn exit_quotes_unavailable(reason: &str, snapshot_generated_at: Option<String>) -> ExitQuotes {
    exit_quotes_without_a_read("unavailable", reason, snapshot_generated_at)
}

/// The fee of a hop in percent when it is fixed by the pool's identity. Pure.
fn fixed_fee_pct(fee: ExitFee) -> Option<String> {
    match fee {
        ExitFee::Table(HopFee::Fixed(millionths)) => Some(fee_pct_from_millionths(millionths as u128)),
        _ => None,
    }
}

/// Index of the place's route that returns the most USDC for one amount; the earlier
/// route wins a tie. A drained route counts: it is the route's real answer. Pure.
pub(crate) fn most_usdc_route(table: &[ExitRoute], outcomes: &[ExitOutcome], venue: &str) -> Option<usize> {
    let mut found: Option<(usize, u128)> = None;
    for (i, route) in table.iter().enumerate() {
        if route.venue != venue {
            continue;
        }
        if let Some(ExitOutcome::Quoted(out)) = outcomes.get(i) {
            let more = match found {
                None => true,
                Some((_, most)) => *out > most,
            };
            if more {
                found = Some((i, *out));
            }
        }
    }
    found.map(|(i, _)| i)
}

/// One place's entry for one amount: the route that returns the most USDC with its hops,
/// price and distance from the mid, or "unavailable" with the reason. Every route asked
/// is listed, drained ones too. `fees` maps a pool (lower case) to its fee in percent for
/// the fees that were read. Pure.
pub(crate) fn build_exit_venue(
    venue: &str,
    table: &[ExitRoute],
    outcomes: &[ExitOutcome],
    drained: &[Option<&'static str>],
    fees: &HashMap<String, String>,
    nock_in_raw: u128,
    mid: Option<f64>,
) -> ExitVenue {
    let own: Vec<usize> = (0..table.len()).filter(|i| table[*i].venue == venue).collect();
    let routes_tried: Vec<ExitRouteTried> = own
        .iter()
        .map(|&i| {
            let why_drained = drained.get(i).copied().flatten();
            let (status, reason, usdc_out) = match outcomes.get(i) {
                Some(ExitOutcome::Quoted(out)) => ("ok", why_drained.map(str::to_string), Some(format_units(*out, USDC_DECIMALS))),
                Some(ExitOutcome::Unavailable(why)) => ("unavailable", Some(why.clone()), None),
                None => ("unavailable", Some("the quote did not complete".to_string()), None),
            };
            ExitRouteTried {
                id: table[i].id.to_string(),
                label: table[i].label(),
                status: status.to_string(),
                reason,
                usdc_out,
                drained: why_drained.is_some() && status == "ok",
            }
        })
        .collect();
    let unavailable = |reason: String| ExitVenue {
        venue: venue.to_string(),
        status: "unavailable".to_string(),
        reason: Some(reason),
        routes_tried: routes_tried.clone(),
        ..Default::default()
    };
    if own.is_empty() {
        return unavailable("no route of this place is in the table".to_string());
    }
    let Some(top) = most_usdc_route(table, outcomes, venue) else {
        let mut reasons: Vec<String> = Vec::new();
        for t in &routes_tried {
            if let Some(why) = t.reason.as_ref() {
                if !reasons.contains(why) {
                    reasons.push(why.clone());
                }
            }
        }
        let what = if own.len() == 1 { "its one route could not be quoted".to_string() } else { format!("none of its {} routes could be quoted", own.len()) };
        return unavailable(format!("{what}: {}", reasons.join("; ")));
    };
    let Some(ExitOutcome::Quoted(out)) = outcomes.get(top) else {
        return unavailable("no route was quoted".to_string());
    };
    let Some(price) = exit_effective_price(nock_in_raw, *out) else {
        return unavailable("the quoted amounts give no price".to_string());
    };
    let route = &table[top];
    let why_drained = drained.get(top).copied().flatten();
    ExitVenue {
        venue: venue.to_string(),
        status: "ok".to_string(),
        reason: why_drained.map(str::to_string),
        usdc_out: Some(format_units(*out, USDC_DECIMALS)),
        effective_price_usd: Some(format!("{price:.8}")),
        vs_mid_pct: vs_mid_pct(price, mid).map(signed_pct),
        drained: why_drained.is_some(),
        route: Some(ExitRouteOut {
            id: route.id.to_string(),
            label: route.label(),
            hops: route
                .hops
                .iter()
                .map(|h| ExitHopOut {
                    pool: h.pool.to_lowercase(),
                    kind: h.kind.to_string(),
                    fee_pct: fixed_fee_pct(h.fee).or_else(|| fees.get(&h.pool.to_lowercase()).cloned()),
                })
                .collect(),
        }),
        routes_tried,
        // The v2 pool has no link, and says why wherever its figure is shown.
        swap_url: exit_swap_url(venue).map(str::to_string),
        swap_url_note: (venue == VENUE_AERODROME_V2).then(|| xt::EXIT_NO_LINK_NOTE_V2_POOL.to_string()),
    }
}

/// What every amount of one read shares: the routes, the fees read, the mid and the block.
pub(crate) struct ExitReadContext<'a> {
    pub(crate) table: &'a [ExitRoute],
    pub(crate) fees: &'a HashMap<String, String>,
    pub(crate) mid: Option<f64>,
    pub(crate) block_number: Option<i64>,
}

/// The places of one amount and the sentence comparing them. Pure.
pub(crate) fn build_exit_size(
    id: &str,
    nock_in_raw: u128,
    outcomes: &[ExitOutcome],
    drained: &[Option<&'static str>],
    read: &ExitReadContext,
) -> ExitSizeQuotes {
    let (table, fees, mid, block_number) = (read.table, read.fees, read.mid, read.block_number);
    let venues: Vec<ExitVenue> =
        EXIT_PLACES.iter().map(|venue| build_exit_venue(venue, table, outcomes, drained, fees, nock_in_raw, mid)).collect();
    let nock_in = format_units(nock_in_raw, NOCK_DECIMALS);
    let quoted: Vec<(String, u128)> = venues
        .iter()
        .filter(|v| v.status == "ok")
        .filter_map(|v| Some((v.venue.clone(), units_to_raw(v.usdc_out.as_deref()?, USDC_DECIMALS as u32)?)))
        .collect();
    let (more_usdc_venue, more_usdc_by_usd, more_usdc_by_pct, comparison) = xt::compare_places(&quoted, &nock_in, block_number);
    ExitSizeQuotes { id: id.to_string(), nock_in, venues, more_usdc_venue, more_usdc_by_usd, more_usdc_by_pct, comparison }
}

/// What the side reads of one exit read came to.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ExitSideReads {
    /// USD per NOCK at the price-source pool.
    pub(crate) mid: Option<f64>,
    pub(crate) total_supply_raw: Option<u128>,
    /// (USDC reserve, NOCK reserve) of the Aerodrome v2 pool, raw.
    pub(crate) reserves_raw: Option<(u128, u128)>,
}

/// The whole payload from what was read at one block. `sizes` are (id, NOCK in, the
/// outcome of every route in table order). Pure.
pub(crate) fn assemble_exit_quotes(
    block: (i64, DateTime<Utc>),
    snapshot_generated_at: Option<String>,
    wallet_nock_raw: u128,
    sizes: &[(&str, u128, Vec<ExitOutcome>)],
    side: &ExitSideReads,
    fees: &HashMap<String, String>,
) -> ExitQuotes {
    let table = exit_route_table();
    let per_size: Vec<(u128, Vec<ExitOutcome>)> = sizes.iter().map(|(_, nock_in, outcomes)| (*nock_in, outcomes.clone())).collect();
    let drained = mark_drained(&per_size, side.mid);
    let read = ExitReadContext { table: &table, fees, mid: side.mid, block_number: Some(block.0) };
    let size_quotes: Vec<ExitSizeQuotes> =
        sizes.iter().zip(&drained).map(|((id, nock_in, outcomes), marks)| build_exit_size(id, *nock_in, outcomes, marks, &read)).collect();

    let mut missing: Vec<String> = Vec::new();
    let mut quoted = 0;
    for s in &size_quotes {
        for v in &s.venues {
            if v.status == "ok" {
                quoted += 1;
            } else {
                missing.push(format!(
                    "{} for {} NOCK: {}",
                    v.venue,
                    xt::nock_words(&s.nock_in),
                    v.reason.clone().unwrap_or_else(|| "no reason given".to_string())
                ));
            }
        }
    }
    if side.mid.is_none() {
        missing.push("the mid of the reference pool was not read, so no figure is given against it".to_string());
    }
    let supply = side.total_supply_raw.filter(|t| *t > 0).map(|total| ExitSupply {
        total_nock: format_units(total, NOCK_DECIMALS),
        wallet_share_pct: format!("{:.5}", wallet_nock_raw as f64 / total as f64 * 100.0),
    });
    if supply.is_none() {
        missing.push("the NOCK total supply was not read".to_string());
    }
    let depth = side.reserves_raw.filter(|(_, nock)| *nock > 0).map(|(usdc, nock)| ExitDepth {
        pool: AERODROME_V2_USDC_NOCK.to_string(),
        label: xt::EXIT_DEPTH_LABEL.to_string(),
        nock_reserve: format_units(nock, NOCK_DECIMALS),
        usdc_reserve: format_units(usdc, USDC_DECIMALS),
        sale_share_of_nock_reserve_pct: format!("{:.2}", wallet_nock_raw as f64 / nock as f64 * 100.0),
    });
    if depth.is_none() {
        missing.push("the reserves of the Aerodrome v2 pool were not read".to_string());
    }
    let status = if quoted == 0 {
        "unavailable"
    } else if missing.is_empty() {
        "ok"
    } else {
        "partial"
    };
    ExitQuotes {
        status: status.to_string(),
        detail: (!missing.is_empty()).then(|| missing.join("; ")),
        cooldown: false,
        block_number: Some(block.0),
        quoted_at: Some(block.1.to_rfc3339()),
        age_seconds: None,
        snapshot_generated_at,
        wallet_nock_at_block: Some(format_units(wallet_nock_raw, NOCK_DECIMALS)),
        reference: side.mid.map(|mid| ExitReference {
            pool: UNISWAP_V4_USDC_NOCK_3PCT_ID.to_string(),
            label: xt::EXIT_REFERENCE_LABEL.to_string(),
            mid_usd: format!("{mid:.8}"),
        }),
        sizes: size_quotes,
        supply,
        depth,
        holder_rank: holder_rank_not_read(),
        caveat: xt::EXIT_CAVEAT.to_string(),
    }
}

// ---------------- The snapshot block (pure, no read) ----------------

/// A decimal string as raw units, with a sign: "-1234" at 16 decimals. None for anything
/// that is not a plain decimal. Pure.
fn signed_units_to_raw(amount: &str, decimals: u32) -> Option<i128> {
    let t = amount.trim();
    match t.strip_prefix('-') {
        Some(rest) => units_to_raw(rest, decimals).and_then(|v| i128::try_from(v).ok()).map(|v| -v),
        None => units_to_raw(t, decimals).and_then(|v| i128::try_from(v).ok()),
    }
}

/// Raw units with a sign as a decimal string. Pure.
fn signed_format_units(raw: i128, decimals: i32) -> String {
    let body = format_units(raw.unsigned_abs(), decimals);
    if raw < 0 {
        format!("-{body}")
    } else {
        body
    }
}

const ONE_NOCK_RAW: i128 = 10_000_000_000_000_000;

/// Raw NOCK rounded to the nearest whole NOCK (a half goes up). None when the figure is
/// too large to round. Pure.
fn round_to_whole_nock(raw: i128) -> Option<i128> {
    raw.checked_add(ONE_NOCK_RAW / 2).map(|r| r.div_euclid(ONE_NOCK_RAW) * ONE_NOCK_RAW)
}

/// Raw NOCK rounded DOWN to a whole NOCK (toward minus infinity). Pure.
fn floor_to_whole_nock(raw: i128) -> i128 {
    raw.div_euclid(ONE_NOCK_RAW) * ONE_NOCK_RAW
}

/// What the wallet holds in NOCK, summed over the snapshot's NOCK rows, raw. None when a
/// row is not a plain decimal. Pure.
pub(crate) fn snapshot_wallet_nock_raw(data: &SnapshotData) -> Option<u128> {
    let mut total: u128 = 0;
    for b in data.wallet_balances.iter().filter(|b| b.token_symbol == "NOCK") {
        total = total.checked_add(units_to_raw(&b.amount, NOCK_DECIMALS as u32)?)?;
    }
    Some(total)
}

/// The operator's floor from the snapshot, raw: None when it is 0 (no floor rule) or was
/// not reported. Pure.
fn snapshot_floor_raw(data: &SnapshotData) -> Option<u128> {
    units_to_raw(&data.derived_metrics.global_status.nock_floor_target, NOCK_DECIMALS as u32).filter(|t| *t > 0)
}

/// Total NOCK held less the floor, raw, from the snapshot's own two figures: the figure
/// the floor line states. The total is a whole number of NOCK rounded to the nearest, so
/// this is not the amount a read quotes (`above_floor_raw` is). None when no floor is
/// set. Pure.
pub(crate) fn snapshot_floor_delta_raw(data: &SnapshotData) -> Option<i128> {
    let floor = i128::try_from(snapshot_floor_raw(data)?).ok()?;
    let total = signed_units_to_raw(&data.derived_metrics.global_status.total_nock_amount, NOCK_DECIMALS as u32)?;
    total.checked_sub(floor)
}

/// The NOCK the snapshot's positions hold, raw: every NOCK leg's amount and its
/// uncollected fees, the two position parts the cycle's own total counts (advice.rs). None
/// when a figure is not a plain decimal. Pure.
pub(crate) fn snapshot_positions_nock_raw(data: &SnapshotData) -> Option<u128> {
    let mut total: u128 = 0;
    for p in &data.positions {
        for (token, amount, owed) in [(&p.token0, &p.amount0, &p.tokens_owed_0), (&p.token1, &p.amount1, &p.tokens_owed_1)] {
            if is_nock_token(token) {
                total = total.checked_add(units_to_raw(amount, NOCK_DECIMALS as u32)?)?;
                total = total.checked_add(units_to_raw(owed, NOCK_DECIMALS as u32)?)?;
            }
        }
    }
    Some(total)
}

/// The NOCK above the floor as an amount a read may quote: the wallet's NOCK plus the
/// positions' NOCK, less the floor, rounded DOWN to a whole NOCK. It is built from the
/// parts and rounded down, never from the snapshot's rounded total: with a total of
/// 196,182.6 NOCK the snapshot prints 196,183, and selling 96,183 would leave 99,999.6,
/// under a 100,000 floor. None when no floor is set or the positions' NOCK is not known.
/// Pure.
pub(crate) fn above_floor_raw(wallet_nock_raw: u128, positions_nock_raw: Option<u128>, floor_raw: Option<u128>) -> Option<i128> {
    let floor = i128::try_from(floor_raw?).ok()?;
    let held = i128::try_from(wallet_nock_raw.checked_add(positions_nock_raw?)?).ok()?;
    Some(floor_to_whole_nock(held.checked_sub(floor)?))
}

/// The page of a position that holds NOCK, where it is removed: only where a page of the
/// position itself is known (Uniswap). For an Aero position `position_page_url` gives the
/// pool's deposit page, which starts a new position (OPERATOR_GUIDANCE.md §7.8) and is
/// not where a staked one is unstaked or withdrawn, so no link is given here. Pure.
pub(crate) fn exit_position_page_url(p: &Position) -> Option<String> {
    match Protocol::parse(&p.protocol) {
        Some(Protocol::UniswapV3) | Some(Protocol::UniswapV4) => position_page_url(p),
        _ => None,
    }
}

/// A locked position's name on the card: its pair, what it is and where. Pure.
fn locked_label(p: &Position) -> String {
    let pair = format!("{}/{}", p.token0.symbol, p.token1.symbol);
    let venue = match Protocol::parse(&p.protocol) {
        Some(Protocol::UniswapV4) => "Uniswap v4",
        Some(Protocol::UniswapV3) => "Uniswap v3",
        Some(Protocol::AeroCl) => "Aero CL",
        Some(Protocol::AeroBasic) => "Aero basic",
        None => p.protocol.as_str(),
    };
    if p.full_range {
        return format!("{pair} full-range position ({venue})");
    }
    let what = match p.role.as_deref() {
        Some("bet") => "bet",
        Some("ladder") => "ladder rung",
        _ => "range",
    };
    format!("{pair} {what} #{} ({venue})", p.nft_id)
}

/// `derived_metrics.exit_preview`: where the NOCK is, from the assembled snapshot alone.
/// No dollar proceeds and no quote: those are read only on a signed-in viewer's tap. Pure.
pub(crate) fn exit_preview_block(data: &SnapshotData) -> serde_json::Value {
    let g = &data.derived_metrics.global_status;
    // None: a NOCK row is not a plain decimal. That is an unknown amount, never zero.
    let wallet_known = snapshot_wallet_nock_raw(data);
    let wallet = wallet_known.map(|raw| format_units(raw, NOCK_DECIMALS));
    let total = g.total_nock_amount.trim().to_string();
    let total_raw = signed_units_to_raw(&total, NOCK_DECIMALS as u32);

    // NOCK that one swap cannot sell: it sits in a position, with another token.
    let locked: Vec<serde_json::Value> = data
        .positions
        .iter()
        .filter_map(|p| {
            let (nock, other) = if is_nock_token(&p.token0) {
                (&p.amount0, &p.token1.symbol)
            } else if is_nock_token(&p.token1) {
                (&p.amount1, &p.token0.symbol)
            } else {
                return None;
            };
            let raw = units_to_raw(nock, NOCK_DECIMALS as u32)?;
            (raw > 0).then(|| {
                json!({
                    "position_id": p.position_id,
                    "label": locked_label(p),
                    "nock": format_units(raw, NOCK_DECIMALS),
                    "other_token": other,
                    "staked_in_gauge": p.staked_in_gauge.is_some(),
                    "page_url": exit_position_page_url(p),
                })
            })
        })
        .collect();

    // What remains if the wallet's NOCK were sold: the snapshot's own total less the
    // wallet. The total is a whole number of NOCK, so this figure is rounded to one too
    // (a difference with four decimals would claim a precision the total does not have),
    // and it is never below zero.
    let after_raw = match (total_raw, wallet_known.and_then(|w| i128::try_from(w).ok())) {
        (Some(t), Some(w)) => t.checked_sub(w).and_then(|left| round_to_whole_nock(left.max(0))),
        _ => None,
    };
    let after = after_raw.map(|a| signed_format_units(a, NOCK_DECIMALS));
    let floor_raw = snapshot_floor_raw(data);
    let delta_raw = snapshot_floor_delta_raw(data);
    let target = floor_raw.map(|f| format_units(f, NOCK_DECIMALS));
    let delta = delta_raw.map(|d| signed_format_units(d, NOCK_DECIMALS));
    let after_delta = match (after_raw, floor_raw) {
        (Some(a), Some(f)) => i128::try_from(f).ok().and_then(|f| a.checked_sub(f)).map(|d| signed_format_units(d, NOCK_DECIMALS)),
        _ => None,
    };
    let floor_text = match wallet.as_deref() {
        Some(wallet) => xt::floor_text(target.as_deref(), &total, delta.as_deref(), wallet, after.as_deref().unwrap_or("0"), after_delta.as_deref()),
        None => xt::floor_text_wallet_unknown(target.as_deref(), &total, delta.as_deref()),
    };

    // The cost line: coverage only. Proceeds less a cost that covers part of the stack is
    // not a result, so no such figure exists here.
    let whole = data.derived_metrics.cost_basis.as_ref().map(|c| &c.whole_stack);
    let (covered, held, cost) = match whole.filter(|w| w.status == "ok") {
        Some(w) => (w.basis_nock.clone(), w.held_nock.clone(), w.basis_cost_usd.clone()),
        None => (None, None, None),
    };
    let uncovered = match (covered.as_deref(), held.as_deref()) {
        (Some(c), Some(h)) => match (units_to_raw(c, NOCK_DECIMALS as u32), units_to_raw(h, NOCK_DECIMALS as u32)) {
            (Some(c), Some(h)) if h > c => Some(format_units(h - c, NOCK_DECIMALS)),
            _ => None,
        },
        _ => None,
    };
    let why_none = match whole {
        None => "this snapshot carries no cost basis".to_string(),
        Some(w) if w.status == "not_configured" => "cost_basis.opening is not set".to_string(),
        Some(w) => w.reason.clone().unwrap_or_else(|| format!("its status is {}", w.status)),
    };
    let basis_text = xt::basis_text(covered.as_deref(), held.as_deref(), cost.as_deref(), uncovered.as_deref(), &why_none);

    // The amounts a read would quote. The NOCK above the floor is worked out from the
    // parts and rounded down (`above_floor_raw`), so it can be up to a NOCK under the
    // floor line's figure, which comes from the snapshot's rounded total.
    let sizes: Vec<serde_json::Value> = wallet_known
        .map(|w| exit_sizes(w, above_floor_raw(w, snapshot_positions_nock_raw(data), floor_raw)))
        .unwrap_or_default()
        .into_iter()
        .map(|(id, raw)| json!({ "id": id, "nock": format_units(raw, NOCK_DECIMALS) }))
        .collect();

    json!({
        "status": match wallet_known {
            None => "wallet_nock_unknown",
            Some(0) => "no_wallet_nock",
            Some(_) => "ok",
        },
        "statement": xt::EXIT_STATEMENT,
        "wallet_nock": wallet,
        "total_nock": total,
        "locked": locked,
        "floor": {
            "configured": floor_raw.is_some(),
            "target_nock": target,
            "delta_nock": delta,
            "nock_after_wallet_sale": after,
            "text": floor_text,
        },
        "basis": {
            "covered_nock": covered,
            "held_nock": held,
            "cost_usd": cost,
            "text": basis_text,
        },
        "sizes": sizes,
    })
}

/// Fill `derived_metrics.exit_preview` on an assembled snapshot. It takes the snapshot
/// and nothing else: no HTTP client, no RPC, no database. Pure.
pub(crate) fn attach_exit_preview(data: &mut SnapshotData) {
    data.derived_metrics.exit_preview = Some(exit_preview_block(data));
}

/// The quiet event of the exit preview: always quiet, no link, nothing to sign. Present
/// only when the block is. It never changes the directive and never pushes. Pure.
pub(crate) fn exit_preview_event(data: &SnapshotData) -> Option<serde_json::Value> {
    let block = data.derived_metrics.exit_preview.as_ref().filter(|b| b.is_object())?;
    Some(json!({
        "id": xt::EXIT_PREVIEW_ID,
        "kind": "exit_preview",
        "tier": "quiet",
        "title": "EXIT PREVIEW",
        "what_changed": "Where the NOCK is, as measured this cycle.",
        "text": xt::exit_event_line(block),
        "numbers": {
            "wallet_nock": block.get("wallet_nock").cloned().unwrap_or(serde_json::Value::Null),
            "total_nock": block.get("total_nock").cloned().unwrap_or(serde_json::Value::Null),
            "locked_positions": block.get("locked").and_then(|l| l.as_array()).map(|a| a.len().to_string()),
        },
        "links": [],
        "would_sign": serde_json::Value::Null,
        "card": "exit",
        "source": "derived_metrics.exit_preview",
    }))
}

// ---------------- Reads ----------------

/// What a read needs from the snapshot being served.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExitReadInputs {
    /// The wallet whose NOCK is quoted.
    pub(crate) wallet: String,
    pub(crate) snapshot_generated_at: Option<String>,
    /// The wallet's NOCK as the snapshot has it, raw. None: its NOCK row is not a plain
    /// decimal, so the amount is not known from the snapshot (never read as zero).
    pub(crate) snapshot_wallet_raw: Option<u128>,
    /// The operator's floor, raw; None when no floor is set.
    pub(crate) floor_raw: Option<u128>,
    /// The NOCK in the snapshot's positions (amounts and uncollected fees), raw; None
    /// when a figure is not a plain decimal.
    pub(crate) positions_nock_raw: Option<u128>,
}

/// The inputs of a read, from the snapshot. Pure.
pub(crate) fn exit_read_inputs(env: &SnapshotEnvelope, wallet: &str) -> ExitReadInputs {
    ExitReadInputs {
        wallet: wallet.to_string(),
        snapshot_generated_at: Some(env.meta.generated_at.to_rfc3339()),
        snapshot_wallet_raw: snapshot_wallet_nock_raw(&env.data),
        floor_raw: snapshot_floor_raw(&env.data),
        positions_nock_raw: snapshot_positions_nock_raw(&env.data),
    }
}

/// The NOCK above the floor at the quote's block: the wallet's exact NOCK at that block
/// plus the positions' NOCK as the snapshot has it, less the floor, rounded DOWN to a
/// whole NOCK (`above_floor_raw`). None when no floor is set, when the positions' NOCK is
/// not known, or when a figure is too large to add: then no such amount is quoted. Pure.
pub(crate) fn floor_delta_at_block(inputs: &ExitReadInputs, wallet_at_block_raw: u128) -> Option<i128> {
    above_floor_raw(wallet_at_block_raw, inputs.positions_nock_raw, inputs.floor_raw)
}

/// How long each step of one read may take. The defaults fit inside the whole read's
/// limit (asserted below); tests shorten them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ExitBudgets {
    pub(crate) block_read: std::time::Duration,
    /// The balance, the mid, the supply and the reserves: each call, all its attempts
    /// together.
    pub(crate) side_request: std::time::Duration,
    /// Each quote call, all its attempts together.
    pub(crate) quote_request: std::time::Duration,
    /// How many times a call is asked when the node answers with an RPC error that is not
    /// a revert (`is_node_error_answer`).
    pub(crate) attempts: u32,
    /// All fee reads together, each tried once.
    pub(crate) fees: std::time::Duration,
    /// One whole read is abandoned after this long.
    pub(crate) whole_read: std::time::Duration,
}

const EXIT_BLOCK_READ_SECONDS: u64 = 3;
const EXIT_SIDE_REQUEST_SECONDS: u64 = 3;
const EXIT_QUOTE_REQUEST_SECONDS: u64 = 4;
const EXIT_REQUEST_ATTEMPTS: u32 = 3;
const EXIT_FEE_BUDGET_SECONDS: u64 = 2;
/// The pause before a call is asked again: 200 ms, then 400 ms.
const EXIT_RETRY_BACKOFF_MS: u64 = 200;
/// One whole read is abandoned after this long.
pub(crate) const EXIT_READ_TIMEOUT_SECONDS: u64 = 30;
/// How many quote calls are in flight at once. All of a read's quotes sent together would
/// be 18 simultaneous `eth_call`s beside whatever a cycle is sending; the buy quotes send
/// 7. The rest wait their turn.
pub(crate) const EXIT_QUOTES_AT_ONCE: usize = 6;
/// The routes of the table and the most amounts a read quotes: what the budget below is
/// worked out for (a test holds the table to this count).
pub(crate) const EXIT_ROUTE_COUNT: usize = 9;
pub(crate) const EXIT_MAX_SIZES: usize = 2;
/// The quotes go out in this many rounds of `EXIT_QUOTES_AT_ONCE`.
const EXIT_QUOTE_ROUNDS: u64 = (EXIT_ROUTE_COUNT * EXIT_MAX_SIZES).div_ceil(EXIT_QUOTES_AT_ONCE) as u64;
// With every step at its limit: the header, the side reads, each round of quotes, the fees.
const _: () = assert!(
    EXIT_BLOCK_READ_SECONDS + EXIT_SIDE_REQUEST_SECONDS + EXIT_QUOTE_REQUEST_SECONDS * EXIT_QUOTE_ROUNDS + EXIT_FEE_BUDGET_SECONDS
        < EXIT_READ_TIMEOUT_SECONDS
);

impl Default for ExitBudgets {
    fn default() -> Self {
        Self {
            block_read: std::time::Duration::from_secs(EXIT_BLOCK_READ_SECONDS),
            side_request: std::time::Duration::from_secs(EXIT_SIDE_REQUEST_SECONDS),
            quote_request: std::time::Duration::from_secs(EXIT_QUOTE_REQUEST_SECONDS),
            attempts: EXIT_REQUEST_ATTEMPTS,
            fees: std::time::Duration::from_secs(EXIT_FEE_BUDGET_SECONDS),
            whole_read: std::time::Duration::from_secs(EXIT_READ_TIMEOUT_SECONDS),
        }
    }
}

/// Whether a failed call's stated reason is the node answering with an RPC error that is
/// not a revert, as `classify_quote_call` words it. That is what a node says when it has
/// not yet seen the block the read is pinned to ("header not found"), and asking again a
/// moment later is what the retries are for. An HTTP 429, a timeout or a transport failure
/// is not this: asking a throttled or stalled endpoint again only adds requests. Pure.
pub(crate) fn is_node_error_answer(why: &str) -> bool {
    why.starts_with("the RPC answered with error ") || why.starts_with("the RPC answered with an error")
}

/// One `eth_call` of an exit read at the read's block. `budget` covers the call and every
/// attempt of it. It is asked again, up to `attempts` times in all, only when the node
/// answered with an RPC error that is not a revert. A revert is the contract's answer; a
/// 429, a timeout or a transport failure is stated once and not asked again.
async fn exit_eth_call(
    client: &Client,
    rpc_url: &str,
    to: &str,
    data: &str,
    block_hex: &str,
    budget: std::time::Duration,
    attempts: u32,
) -> std::result::Result<String, QuoteCallFailure> {
    let deadline = tokio::time::Instant::now() + budget;
    let mut asked = 0u32;
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return Err(QuoteCallFailure::NoAnswer("the quote request timed out".to_string()));
        }
        let answer = quote_eth_call(client, rpc_url, to, data, block_hex, left, 1).await;
        asked += 1;
        match &answer {
            Err(QuoteCallFailure::NoAnswer(why)) if asked < attempts && is_node_error_answer(why) => {
                tokio::time::sleep(std::time::Duration::from_millis(EXIT_RETRY_BACKOFF_MS << (asked - 1).min(8))).await;
            }
            _ => return answer,
        }
    }
}

/// The fee, in percent, of every hop whose fee is not fixed, for the routes each place
/// reports at each amount: all read at once inside `budgets.fees`, each pool once. A fee
/// not read in time, or whose read failed, is left out and shown as "not read".
async fn read_exit_fees(
    client: &Client,
    rpc_url: &str,
    hops: Vec<ExitHop>,
    block_hex: &str,
    budgets: &ExitBudgets,
) -> HashMap<String, String> {
    let mut fees: HashMap<String, String> = HashMap::new();
    let mut reads = tokio::task::JoinSet::new();
    let request_timeout = budgets.quote_request.min(budgets.fees);
    let mut asked: Vec<String> = Vec::new();
    for hop in hops {
        let key = hop.pool.to_lowercase();
        if matches!(hop.fee, ExitFee::Table(HopFee::Fixed(_))) || asked.contains(&key) {
            continue;
        }
        asked.push(key.clone());
        let (client, rpc_url, block_hex) = (client.clone(), rpc_url.to_string(), block_hex.to_string());
        reads.spawn(async move {
            let fee = match hop.fee {
                ExitFee::Table(fee) => {
                    let spec = HopSpec { pool: hop.pool, kind: hop.kind, token_in: hop.token_in, token_out: hop.token_out, fee };
                    read_hop_fee(&client, &rpc_url, &spec, &block_hex, request_timeout).await
                }
                ExitFee::AerodromeV2Factory => {
                    let data = factory_get_fee_calldata(hop.pool);
                    quote_eth_call(&client, &rpc_url, AERODROME_V2_POOL_FACTORY, &data, &block_hex, request_timeout, 1)
                        .await
                        .ok()
                        .and_then(|hex| decode_small_word(&hex))
                        .map(fee_pct_from_bps)
                }
            };
            (key, fee)
        });
    }
    let deadline = tokio::time::Instant::now() + budgets.fees;
    loop {
        match tokio::time::timeout_at(deadline, reads.join_next()).await {
            Ok(Some(Ok((key, Some(fee))))) => {
                fees.insert(key, fee);
            }
            Ok(Some(Ok((_, None)))) => {}
            Ok(Some(Err(e))) => tracing::warn!("Exit fee read task failed: {e}"),
            Ok(None) => break,
            Err(_) => break,
        }
    }
    fees
}

/// One read: the latest block's header; at that block the wallet's NOCK, the reference
/// pool's mid, the NOCK supply and the v2 pool's reserves; then every route at each
/// amount, `EXIT_QUOTES_AT_ONCE` calls at a time; then the fees of the routes reported.
/// Every `eth_call` names that one block. Never an error: what could not be read is said
/// in the result, in words. A transport error's own text is never used (it can carry the
/// RPC URL and its key).
pub(crate) async fn fetch_exit_quotes_within(
    client: &Client,
    rpc_url: &str,
    inputs: &ExitReadInputs,
    budgets: &ExitBudgets,
) -> ExitQuotes {
    let generated_at = inputs.snapshot_generated_at.clone();
    let block = tokio::time::timeout(budgets.block_read, latest_block(client, rpc_url)).await.ok().flatten();
    let Some((block_number, block_time)) = block else {
        return exit_quotes_unavailable("the latest block could not be read, so nothing was quoted", generated_at);
    };
    let block_hex = format!("0x{block_number:x}");

    // The wallet's NOCK at this block is the amount one swap could sell: the snapshot's
    // figure may be hours old. With it come the three reads that put the quotes in
    // proportion. All four at once.
    let side = |to: &'static str, data: String| {
        let (client, rpc_url, block_hex) = (client.clone(), rpc_url.to_string(), block_hex.clone());
        let (budget, attempts) = (budgets.side_request, budgets.attempts);
        async move { exit_eth_call(&client, &rpc_url, to, &data, &block_hex, budget, attempts).await }
    };
    let (balance, slot0, supply, reserves) = tokio::join!(
        side(NOCK_BASE, balance_of_calldata(&inputs.wallet)),
        side(UNISWAP_V4_STATE_VIEW_BASE, state_view_slot0_calldata(UNISWAP_V4_USDC_NOCK_3PCT_ID)),
        side(NOCK_BASE, ERC20_TOTAL_SUPPLY.to_string()),
        side(AERODROME_V2_USDC_NOCK, POOL_GET_RESERVES.to_string()),
    );
    let Some(wallet_raw) = balance.ok().and_then(|hex| decode_small_word(&hex)) else {
        return exit_quotes_unavailable(
            &format!("the wallet's NOCK balance could not be read at block {block_number}, so nothing was quoted"),
            generated_at,
        );
    };
    let sizes = exit_sizes(wallet_raw, floor_delta_at_block(inputs, wallet_raw));
    if sizes.is_empty() {
        return exit_quotes_unavailable(
            &format!("the wallet holds no NOCK at block {block_number}, so there is nothing one swap could sell"),
            generated_at,
        );
    }
    let side_reads = ExitSideReads {
        mid: slot0.ok().and_then(|hex| mid_from_slot0(&hex)),
        total_supply_raw: supply.ok().and_then(|hex| decode_small_word(&hex)),
        reserves_raw: reserves.ok().and_then(|hex| {
            let clean = hex.trim_start_matches("0x");
            Some((decode_small_word(clean.get(..64)?)?, decode_small_word(clean.get(64..128)?)?))
        }),
    };

    // Every route at every amount, at the same block, a few at a time. A route whose
    // task does not report back stays "unavailable"; it is never dropped from the list.
    let table = exit_route_table();
    let mut outcomes: Vec<Vec<ExitOutcome>> =
        sizes.iter().map(|_| vec![ExitOutcome::Unavailable("the quote did not complete".to_string()); table.len()]).collect();
    let at_once = Arc::new(tokio::sync::Semaphore::new(EXIT_QUOTES_AT_ONCE));
    let mut calls = tokio::task::JoinSet::new();
    for (s, (_, nock_in)) in sizes.iter().enumerate() {
        for (r, route) in table.iter().enumerate() {
            let (client, rpc_url, block_hex, route, nock_in) = (client.clone(), rpc_url.to_string(), block_hex.clone(), route.clone(), *nock_in);
            let (budget, attempts, at_once) = (budgets.quote_request, budgets.attempts, at_once.clone());
            calls.spawn(async move {
                // The budget of a call starts when its turn comes, not while it waits.
                let _turn = at_once.acquire_owned().await;
                let (to, data) = exit_quote_request(&route, nock_in);
                let answer = exit_eth_call(&client, &rpc_url, to, &data, &block_hex, budget, attempts).await;
                (s, r, exit_outcome(&route, answer))
            });
        }
    }
    while let Some(joined) = calls.join_next().await {
        match joined {
            Ok((s, r, outcome)) => outcomes[s][r] = outcome,
            Err(e) => tracing::warn!("Exit quote task failed: {e}"),
        }
    }

    // The quotes are in hand. The fees of the routes each place reports are read
    // together, once per pool, inside their own short budget.
    let mut reported_hops: Vec<ExitHop> = Vec::new();
    for outcomes in &outcomes {
        for venue in EXIT_PLACES {
            if let Some(i) = most_usdc_route(&table, outcomes, venue) {
                reported_hops.extend(table[i].hops.iter().cloned());
            }
        }
    }
    let fees = read_exit_fees(client, rpc_url, reported_hops, &block_hex, budgets).await;
    let sized: Vec<(&str, u128, Vec<ExitOutcome>)> =
        sizes.iter().zip(outcomes).map(|((id, nock_in), outcomes)| (*id, *nock_in, outcomes)).collect();
    assemble_exit_quotes((block_number, block_time), generated_at, wallet_raw, &sized, &side_reads, &fees)
}

// ---------------- REST: latest and refresh ----------------

/// The exit quotes the worker holds, when the next read may start, and whether one is
/// running. Memory only: nothing here is stored, hashed or put in a snapshot.
#[derive(Default)]
pub(crate) struct ExitState {
    /// The answer held. A read that reached a block is never replaced by an attempt that
    /// reached none (`hold`).
    pub(crate) quotes: std::sync::Mutex<Option<ExitQuotes>>,
    /// No read starts before this instant. None: one may start now.
    pub(crate) not_before: std::sync::Mutex<Option<std::time::Instant>>,
    /// True while a read's own task is running.
    pub(crate) reading: std::sync::atomic::AtomicBool,
}

impl ExitState {
    pub(crate) fn held(&self) -> Option<ExitQuotes> {
        self.quotes.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// Keep `quotes` as the held answer, unless it reached no block and a read that did
    /// reach one is held: figures that were read stay until a newer read replaces them,
    /// whatever a later attempt fails on. Returns whether it was kept.
    pub(crate) fn hold(&self, quotes: &ExitQuotes) -> bool {
        let mut held = self.quotes.lock().unwrap_or_else(|p| p.into_inner());
        let keeps_the_earlier_read = quotes.block_number.is_none() && held.as_ref().is_some_and(|h| h.block_number.is_some());
        if !keeps_the_earlier_read {
            *held = Some(quotes.clone());
        }
        !keeps_the_earlier_read
    }

    /// Take the refresh slot and mark a read as running, in one step, so a second tap can
    /// never find the slot taken and no read running. None: the read may start. Some: the
    /// time left to wait.
    fn begin_read(&self, now: std::time::Instant) -> Option<std::time::Duration> {
        let mut slot = self.not_before.lock().unwrap_or_else(|p| p.into_inner());
        let wait = claim_exit_refresh(&mut slot, now);
        if wait.is_none() {
            self.reading.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        wait
    }

    /// After an attempt that reached no block (at most the header and the four side
    /// reads were asked): the next read may start `EXIT_RETRY_AFTER_NO_BLOCK_SECONDS`
    /// from `now` rather than a whole cooldown after the attempt began.
    fn shorten_wait(&self, now: std::time::Instant) {
        let mut slot = self.not_before.lock().unwrap_or_else(|p| p.into_inner());
        let sooner = now + std::time::Duration::from_secs(EXIT_RETRY_AFTER_NO_BLOCK_SECONDS);
        if slot.is_some_and(|until| sooner < until) {
            *slot = Some(sooner);
        }
    }

    /// What a tap inside the wait is answered with: the held read, marked; or, while a
    /// read is running and none that reached a block is held, that one is under way.
    fn answer_in_the_wait(&self, snapshot_generated_at: Option<String>) -> ExitQuotes {
        let reading = self.reading.load(std::sync::atomic::Ordering::SeqCst);
        let mut answer = match self.held() {
            Some(held) if held.block_number.is_some() || !reading => held,
            _ if reading => exit_quotes_without_a_read("not_read", xt::EXIT_READ_UNDER_WAY_DETAIL, snapshot_generated_at),
            _ => exit_quotes_without_a_read("not_read", xt::EXIT_NOT_READ_DETAIL, snapshot_generated_at),
        };
        answer.cooldown = true;
        answer
    }
}

/// Clears `ExitState.reading` when the read's task ends, however it ends.
pub(crate) struct ReadingDone(pub(crate) Arc<AppState>);

impl Drop for ReadingDone {
    fn drop(&mut self) {
        self.0.exit.reading.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Minimum time between two reads of the exit quotes. One read is 26 RPC requests in the
/// recorded read and 29 at most when every request answers; inside the window the read
/// already held is the answer.
pub(crate) const EXIT_REFRESH_COOLDOWN_SECONDS: u64 = 60;
/// The wait after an attempt that reached no block: nothing was quoted, so a whole
/// cooldown would only keep the viewer from asking again, while no wait at all would let
/// each tap send its handful of requests to an endpoint that is already failing.
pub(crate) const EXIT_RETRY_AFTER_NO_BLOCK_SECONDS: u64 = 10;

/// Take the exit refresh slot: None when a read may start now (and no other may for
/// `EXIT_REFRESH_COOLDOWN_SECONDS` from `now`), or the time left to wait. Its own slot:
/// the tranche quotes' refresh (`AppState.quote_refresh_at`) neither blocks it nor is
/// blocked by it. Pure.
pub(crate) fn claim_exit_refresh(slot: &mut Option<std::time::Instant>, now: std::time::Instant) -> Option<std::time::Duration> {
    if let Some(until) = *slot {
        let left = until.saturating_duration_since(now);
        if !left.is_zero() {
            return Some(left);
        }
    }
    *slot = Some(now + std::time::Duration::from_secs(EXIT_REFRESH_COOLDOWN_SECONDS));
    None
}

/// The body as it is served at `now`: with the read's age on the worker's own clock. Pure.
pub(crate) fn served_at(mut quotes: ExitQuotes, now: DateTime<Utc>) -> ExitQuotes {
    quotes.age_seconds = quotes
        .quoted_at
        .as_deref()
        .and_then(|at| DateTime::parse_from_rfc3339(at).ok())
        .map(|at| (now - at.with_timezone(&Utc)).num_seconds().max(0));
    quotes
}

fn no_store(quotes: ExitQuotes) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert("cache-control", axum::http::HeaderValue::from_static("no-store"));
    let body = serde_json::to_value(served_at(quotes, Utc::now())).unwrap_or(serde_json::Value::Null);
    (StatusCode::OK, headers, Json(body)).into_response()
}

/// GET /v1/exit/quotes/latest: the exit quotes the worker holds, from memory. It makes no
/// call and quotes nothing; before any read it says `not_read`. Never cached.
pub(crate) async fn latest_exit_quotes_handler(Extension(state): Extension<Arc<AppState>>) -> Response {
    no_store(state.exit.held().unwrap_or_else(exit_quotes_not_read))
}

/// POST /v1/exit/quotes/refresh: read the exit quotes at the latest block, for a
/// signed-in viewer. No body is read and no parameter exists: the amounts are the
/// wallet's NOCK at the block and, while a floor is set, the NOCK above it.
pub(crate) async fn refresh_exit_quotes_handler(Extension(state): Extension<Arc<AppState>>, headers: HeaderMap) -> Response {
    let rpc_url = request_rpc_url(&state.config.alchemy_api_keys);
    refresh_exit_quotes(&state, &headers, rpc_url.as_deref()).await
}

/// The refresh, with the RPC endpoint stated by the caller (tests replay recorded answers
/// from a local server) and the default budgets.
pub(crate) async fn refresh_exit_quotes(state: &Arc<AppState>, headers: &HeaderMap, rpc_url: Option<&str>) -> Response {
    refresh_exit_quotes_within(state, headers, rpc_url, ExitBudgets::default()).await
}

/// "30 seconds", or milliseconds for a limit a test shortened. Pure.
fn limit_words(limit: std::time::Duration) -> String {
    if limit.subsec_millis() == 0 {
        format!("{} seconds", limit.as_secs())
    } else {
        format!("{} ms", limit.as_millis())
    }
}

/// The refresh. In order: the session, the snapshot, the wallet's NOCK, the RPC key, the
/// wait between reads, the read.
///
/// The read runs in its own task, as a requested cycle does (api.rs, issue #134): a
/// client that goes away mid-read (a phone that sleeps, a reload, a proxy closing the
/// request) drops this handler, never the read. Its requests were sent, so its answer is
/// held for the next GET, and the slot it took says a read is running only while one is.
pub(crate) async fn refresh_exit_quotes_within(state: &Arc<AppState>, headers: &HeaderMap, rpc_url: Option<&str>, budgets: ExitBudgets) -> Response {
    // A read costs RPC requests: only a signed-in viewer may ask for one.
    if !request_has_session(state, headers) {
        return sign_in_required();
    }
    let inputs = {
        let latest = state.latest_snapshot.lock().await;
        match latest.as_ref() {
            None => {
                return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "error": "NO_SNAPSHOT", "detail": xt::EXIT_NO_SNAPSHOT_DETAIL })))
                    .into_response()
            }
            Some(env) => exit_read_inputs(env, state.config.tracked_wallets.first().map(String::as_str).unwrap_or_default()),
        }
    };
    // An amount the snapshot does not state is unknown, and is refused as unknown: it is
    // never read as zero.
    match inputs.snapshot_wallet_raw {
        None => {
            return (StatusCode::CONFLICT, Json(json!({ "error": "WALLET_NOCK_NOT_REPORTED", "detail": xt::EXIT_WALLET_NOCK_UNKNOWN_DETAIL })))
                .into_response()
        }
        Some(0) => {
            return (StatusCode::CONFLICT, Json(json!({ "error": "NO_WALLET_NOCK", "detail": xt::EXIT_NO_WALLET_NOCK_DETAIL }))).into_response()
        }
        Some(_) => {}
    }
    // Without a wallet or an RPC key nothing can be read, and saying so costs nothing:
    // it does not take the slot.
    let rpc_url = match rpc_url {
        Some(url) if !inputs.wallet.trim().is_empty() => url.to_string(),
        other => {
            let why = if other.is_some() { "no tracked wallet is configured" } else { "no RPC key is configured" };
            return no_store(not_reached(state, exit_quotes_unavailable(why, inputs.snapshot_generated_at.clone())));
        }
    };
    // Inside the wait the answer is what is held, marked as such.
    if state.exit.begin_read(std::time::Instant::now()).is_some() {
        return no_store(state.exit.answer_in_the_wait(inputs.snapshot_generated_at.clone()));
    }
    let generated_at = inputs.snapshot_generated_at.clone();
    let read = {
        let state = state.clone();
        tokio::spawn(async move {
            let _done = ReadingDone(state.clone());
            let read = tokio::time::timeout(budgets.whole_read, fetch_exit_quotes_within(&state.http_client, &rpc_url, &inputs, &budgets)).await;
            let quotes = match read {
                Ok(quotes) => {
                    if quotes.block_number.is_none() {
                        state.exit.shorten_wait(std::time::Instant::now());
                    }
                    quotes
                }
                // Abandoned: its requests may all have been sent, so the whole wait stands.
                Err(_) => exit_quotes_unavailable(
                    &format!("the read took longer than {} and was abandoned", limit_words(budgets.whole_read)),
                    inputs.snapshot_generated_at.clone(),
                ),
            };
            not_reached(&state, quotes)
        })
    };
    no_store(read_task_outcome(state, read.await, generated_at))
}

/// What the viewer who asked is told once the read's task has ended: its answer, or, when
/// the task stopped without one (a panic), that in words. The slot it took stands, and
/// `ReadingDone` has already said that no read is running.
pub(crate) fn read_task_outcome(
    state: &Arc<AppState>,
    joined: std::result::Result<ExitQuotes, tokio::task::JoinError>,
    snapshot_generated_at: Option<String>,
) -> ExitQuotes {
    match joined {
        Ok(quotes) => quotes,
        Err(_) => not_reached(state, exit_quotes_unavailable("the read stopped before it answered, so nothing was quoted", snapshot_generated_at)),
    }
}

/// Hold `quotes` and give back what the viewer who asked is told. An attempt that reached
/// no block while an earlier read is held is answered with its own reason, and with the
/// statement that the earlier read is still the one held.
fn not_reached(state: &Arc<AppState>, mut quotes: ExitQuotes) -> ExitQuotes {
    if !state.exit.hold(&quotes) {
        let why = quotes.detail.take().unwrap_or_default();
        quotes.detail = Some(format!("{why}. {}", xt::EXIT_EARLIER_READ_KEPT));
    }
    quotes
}

/// The text of the `get_exit_preview` MCP tool on the HTTP transport: the snapshot block
/// and whatever quotes are held. It takes no client and reads nothing.
pub(crate) fn exit_preview_mcp_text(data: &serde_json::Value, held: Option<ExitQuotes>, now: DateTime<Utc>) -> String {
    let quotes = serde_json::to_value(held.unwrap_or_else(exit_quotes_not_read)).unwrap_or(serde_json::Value::Null);
    xt::exit_preview_text(data, Some(&quotes), now)
}
