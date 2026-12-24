// The ladder shape's rung rows are one json! literal each, past the default limit.
#![recursion_limit = "256"]

use anyhow::Result;
use axum::{
    extract::Extension,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, TimeZone, Utc};
use config::Config;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;
mod evm;
use evm::*;
mod calldata;
use calldata::*;
mod contracts;
use contracts::*;
mod mcp_text;
mod reserve_text;
use mcp_text::*;
mod plan;
use plan::*;
mod plan_rules;
use plan_rules::*;
mod plan_rules_text;
mod market;
use market::*;
mod notify;
use notify::*;
mod rpc;
use rpc::*;
mod adapters;
use adapters::*;
mod valuation;
use valuation::*;
mod onchain;
use onchain::*;
mod lp_rebuild;
use lp_rebuild::*;
mod advice;
use advice::*;
mod ledger;
use ledger::*;
mod harvest_principal;
use harvest_principal::*;
mod gauge_reward;
use gauge_reward::*;
mod ingest;
use ingest::*;
mod api;
use api::*;
mod claims;
use claims::*;
mod mcp_http;
mod presence;
use presence::*;
mod quiet;
use quiet::*;
use mcp_http::*;
mod aero_rewards;
use aero_rewards::*;
mod aero_text;
use aero_text::*;
mod fill_verify;
use fill_verify::*;
mod fill_detection;
use fill_detection::*;
mod fill_text;
use fill_text::*;
mod route_quotes;
use route_quotes::*;
mod quote_text;
use quote_text::*;
mod cost_basis;
use cost_basis::*;
mod cost_basis_text;
use cost_basis_text::*;
mod rewards;
use rewards::*;
mod reward_text;
use reward_text::*;
mod closed;
use closed::*;
mod closed_text;
use closed_text::*;
mod floor_breach;
use floor_breach::*;
mod floor_breach_text;
mod ladder;
use ladder::*;
mod ladder_text;
mod ladder_track;
use ladder_track::*;
mod ladder_track_text;
mod fee_yield;
use fee_yield::*;
mod mint_math;
mod ladder_suggest;
use ladder_suggest::*;
mod ladder_suggest_text;
mod tracked;
use tracked::*;
mod position_detect;
use position_detect::*;
mod position_detect_text;
mod ladder_maintenance;
use ladder_maintenance::*;
mod events;
use events::*;
mod ladder_profile;
use ladder_profile::*;
mod events_text;
mod bet_suggest;
use bet_suggest::*;
mod bet_suggest_text;
mod bet_detect;
use bet_detect::*;
mod bet_field;
use bet_field::*;
mod exit_text;
mod exit_quotes;
use exit_quotes::*;
mod below_bottom;
use below_bottom::*;
mod below_bottom_text;
mod reserve_path;
mod history;
mod history_store;
mod history_read;
use history_read::*;
mod structural_channels;
use structural_channels::*;
#[allow(dead_code)] // staged (#188): v4_withdrawal and v4_deposit use its receipt helpers; the records read calls the rest later in v0.13.0
mod records;
#[allow(dead_code)] // staged (#188), as above; they use the reading of one liquidity change
mod records_range;
mod v4_withdrawal;
use v4_withdrawal::*;
mod v4_deposit;
use v4_deposit::*;

// ============================================================
// Configuration
// ============================================================

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct OperatorProfile {
    #[serde(default = "default_treasury_floor")]
    pub treasury_floor_nock: f64,
    /// How far below the floor the stack may fall if every LP range sold all its NOCK,
    /// in basis points of the floor (operator decision, 2026-11-14). A range sells
    /// gradually as price rises, so the operator accepts placing a little more NOCK in
    /// LP than sits above the floor, to trade more and earn fees. 0 = none.
    #[serde(default)]
    pub lp_floor_tolerance_bps: u32,
    #[serde(default = "default_tax_reserve_ratio")]
    pub tax_reserve_ratio: f64,
    #[serde(default = "default_target_weights")]
    pub target_weights_bps: TargetWeightsBps,
    /// The standing protected cash reserve in USDC (#162, operator decision 2026-11-20):
    /// dry powder kept for buying lower after a drawdown. Measured on the stable balance
    /// a NOCK dip can draw on: wallet USDC plus USDC inside NOCK-pair LP (moving USDC into
    /// a NOCK range does not consume it; buying NOCK outright does). Gas-side ETH/USDC
    /// ranges are left out (#151). No dry powder is reported above it and no plan buy
    /// draws below it. Unset = no rule, never a default.
    #[serde(default)]
    pub cash_reserve_usdc: Option<f64>,
    /// The bottom of the operator's NOCK ladder zone in USD per NOCK (operator
    /// decision, 2026-11-20; #166 rungs and #168): a ladder buys from spot down to
    /// here, and the standing reserve is for prices below it. The ladder simulator and
    /// the ladder suggestion read the reserve gate at the lower of the deepest rung's
    /// bottom and this price, so a ladder that stops above it cannot recruit the
    /// reserve kept for prices below it. Positive and finite; anything else is
    /// reported as invalid (never a cycle failure). Unset = no rule and no ladder is
    /// sized by the suggestion, never a default.
    #[serde(default)]
    pub ladder_bottom_usd: Option<f64>,
    /// The operator's ladder shape (operator decision, 2026-11-20), ordered from the top
    /// down: each rung's role, its share of the ladder's USDC and its bottom. The first
    /// rung's top is the usable tick at or below spot; each later rung's top is the rung
    /// above's bottom. Shares are above 0 and sum to 1, bottoms strictly decrease, and
    /// the last bottom is at or above `ladder_bottom_usd` when that is set. An invalid
    /// shape is a configuration error, stated in every snapshot; never completed with a
    /// default. Unset = no shape.
    #[serde(default)]
    pub ladder_rungs: Option<Vec<LadderRungConfig>>,
    /// The ladder's maintenance restraint (#169, operator decision 2026-11-21: the software
    /// needs an explicit restraint model of its own). Every key has no default: a rule whose settings are not all set is off,
    /// and the snapshot names the settings that turn it on. Unset = every rule off.
    #[serde(default)]
    pub ladder_maintenance: Option<LadderMaintenanceConfig>,
    /// WETH/NOCK bets (#181, operator decisions 2026-11-21): a small two-sided range in one
    /// Aero CL WETH/NOCK pool around the price, staked for AERO, suggested only while no
    /// bet is in range. Every key is the operator's own and has no default; a missing or
    /// invalid key is named on the card and nothing is sized. Unset = no bet card.
    #[serde(default)]
    pub nock_bets: Option<NockBetsConfig>,
    /// Below the ladder bottom (#198, operator decisions 2026-12-06): the alert while spot
    /// NOCK/USD is under `ladder_bottom_usd`, the doubled LP tranche rebuild, the buy with
    /// the USDC saved by waiting and the descriptive market signals. Every key has no
    /// default: a rule whose settings are not all set is off, and the snapshot names the
    /// missing ones. Unset = no block in the snapshot.
    #[serde(default)]
    pub below_bottom: Option<BelowBottomConfig>,
    /// The structural channels' break rule (#200, operator decision 2026-12-15): when a
    /// channel on NOCK's hourly closes ends and the next one starts. Both keys have no
    /// default: the rule is off until both are set, and then no close is compared with a
    /// band. It is drawn and published only: no event, no push, never the directive.
    #[serde(default)]
    pub structural_channels: Option<StructuralChannelsConfig>,
}

/// `operator_profile.structural_channels` (#200). No key has a default: NockNock never
/// fills one in. Validated in structural_channels.rs; an invalid value leaves the rule off
/// and is stated in `derived_metrics.structural_channels.break_rule`, never a cycle failure.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq)]
pub struct StructuralChannelsConfig {
    /// How many standard deviations from the mean of the 20 closes ending at a close that
    /// close must be beyond to be outside the band. A number above 0.
    #[serde(default)]
    pub band_sigma: Option<f64>,
    /// How many hourly closes in a row, on the same side and each one hour after the one
    /// before, must be outside the band to end the channel. A whole number of 1 or more.
    #[serde(default)]
    pub closes_outside: Option<i64>,
}

/// `operator_profile.below_bottom` (#198). No key has a default: NockNock never fills one
/// in. Validated in below_bottom.rs; an invalid value turns its rule off and is stated,
/// never a cycle failure.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq)]
pub struct BelowBottomConfig {
    /// alert: hours NOCK must stay at or above `ladder_bottom_usd`, without a break, before
    /// the next crossing below it is pushed again. 0 or more.
    #[serde(default)]
    pub rearm_hours_above: Option<f64>,
    /// double: the multiple of the usual LP tranche suggestion while NOCK is below the
    /// bottom and NOCK LP holds nothing. 1 or more.
    #[serde(default)]
    pub lp_multiplier: Option<f64>,
    /// double and buy: whether the standing reserve (`cash_reserve_usdc`) may fund them
    /// below the bottom. true or false.
    #[serde(default)]
    pub reserve_funds_below_bottom: Option<bool>,
    /// signals: the window of hourly closes, in hours. Above 0.
    #[serde(default)]
    pub lookback_hours: Option<f64>,
    /// signals, falling knife: NOCK made a new `lookback_hours` low within this many hours.
    /// Above 0.
    #[serde(default)]
    pub knife_new_low_hours: Option<f64>,
    /// signals, a bottom may be in: NOCK made no new low for at least this many hours. 0 or more.
    #[serde(default)]
    pub bottom_no_new_low_hours: Option<f64>,
    /// signals, a bottom may be in: ETH at least this many percent above its own lookback
    /// low. 0 or more.
    #[serde(default)]
    pub bottom_market_min_rebound_pct: Option<f64>,
    /// signals, a bottom may be in: ETH within this many percent of its high since that
    /// low. 0 or more.
    #[serde(default)]
    pub bottom_market_max_fade_pct: Option<f64>,
    /// signals, a bottom may be in: NOCK at most this many percent above its lookback low.
    /// 0 or more.
    #[serde(default)]
    pub bottom_nock_max_above_low_pct: Option<f64>,
    /// re-anchor (2.16.0): the least room below spot, in percent of spot, a concentrated
    /// USDC/NOCK range must keep for the double to deposit into it. Room below spot is
    /// 1 − range bottom / spot; a range out of range below its bottom has none. Under it,
    /// the doubled deposit for that range opens a new position placed at the range's own
    /// ratio to `ladder_bottom_usd`, moved to spot. 0 or more and under 100.
    #[serde(default)]
    pub min_room_below_pct: Option<f64>,
}

/// `operator_profile.nock_bets` (#181). No key has a default: NockNock never fills one in.
/// Validated in bet_suggest.rs; an invalid value is stated on the card, never a cycle failure.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq)]
pub struct NockBetsConfig {
    /// The Aero CL (Slipstream) WETH/NOCK pool the bets go in, by address. Checked every
    /// cycle against the chain (its factory, position manager, tokens and gauge).
    #[serde(default)]
    pub pool: Option<String>,
    /// The total value of one bet in USD, both sides at the pool's price. Above 0.
    #[serde(default)]
    pub bet_usd: Option<f64>,
    /// How far each side of the range reaches from the pool's tick, in ticks; the ends are
    /// rounded to the pool's tick spacing. Above 0. Set this or `width_pct`, not both.
    #[serde(default)]
    pub width_ticks: Option<i32>,
    /// The same reach as a percent of the price (4 for the app's own +/-4% preset). Above 0
    /// and below 100. Set this or `width_ticks`, not both.
    #[serde(default)]
    pub width_pct: Option<f64>,
    /// ETH (wallet ETH plus WETH) kept for gas: only what is above it may fund a bet's ETH
    /// side (OPERATOR_GUIDANCE section 12, amended 2026-11-21 for bets only). 0 or more.
    #[serde(default)]
    pub gas_floor_eth: Option<f64>,
    /// Levels of the bet field's heavy-side share, in percent (#196): an event is stated, and
    /// pushed, when the field's NOCK or WETH share crosses one of them, either way, between
    /// the previous snapshot and this one. Each above 50 and at most 100, ascending, no
    /// duplicates. No default: unset or empty means no rule and no event. Read on the whole
    /// field only, never per bet. It gates nothing; an invalid list is stated in
    /// `derived_metrics.bet_suggestion.heavy_side`.
    #[serde(default)]
    pub heavy_side_levels_pct: Option<Vec<f64>>,
}

/// `operator_profile.ladder_maintenance` (#169): the restraint gates of the ladder's
/// maintenance suggestions. Every value is the operator's own, never a default. Validated
/// in ladder_maintenance.rs; an invalid value turns its rule off and is stated, never a
/// cycle failure and never replaced by a number of NockNock's.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq)]
pub struct LadderMaintenanceConfig {
    /// near rung: hours it must sit out of range above (holding only USDC) before a move is
    /// stated. 0 or more.
    #[serde(default)]
    pub min_hours_out_of_range: Option<f64>,
    /// every rule: hours after the rung's deposit (the last action) and after the last
    /// suggestion for it cleared, before another is stated. 0 or more.
    #[serde(default)]
    pub cooldown_hours: Option<f64>,
    /// every rule, percent: a move is stated only when the pool price is at least this far
    /// above the near rung's top, and stays until the price is back in its range; a pull
    /// stays until the price falls this far below its recovery point. 0 or more.
    #[serde(default)]
    pub hysteresis_pct: Option<f64>,
    /// near rung: the move's gas must be repaid by at most this many days of in-range fees
    /// at the pool's measured rate. Above 0.
    #[serde(default)]
    pub max_gas_payback_days: Option<f64>,
    /// deep rung: the share of its USDC converted to NOCK (the most seen) before a pull is
    /// stated. Above 0 and at most 1.
    #[serde(default)]
    pub deep_pull_fill_fraction: Option<f64>,
    /// deep rung, percent: how far the pool price must recover above the lowest price seen
    /// while it held NOCK before a pull is stated. Above 0.
    #[serde(default)]
    pub deep_pull_recovery_pct: Option<f64>,
}

/// One rung of `operator_profile.ladder_rungs`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct LadderRungConfig {
    /// cap | near | deep. A cap is the first rung, at most one: the tick band containing
    /// spot, holding the LP NOCK budget.
    pub rung: String,
    /// near and deep: its share of the ladder's USDC left after the cap, above 0 and at
    /// most 1. A cap takes none.
    #[serde(default)]
    pub share: Option<f64>,
    /// near and deep: its bottom, USD per NOCK. A cap takes none.
    #[serde(default)]
    pub low_usd: Option<f64>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct TargetWeightsBps {
    #[serde(default = "default_treasury_bps")]
    pub treasury: i32,
    #[serde(default = "default_uniswap_lp_bps")]
    pub uniswap_lp: i32,
    #[serde(default = "default_cash_bps")]
    pub cash: i32,
}

/// No floor unless the operator sets one (v0.5.1). A floor is the operator's own number;
/// 0 means "no floor rule", never someone else's 100,000.
fn default_treasury_floor() -> f64 { 0.0 }
/// No virtual tax reserve unless the operator sets a ratio (v0.5.1, D14): 0 = no rule.
fn default_tax_reserve_ratio() -> f64 { 0.0 }
/// Target weights are the operator's own numbers (v0.5.1, D6): 0 = no target, reported
/// as `no_target` and never used to size anything.
fn default_treasury_bps() -> i32 { 0 }
fn default_uniswap_lp_bps() -> i32 { 0 }
fn default_cash_bps() -> i32 { 0 }
fn default_target_weights() -> TargetWeightsBps {
    // v2.0.0: the Aerodrome tranche was liquidated (2026-10-23); the LP target is now
    // the aggregate across all tracked Uniswap positions. Legacy configs carrying
    // `aerodrome_lp` / `uniswap_v4_lp` keys still parse (unknown fields are ignored).
    TargetWeightsBps {
        treasury: default_treasury_bps(),
        uniswap_lp: default_uniswap_lp_bps(),
        cash: default_cash_bps(),
    }
}

impl Default for OperatorProfile {
    fn default() -> Self {
        Self {
            treasury_floor_nock: default_treasury_floor(),
            lp_floor_tolerance_bps: 0,
            tax_reserve_ratio: default_tax_reserve_ratio(),
            target_weights_bps: default_target_weights(),
            cash_reserve_usdc: None,
            ladder_bottom_usd: None,
            ladder_rungs: None,
            ladder_maintenance: None,
            nock_bets: None,
            below_bottom: None,
            structural_channels: None,
        }
    }
}

/// One operator-tracked LP position (v2.0.0). Identifiers come from the Phase-1
/// RPC discovery (see ONCHAIN_INTEGRATION.md §5) and are NEVER guessed at runtime.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct PositionConfig {
    pub id: String,
    /// "uniswap-v4" | "uniswap-v3" | "aerodrome" (volatile x*y=k pool, full range) |
    /// "aerodrome-cl" (Aero concentrated-liquidity NFT, staked or not; v0.6.0, #91).
    /// Any other value is a configuration error (adapters::validate_positions_config).
    pub protocol: String,
    #[serde(default = "default_network")]
    pub network: String,
    /// Position NFT id (Uniswap, aerodrome-cl). Unused for aerodrome, whose position is
    /// an LP-token balance in `pool_address`.
    #[serde(default)]
    pub nft_id: u64,
    /// aerodrome only: swap fee in basis points, for display (default 30 = 0.30%).
    #[serde(default)]
    pub fee_bps: Option<u32>,
    /// aerodrome: the pool's gauge. LP tokens staked there (the aero.xyz app stakes
    /// on deposit) are added to the wallet's own balance; without it a staked position
    /// reads as empty.
    /// aerodrome-cl: optional. The gauge is read from the pool itself; when this is set
    /// it must match, or the cycle fails with a configuration error.
    #[serde(default)]
    pub gauge_address: Option<String>,
    /// Where the operator adds liquidity to this position, when the default link is
    /// wrong (for example a pool on the new Aero app:
    /// https://app.aero.xyz/deposit/8453-<pool address>).
    #[serde(default)]
    pub deposit_url: Option<String>,
    /// v4: bytes32 poolId. Unused for v3 (pool comes from the NPM decode).
    #[serde(default)]
    pub pool_id: Option<String>,
    /// v3: the canonical NonfungiblePositionManager for the network.
    /// aerodrome-cl: the Aero CL (Slipstream) position manager that minted the NFT.
    #[serde(default)]
    pub npm_address: Option<String>,
    /// v3, aerodrome, aerodrome-cl: pool contract address (v3: pre-resolved via factory
    /// getPool; aerodrome-cl: checked each cycle against the NFT's tokens and tick spacing).
    #[serde(default)]
    pub pool_address: Option<String>,
    /// v4 only: currency0/currency1 per the pool's canonical ordering (validated
    /// at runtime against POSM poolKeys).
    #[serde(default)]
    pub currency0: Option<String>,
    #[serde(default)]
    pub currency1: Option<String>,
    /// v4 only: immutable tick bounds from the mint (re-run discovery to update).
    #[serde(default)]
    pub tick_lower: Option<i32>,
    #[serde(default)]
    pub tick_upper: Option<i32>,
    /// Designates the position whose pool supplies the NOCK/USD spot.
    #[serde(default)]
    pub is_price_source: bool,
    /// Share of the LP target this position should hold when rebuilding, in basis
    /// points. Unset = equal split across every eligible position; 0 = never suggest.
    #[serde(default)]
    pub rebuild_weight_bps: Option<u32>,
    /// Operator rule (2026-11-14): as a general rule, do not aim to fill positions that are
    /// out of range. Set true to make an exception for this position.
    #[serde(default)]
    pub rebuild_when_out_of_range: bool,
    /// What the position is for (#167). Unset: classified by its pair, exactly as before
    /// (#151: a NOCK leg makes it NOCK LP, no NOCK leg a measured gas range). `ladder`: a
    /// deployed USDC/NOCK ladder rung, measured on its own and never steered: counted in
    /// every total, the floor-crossing price and the standing reserve, but not NOCK LP
    /// (no LP target, no rebuild, no engine label). Any other value is a configuration
    /// error (adapters::validate_positions_config). No default.
    #[serde(default)]
    pub role: Option<String>,
    /// Ladder only (#167): which kind of rung this NFT is, `near` (trades both ways near
    /// spot for fees) or `deep` (waits near the bottom to accumulate). Optional with no
    /// default: unset is reported as unset. Read by later maintenance (#169).
    #[serde(default)]
    pub rung: Option<String>,
    /// Ladder only (#167): the transaction that minted this position. Its receipt is the
    /// baseline for what the ladder has bought since; without it there is no baseline and
    /// none is inferred. One per ladder: a ladder added to or partly withdrawn later reads
    /// `liquidity_changed`.
    #[serde(default)]
    pub deposit_tx: Option<String>,
}

fn default_network() -> String {
    "base".to_string()
}

/// Dollar-cost-averaging plan for NOCK accumulation (issue #79). Optional: without
/// this section the advice engine behaves as before. The plan only PACES buys — the
/// operator executes each one and records its transaction hash; nothing here signs
/// or sends a transaction.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct AccumulationPlanConfig {
    /// Operator-chosen label; keys the accumulation ledger.
    pub id: String,
    /// Total USDC to deploy over the whole plan.
    pub budget_usdc: f64,
    /// Number of equal tranches the budget is split into.
    pub tranches: u32,
    /// Minimum spacing between buys.
    pub interval_hours: f64,
    /// First tranche is not due before this instant (default: immediately).
    #[serde(default)]
    pub starts_at: Option<DateTime<Utc>>,
    /// The operator's own label for where they buy (label only). Optional with no
    /// default (issue #132): unset, the advice names no venue, because NockNock never
    /// chooses one; set, it is shown as the operator's label.
    #[serde(default)]
    pub venue: Option<String>,
    /// Optional ceiling: tranches pause while spot is above this price.
    #[serde(default)]
    pub max_price_usd: Option<f64>,
    /// Pause while daily RSI(14) >= 70 (default true).
    #[serde(default = "default_true")]
    pub pause_when_overextended: bool,
    /// Never advise spending liquid USDC below `target_weights_bps.cash` (default true).
    #[serde(default = "default_true")]
    pub respect_cash_target: bool,
    /// Protected cash reserve (operator order, 2026-11-14: the operator holds plenty of cash
    /// and wants to keep it). The plan never advises a buy that would take the stable
    /// balance (wallet USDC plus USDC inside NOCK-pair LP, #151; never ETH, which is gas,
    /// nor USDC inside a range with no NOCK leg) below this
    /// amount, at any price. It binds only while an accumulation_plan is configured;
    /// with no plan NockNock advises no buys at all. Independent of the long-run cash
    /// target. The user sets it; NockNock never chooses it.
    #[serde(default)]
    pub cash_reserve_usdc: Option<f64>,
    /// NOCK the plan is to acquire (#228). Optional, no default. The plan is complete when
    /// its verified buys acquired it or the budget is spent, whichever is first. Read
    /// loosely and checked by `resolve_plan_rules`, so an empty or impossible value makes
    /// the plan `invalid` with the reason instead of being dropped or stopping the worker.
    #[serde(default, deserialize_with = "present_value", skip_serializing_if = "Option::is_none")]
    pub target_nock: Option<serde_json::Value>,
    /// Larger buys on a dip (#228): {reference_price_usd, steps: [{below_pct, multiple}]}.
    /// Optional, no default for any number; read and checked like `target_nock`.
    #[serde(default, deserialize_with = "present_value", skip_serializing_if = "Option::is_none")]
    pub dip_rule: Option<serde_json::Value>,
    /// Settings here that NockNock does not know. A misspelt `target_nock` would leave
    /// nothing to stop the buying, so any of them makes the plan `invalid` and is named
    /// (`resolve_plan_rules`), as inside `dip_rule`.
    #[serde(flatten, skip_serializing)]
    pub unknown_settings: std::collections::BTreeMap<String, serde::de::IgnoredAny>,
}

/// A setting whose key is present, kept even when its value is empty: `dip_rule:` with
/// nothing under it is a half-filled setting to report, not an absent one (#228).
fn present_value<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(d).map(Some)
}

/// Fill detection for the accumulation plan (issue #118). It only reads the wallet's
/// NOCK transfer history and offers what it finds; it never records a buy. There are
/// no thresholds here: nothing is filtered by size or price.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct FillDetectionConfig {
    /// On by default while an accumulation_plan is configured. Set false to stop the
    /// worker reading the transfer history; recording by transaction hash still works.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for FillDetectionConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Route quotes for a due tranche (issue #115). Read-only quoter calls for the plan's own
/// tranche amount; nothing is signed, sized or sent. There are no numbers here: the
/// amount quoted is the tranche the plan produced, and the candidate routes are the
/// verified table in route_quotes.rs (ONCHAIN_INTEGRATION.md §11).
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct RouteQuotesConfig {
    /// On by default while an accumulation_plan is configured. Set false to stop the
    /// worker calling the quoters; the due tranche is advised exactly as before.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for RouteQuotesConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}


/// Cost-basis inputs only the operator can supply (issue #98). Optional: without this
/// section NockNock reports the average cost of the plan's receipt-verified buys and
/// nothing else. It never fills these in and never derives them from the chain.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq)]
pub struct CostBasisConfig {
    /// The operator's own figures for the NOCK held at one instant, read from wherever
    /// they keep their records. Unset = the whole-stack basis is "not configured".
    #[serde(default)]
    pub opening: Option<OpeningBasisConfig>,
}

/// An operator-entered opening basis. Every field is read loosely (any scalar) and then
/// checked by `resolve_opening_basis`, so a half-filled block or a placeholder word is
/// reported as a configuration error in the snapshot instead of stopping the worker or
/// being replaced by a default.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq)]
pub struct OpeningBasisConfig {
    /// NOCK held at `as_of`. Must be greater than zero.
    #[serde(default)]
    pub nock_amount: Option<serde_json::Value>,
    /// What that NOCK cost in total, in USD. Must be greater than zero.
    #[serde(default)]
    pub cost_usd: Option<serde_json::Value>,
    /// The instant the figures were read: a full timestamp with a UTC offset, not in the
    /// future. Buys confirmed at or before it are taken to be inside the figures.
    #[serde(default)]
    pub as_of: Option<serde_json::Value>,
    /// Where the figures came from, in the operator's words. Shown beside every number
    /// that uses them.
    #[serde(default)]
    pub source: Option<serde_json::Value>,
}

fn default_true() -> bool {
    true
}

fn default_eth_price_pool() -> Option<String> {
    Some(DEFAULT_ETH_PRICE_POOL.to_string())
}

fn default_aero_price_pool() -> Option<String> {
    Some(DEFAULT_AERO_PRICE_POOL.to_string())
}

#[allow(dead_code)]
#[derive(Deserialize, Debug)]
struct AppConfig {
    #[serde(default = "default_db_url")]
    database_url: String,
    #[serde(default)]
    alchemy_api_keys: Vec<String>,
    #[serde(default = "default_tracked_wallets")]
    tracked_wallets: Vec<String>,
    #[serde(default)]
    tracked_pools: Vec<String>,
    #[serde(default)]
    token_addresses: Vec<String>,
    #[serde(default)]
    tracked_ranges: Vec<String>,
    #[serde(default)]
    fee_contracts: Vec<String>,
    #[serde(default)]
    lp_tokens: Vec<String>,
    /// Seconds between cycles while a signed-in viewer is present (presence.rs).
    #[serde(default = "default_sync_window")]
    sync_window_seconds: u64,
    /// Seconds between cycles while nobody is looking. Never shorter than
    /// `sync_window_seconds`: a smaller value is read as that one.
    #[serde(default = "default_idle_sync_window")]
    idle_sync_window_seconds: u64,
    /// While nobody is looking and the cheap evidence (quiet.rs) says nothing moved, the
    /// snapshot is read in full again once it is this old. Never shorter than the idle
    /// window.
    #[serde(default = "default_quiet_full_read")]
    quiet_full_read_seconds: u64,
    #[serde(default = "default_port")]
    port: u16,
    /// Tracked LP positions (v2.0.0) — replaces the single hardcoded v4_position_id.
    #[serde(default)]
    positions: Vec<PositionConfig>,
    /// Verified default (canonical v3 WETH/USDC 0.05% pool on Base).
    #[serde(default = "default_eth_price_pool")]
    eth_price_pool: Option<String>,
    /// AERO/USDC pool whose slot0 prices AERO, the fourth pillar (v0.6.0, #93). Verified
    /// default: the Aero CL200 AERO/USDC pool (ONCHAIN_INTEGRATION.md §9). Checked every
    /// cycle: its tokens must be AERO and USDC and it must have in-range liquidity.
    #[serde(default = "default_aero_price_pool")]
    aero_price_pool: Option<String>,
    #[serde(default)]
    mcp_bearer_token: Option<String>,
    #[serde(default)]
    operator_profile: OperatorProfile,
    /// Optional dollar-cost-averaging plan (issue #79).
    #[serde(default)]
    accumulation_plan: Option<AccumulationPlanConfig>,
    /// Fill detection for the plan (issue #118); on unless switched off.
    #[serde(default)]
    fill_detection: FillDetectionConfig,
    /// Route quotes for a due tranche (issue #115); on unless switched off.
    #[serde(default)]
    route_quotes: RouteQuotesConfig,
    /// Optional operator-supplied cost-basis inputs (issue #98). An Option so that a bare
    /// `cost_basis:` key with everything under it commented out still loads.
    #[serde(default)]
    cost_basis: Option<CostBasisConfig>,
    /// Where the transaction inventory starts (#56). An Option, as above.
    #[serde(default)]
    wallet_history: Option<WalletHistoryConfig>,
    #[serde(default)]
    notifications: NotificationConfig,
    #[serde(default)]
    market_data: MarketDataConfig,
}

impl AppConfig {
    pub fn profile(&self) -> OperatorProfile {
        self.operator_profile.clone()
    }
    /// The operator's opening basis block as written, unchecked (issue #98).
    fn opening_basis(&self) -> Option<&OpeningBasisConfig> {
        self.cost_basis.as_ref().and_then(|c| c.opening.as_ref())
    }
}

fn default_db_url() -> String {
    "postgresql://postgres:postgres@localhost:5432/nocknock".to_string()
}
/// No default wallet (v0.5.1): an unset `tracked_wallets` is an explicit error at the top
/// of each cycle, never someone else's address.
fn default_tracked_wallets() -> Vec<String> {
    Vec::new()
}
fn default_sync_window() -> u64 {
    300
}
fn default_idle_sync_window() -> u64 {
    1800
}
fn default_quiet_full_read() -> u64 {
    86_400
}
fn default_port() -> u16 {
    8080
}

/// Market-data backfill configuration (v0.3.0). The whole section is optional;
/// every field defaults so existing config.yaml files keep working unchanged.
#[derive(Deserialize, Debug, Clone)]
struct MarketDataConfig {
    /// Master switch for the historical price backfill engine
    #[serde(default = "default_backfill_enabled")]
    backfill_enabled: bool,
    #[serde(default = "default_geckoterminal_base_url")]
    geckoterminal_base_url: String,
    #[serde(default = "default_dexscreener_base_url")]
    dexscreener_base_url: String,
    /// Pool used for third-party OHLCV lookups (RSI history). May be a legacy Aerodrome
    /// pool: see ONCHAIN_INTEGRATION.md §6 for the dependency this creates.
    #[serde(default = "default_tracked_pool")]
    pool_address: String,
    /// Newest stored price point older than this triggers an hourly backfill
    #[serde(default = "default_gap_threshold_minutes")]
    gap_threshold_minutes: i64,
    /// Stored history must span at least this many days for the daily RSI
    #[serde(default = "default_min_history_days")]
    min_history_days: i64,
    #[serde(default = "default_hourly_lookback")]
    hourly_lookback: u32,
    #[serde(default = "default_daily_lookback")]
    daily_lookback: u32,
}

impl Default for MarketDataConfig {
    fn default() -> Self {
        Self {
            backfill_enabled: default_backfill_enabled(),
            geckoterminal_base_url: default_geckoterminal_base_url(),
            dexscreener_base_url: default_dexscreener_base_url(),
            pool_address: default_tracked_pool(),
            gap_threshold_minutes: default_gap_threshold_minutes(),
            min_history_days: default_min_history_days(),
            hourly_lookback: default_hourly_lookback(),
            daily_lookback: default_daily_lookback(),
        }
    }
}

fn default_backfill_enabled() -> bool {
    true
}
fn default_geckoterminal_base_url() -> String {
    "https://api.geckoterminal.com/api/v2".to_string()
}
fn default_dexscreener_base_url() -> String {
    "https://api.dexscreener.com/latest".to_string()
}
fn default_tracked_pool() -> String {
    // v2.0.0: tracked Uniswap v4 NOCK/USDC pool (0.75% fee) on Base — the operator's
    // active venue and the NOCK/USD price source. Third-party OHLCV coverage is
    // re-pointed here; providers without coverage degrade fail-open (warnings only).
    "0x91a9ef0a8dd231b99fa53a2a145a9e8bca7897e0d85852107abb997916f9f99c".to_string()
}
fn default_gap_threshold_minutes() -> i64 {
    15
}
fn default_min_history_days() -> i64 {
    14
}
fn default_hourly_lookback() -> u32 {
    168
}
fn default_daily_lookback() -> u32 {
    30
}

// ============================================================
// Data Models (matching spec)
// ============================================================

#[derive(Serialize, Deserialize, Debug, Clone)]
struct SnapshotEnvelope {
    meta: SnapshotMeta,
    data: SnapshotData,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct SnapshotMeta {
    generated_at: DateTime<Utc>,
    state_hash: String,
    version: String,
    snapshot_id: Uuid,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct SnapshotData {
    wallet_balances: Vec<WalletBalance>,
    positions: Vec<Position>,
    pool_mechanics: Vec<PoolMechanic>,
    concentrated_liquidity: Vec<ConcentratedLiquidity>,
    contract_fees: Vec<ContractFee>,
    /// Configured positions whose NFT provably no longer exists (2.8.0, #144). Never in
    /// `positions`, and nothing of them is in any total. Absent when there are none, so
    /// a snapshot without a closed position keeps the bytes it had.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    closed_positions: Vec<ClosedPosition>,
    /// One measured reading per tracked ladder (2.9.0, #167), in positions order. Absent
    /// when no position is configured `role: ladder`, so such a snapshot keeps its bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ladders: Vec<LadderReading>,
    derived_metrics: DerivedMetrics,
}

/// A configured position that is closed (2.8.0, #144): its NFT does not exist on its
/// position manager, proven by two reads of the same cycle, made at one current block,
/// that both gave the contract's own "no such token" answer. It carries no amount, no value and no fee
/// figure: nothing was read from it, and its last known value is not a current one.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct ClosedPosition {
    /// The entry's `id` in config.yaml: the entry that can be removed.
    config_id: String,
    /// The same key a live position carries in `positions[].position_id`.
    position_id: String,
    protocol: String,
    network: String,
    nft_id: u64,
    /// The pool the config entry names (pool_address, or the v4 pool_id). Null when it names none.
    #[serde(default)]
    pool_id: Option<String>,
    /// The contract the NFT was read on.
    position_manager: String,
    /// Built from the config entry alone: the venue, the pair when config states it, the
    /// NFT id and the config id. No fee tier: that was a read of the live position.
    label: String,
    /// Always "closed".
    status: String,
    /// The fact, in words: the NFT does not exist on the manager (withdrawn and burned,
    /// or a mistyped nft_id; the two answer alike).
    reason: String,
    /// The reads that proved it, with the raw answers.
    evidence: Vec<ClosedEvidence>,
    /// When this worker first recorded the position as closed: the time of the first
    /// cycle that listed it, carried forward from the previous snapshot. It is not the
    /// time of the burn. Null when it cannot be stated.
    #[serde(default)]
    first_seen_closed_at: Option<String>,
    /// True when this entry is flagged `is_price_source` and its pool still supplies the
    /// NOCK/USD spot (Uniswap v4 only). Another position must be flagged before the
    /// entry is removed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    supplies_spot_price: bool,
    /// `tracked` when the closed position was a database row, not a config.yaml entry
    /// (2.9.0): UNTRACK removes it from the list, and `config_id` names no config entry.
    /// Absent for a config.yaml entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<String>,
}

/// One read that proved a position closed (#144).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct ClosedEvidence {
    /// The call's signature, e.g. `ownerOf(uint256)`.
    call: String,
    /// The contract it was sent to.
    contract: String,
    /// `reverted` or `returned`.
    outcome: String,
    /// The answer in words: `Error("ERC721: owner query for nonexistent token")`, or
    /// what the returned data says.
    answer: String,
    /// The raw revert data or returned data, hex with `0x`.
    raw: String,
}

/// One cycle's live reads. Built only by fetch_raw_data (and test fixtures); it is never
/// deserialized, so no field carries a serde default that could stand in for a live read.
#[derive(Debug, Default, Clone)]
struct RawOnChainData {
    wallet_balances: Vec<WalletBalance>,
    pool_mechanics: Vec<PoolMechanic>,
    concentrated_liquidity: Vec<ConcentratedLiquidity>,
    contract_fees: Vec<ContractFee>,
    /// Per-position on-chain reads (v2.0.0) — replaces live_tranche_1_*/2_* and
    /// the Aerodrome LP-share/claimFees inputs.
    positions: Vec<RawPosition>,
    /// Live NOCK/USD spot from the designated price-source position pool.
    spot_price_nock_usd: f64,
    live_gas_cost_usd: f64,
    /// Live ETH/USD from the configured WETH/USDC pool (stale-pool guarded). 0.0 only in
    /// test fixtures that do not set it: ETH is then unpriced, never priced at a default.
    live_eth_price_usd: f64,
    /// In-range liquidity of each tracked position's pool, keyed by position_id
    /// (decimal string). A missing key means the read failed this cycle: unknown, not zero.
    pool_liquidity: HashMap<String, String>,
    /// Native ETH and WETH held by the wallet: the gas pillar (issue #94). Both reads
    /// are required in production (a failed read fails the cycle); None is reachable only
    /// in test fixtures and makes every gas field null, never zero. Gas is counted in
    /// the portfolio total but is never cash, never dry powder and never funds an LP leg.
    wallet_eth: Option<f64>,
    wallet_weth: Option<f64>,
    /// Per-position rebuild controls from config, keyed by position_id.
    rebuild_rules: HashMap<String, RebuildRule>,
    /// position_ids of Aero positions whose claimFees() reverts: their fees are not
    /// LP-claimable (shown as such, never as $0 earned). Since v0.6.0 (#91) also an
    /// Aero CL position staked in its gauge (swap fees go to the gauge); its
    /// `position_facts` entry carries the reason.
    fees_not_lp_claimable: Vec<String>,
    /// Facts only some protocols have (tick spacing, gauge staking, why a fee figure is
    /// absent), keyed by position_id (v0.6.0, #91). No entry means none apply.
    position_facts: HashMap<String, PositionFacts>,
    /// AERO, the fourth pillar (v0.6.0, #93): wallet AERO, the AERO/USD price and the
    /// unclaimed AERO of each staked Aero position. The default (test fixtures that do
    /// not set it) is "nothing read": every AERO field is then null, never zero.
    aero: AeroReads,
    /// Configured positions proven closed this cycle (#144). They are NOT in `positions`
    /// and no other field of this struct knows them.
    closed_positions: Vec<ClosedPosition>,
    /// Live positions configured `role: ladder` (#167), keyed by position_id. Empty when
    /// none is: every reading then stays exactly what it was before #167.
    ladders: HashMap<String, LadderTag>,
    /// Live positions configured `role: bet` (#181), by position_id. Empty when none is:
    /// every reading then stays exactly what it was before #181.
    bets: std::collections::HashSet<String>,
    /// The baseline read of each ladder's `deposit_tx`, keyed by position_id (#167). A
    /// ladder with no entry was not read (fixtures): it reads `no_baseline` only when its
    /// tag says no deposit_tx is set, otherwise `unverified`.
    ladder_baselines: HashMap<String, LadderBaselineRead>,
    /// position_id -> `tracked` for each live or closed position that comes from a
    /// database row (tracked.rs), not from config.yaml. Empty with no such row: every
    /// position then reads exactly as it did before database rows existed.
    position_sources: HashMap<String, String>,
    /// What became of each database row this cycle (merged, shadowed by config, not
    /// owned, quarantined), for `derived_metrics.position_detection.tracked`.
    tracked_report: Vec<TrackedReport>,
}

/// One cycle's AERO reads (v0.6.0, #93). Built by fetch_aero_reads and test fixtures.
#[derive(Debug, Default, Clone, PartialEq)]
struct AeroReads {
    /// Wallet AERO in human units. A required read in production (it is counted in the
    /// total, so a failed read fails the cycle); None only in fixtures.
    wallet_aero: Option<f64>,
    /// AERO/USD from `aero_price_pool`, stale-pool guarded. None when it could not be
    /// read; `price_note` then says why. Required only while the wallet holds AERO.
    price_usd: Option<f64>,
    price_note: Option<String>,
    /// One entry per tracked Aero position that can earn AERO. None = not read at all
    /// (fixtures); Some(empty) = read, and no tracked position is staked.
    unclaimed: Option<Vec<AeroUnclaimed>>,
}

/// What one cycle learned about one position's unclaimed AERO (v0.6.0, #93).
#[derive(Debug, Clone, PartialEq)]
struct AeroUnclaimed {
    position_id: String,
    /// The gauge `earned` was read from; None when the position has no gauge to read.
    gauge: Option<String>,
    /// Unclaimed AERO in human units; None when it was not read (`note` says why).
    amount: Option<f64>,
    note: Option<String>,
}

/// The AERO pillar's figures, each None when it cannot be stated: an unread balance,
/// an unread gauge, or an unpriced AERO. Never a zero stand-in. (v0.6.0, #93)
#[derive(Debug, Default, Clone, PartialEq)]
struct AeroPillar {
    wallet_amount: Option<f64>,
    wallet_usd: Option<f64>,
    unclaimed_amount: Option<f64>,
    unclaimed_usd: Option<f64>,
    price_usd: Option<f64>,
    /// Stated reason for every None above that a live cycle can produce.
    note: Option<String>,
}

/// Per-position facts that only some protocols have (v0.6.0, #91). Carried beside
/// RawPosition rather than in it; stamped onto the snapshot by apply_position_facts.
#[derive(Debug, Default, Clone, PartialEq)]
struct PositionFacts {
    /// The pool's tick spacing: Aero CL (the "200" in CL200) and, since 2.9.0 (#166),
    /// Uniswap v4 (word 3 of the poolKeys answer the adapter already reads).
    tick_spacing: Option<i32>,
    /// Uniswap v4 only (2.9.0, #168): the pool fee as poolKeys answers it, in hundredths
    /// of a basis point (30000 for 3%; 0x800000 flags a dynamic fee), and the hooks
    /// address, from the same answer. None when not read.
    fee_raw: Option<u32>,
    hooks: Option<String>,
    /// Aero CL: the gauge holding the NFT, when the tracked wallet staked it there.
    staked_in_gauge: Option<String>,
    /// Why this position reports no LP-claimable fee figure. None when fees were read.
    fees_note: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct RebuildRule {
    weight_bps: Option<u32>,
    when_out_of_range: bool,
    #[serde(default)]
    deposit_url: Option<String>,
}

/// Token descriptor for position legs (symbol/decimals come from the repo's verified
/// token registry — NOCK 16, USDC 6, WETH/native-ETH 18).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct PositionTokenInfo {
    address: String,
    symbol: String,
    decimals: i32,
}

/// A fully-priced tracked position as emitted in snapshots (v2.0.0).
#[derive(Serialize, Deserialize, Debug, Clone)]
struct Position {
    position_id: String,
    network: String,
    wallet: String,
    protocol: String,
    nft_id: u64,
    pool_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    npm_address: Option<String>,
    fee_tier_bps: u32,
    token0: PositionTokenInfo,
    token1: PositionTokenInfo,
    amount0: String,
    amount1: String,
    amount_usd: String,
    tokens_owed_0: String,
    tokens_owed_1: String,
    fees_usd: String,
    lower_tick: i32,
    upper_tick: i32,
    lower_price: String,
    upper_price: String,
    liquidity_amount: String,
    in_range: bool,
    is_price_source: bool,
    /// False when the position's pool has no in-range liquidity: its price is frozen,
    /// so `in_range` (judged against that pool's own tick) says nothing about the
    /// market. Null when the pool read failed this cycle. (2.2.0)
    #[serde(default)]
    pool_active: Option<bool>,
    /// True for a position that spans every price (an Aerodrome volatile pool): it has
    /// no range to leave, and lower_price/upper_price are not meaningful. (2.2.0)
    #[serde(default)]
    full_range: bool,
    /// The pool's tick spacing, e.g. 200 for an Aero CL200 pool (v0.6.0, #91) or 300 for
    /// the Uniswap v4 3% pool (2.9.0, #166). Absent for v3 and Aero basic, and whenever it
    /// was not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tick_spacing: Option<i32>,
    /// Uniswap v4 only (2.9.0, #168): the pool fee from poolKeys in hundredths of a basis
    /// point (30000 = 3%), unrounded, and the pool's hooks address (0x-prefixed; the zero
    /// address for a pool without hooks). Absent elsewhere and whenever not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fee_raw: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hooks: Option<String>,
    /// Aero CL only: the gauge the tracked wallet staked this NFT in. Absent when the
    /// wallet holds the NFT itself and for every other protocol. (v0.6.0, #91)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    staked_in_gauge: Option<String>,
    /// Present when tokens_owed_* and fees_usd are NOT a read of LP-claimable fees:
    /// the reason, to show in their place (never "$0 earned"). Absent when fees were
    /// read. (v0.6.0, #91)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fees_note: Option<String>,
    /// AERO this position has earned in its gauge and not claimed, in AERO (gauge
    /// `earned`). Present only for an Aero position whose gauge was read. Not counted in
    /// amount_usd, fees_usd or the portfolio total. (v0.6.0, #93)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unclaimed_aero: Option<String>,
    /// unclaimed_aero at this cycle's AERO/USD price; absent when AERO is unpriced. (v0.6.0, #93)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unclaimed_aero_usd: Option<String>,
    /// Why unclaimed_aero is absent for an Aero position that could earn AERO: no gauge
    /// is configured, or the gauge read failed. Never shown as 0. (v0.6.0, #93)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unclaimed_aero_note: Option<String>,
    /// The position's gauge reward as collectible earnings (#142): the token, the amount,
    /// its USD value, the gauge it is collected from and how. Present for every Aero
    /// position that can earn a reward, also when the gauge could not be read (`status`
    /// is then `not_read` and `note` says why). The same figures as `unclaimed_aero*`,
    /// structured so a consumer need not parse a note. A statement of fact, never
    /// advice, and not counted in amount_usd, fees_usd or the portfolio total.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collectible_reward: Option<CollectibleReward>,
    /// "ladder" for a position configured `role: ladder` (2.9.0, #167); absent for every
    /// other position, which is classified by its pair as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    role: Option<String>,
    /// A ladder's `rung` from config, `near` or `deep` (2.9.0, #167). Absent when unset
    /// (`ladders[].rung` is then null and says so) and on every other position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rung: Option<String>,
    /// `tracked` for a position that comes from a database row: one NockNock found
    /// on-chain (2.9.0). Absent for a config.yaml entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<String>,
}

/// A gauge reward stated as collectible earnings (#142). It says what is there and where
/// it is collected. It never says to claim, sell, hold or accumulate it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct CollectibleReward {
    /// read | not_read. `not_read` has no amount and no USD value, and `note` says why.
    status: String,
    /// "AERO".
    token_symbol: String,
    token_address: String,
    /// Reward earned and not collected, in the token, 6 decimals (gauge `earned`).
    /// Null when the gauge was not read: never 0 for something not read.
    #[serde(default)]
    amount: Option<String>,
    /// `amount` at the cycle's AERO/USD price, 2 decimals. Null when not read or when
    /// AERO is unpriced. "0.00" for a read zero amount, which needs no price.
    #[serde(default)]
    usd: Option<String>,
    /// The gauge the reward is collected from. Null when the position has none configured.
    #[serde(default)]
    gauge: Option<String>,
    /// How it is collected: "the Aero app". NockNock builds no transaction for it.
    collected_in: String,
    /// The Aero app (app.aero.xyz, never the retired aerodrome.finance).
    collect_url: String,
    /// Why the reward was not read. Null when it was.
    #[serde(default)]
    note: Option<String>,
}

/// Per-position NOCK series entry for the asset aggregation chart (v2.0.0;
/// replaces the retired tranche_1/2/3_nock series).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct PositionNockSeries {
    position_id: String,
    series: Vec<String>,
}

/// Raw per-position on-chain state (human-unit amounts; USD pricing happens later).
#[derive(Serialize, Deserialize, Debug, Clone)]
struct RawPosition {
    position_id: String,
    network: String,
    protocol: String,
    wallet: String,
    nft_id: u64,
    pool_id: String,
    npm_address: Option<String>,
    fee_tier_bps: u32,
    token0: PositionTokenInfo,
    token1: PositionTokenInfo,
    liquidity: u128,
    sqrt_price_x96: U256,
    tick: i32,
    tick_lower: i32,
    tick_upper: i32,
    /// Current position amounts in HUMAN token units
    amount0: f64,
    amount1: f64,
    /// Unclaimed fees in HUMAN token units
    fee0: f64,
    fee1: f64,
    in_range: bool,
    is_price_source: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct WalletBalance {
    wallet_address: String,
    token_symbol: String,
    token_address: String,
    amount: String,
    amount_usd: String,
    updated_at: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct PoolMechanic {
    pool_id: String,
    platform: String,
    pool_type: String,
    volatile_assets: Vec<PoolAsset>,
    liquidity_usd: String,
    fee_accrued_usd: String,
    fee_tier_bps: u32,
    tick_current: Option<i32>,
    sqrt_price_x96: Option<String>,
    /// The pool's in-range (active) liquidity at its current tick, raw, as read this
    /// cycle at `latest` (2.10.0). The worker read it every cycle before and kept only
    /// `positions[].pool_active`. Absent when the read failed: unknown, never 0. Left out
    /// of the state hash: it is the pool's state, not the wallet's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_liquidity_raw: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct PoolAsset {
    token_address: String,
    token_symbol: String,
    reserve_amount: String,
    reserve_usd: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct ConcentratedLiquidity {
    range_id: String,
    pool_id: String,
    lower_tick: i32,
    upper_tick: i32,
    lower_price: String,
    upper_price: String,
    liquidity_amount: String,
    tokens_owed_0: String,
    tokens_owed_1: String,
    in_range: bool,
    fee_growth_inside_0_x128: String,
    fee_growth_inside_1_x128: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct ContractFee {
    contract_address: String,
    fee_token_address: String,
    fee_token_symbol: String,
    amount: String,
    amount_usd: String,
    claimable: bool,
    gas_break_even_usd: String,
    /// `gauge_reward` when this position's reported earnings are its gauge reward: its
    /// LP fees are not LP-claimable and it has a `reward`. Absent for a row whose
    /// earnings are LP fees. Never claim_now, claim_recommended or accumulate. (#142)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earnings_kind: Option<String>,
    /// The position's gauge reward (positions[].collectible_reward), when it has one. (#142)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reward: Option<CollectibleReward>,
    /// The reason alone why the LP fees are not LP-claimable; absent when they are. (#142)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lp_fees_note: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct DerivedMetrics {
    global_status: GlobalStatus,
    asset_aggregation_series: AssetAggregationSeries,
    total_value_vs_baseline: TotalValueVsBaseline,
    tick_bracket_hypervisor: TickBracketHypervisor,
    portfolio_deviation_matrix: PortfolioDeviationMatrix,
    structural_channels: StructuralChannels,
    strategy_counterfactual: StrategyCounterfactual,
    velocity_gas_sandbox: VelocityGasSandbox,
    #[serde(default)]
    sovereign_ledger: SovereignLedger,
    /// Dollar-cost-averaging plan status (snapshot 2.1.0); null when no plan is configured.
    #[serde(default)]
    accumulation_plan: Option<AccumulationPlanStatus>,
    /// Standing LP-rebuild bias (snapshot 2.1.0).
    #[serde(default)]
    lp_rebuild: LpRebuild,
    /// NOCK cost basis (v0.6.0, issue #98). Null in a snapshot stored before the field
    /// existed: unknown, never a zero basis.
    #[serde(default)]
    cost_basis: Option<CostBasis>,
    /// The floor-crossing price (snapshot 2.9.0, issue #165): how far NOCK can rise
    /// before the deployed ranges sell the stack below the floor. Null in a snapshot
    /// stored before the field existed: not reported, never "safe".
    #[serde(default)]
    floor_breach: Option<FloorBreach>,
    /// Fees measured on our own tracked ranges, per unit of liquidity (snapshot 2.10.0):
    /// the ladder simulator's fee estimate. Measured from stored snapshot history at most
    /// once an hour and carried forward between (`computed_at` says when). Left out of
    /// the state hash. Absent in a snapshot stored before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fee_yield: Option<FeeYield>,
    /// The operator's configured ladder shape (`operator_profile.ladder_rungs`) worked out
    /// by the cycle and sized to the shared reserve gate's most (2.10.0), for a card with
    /// no inputs. Absent when no shape is configured. Left out of the state hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_shape: Option<serde_json::Value>,
    /// The ladder suggestion (snapshot 2.9.0, issue #168): a structured top-of-page event
    /// stating whether a NOCK ladder fits the operator's rules and, when it does, its
    /// range, the most USDC the standing reserve allows and the deposit link. Built by
    /// `ladder_suggest::attach_ladder_suggestion` from the assembled snapshot. With
    /// `operator_profile.ladder_rungs` set (2.10.0) it is built from `ladder_shape`: one
    /// numbered deposit per rung still to deposit. Absent in a snapshot stored before the
    /// field existed: not reported, never "nothing fits".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_suggestion: Option<serde_json::Value>,
    /// Positions found on-chain (snapshot 2.9.0; #145 for Uniswap v4): whether the wallet's
    /// new position NFTs were looked for this cycle and how far back, the positions
    /// tracked from the database, and every position found and not counted, with its
    /// value. Built by `position_detect::position_detection_block`. Absent in a snapshot
    /// stored before the field existed: not reported, never "nothing found".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    position_detection: Option<serde_json::Value>,
    /// Ladder maintenance (snapshot 2.11.0, issue #169): per tracked ladder rung, what its
    /// role's rule says this cycle against the operator's restraint settings
    /// (`operator_profile.ladder_maintenance`, no defaults), with the clocks it carries
    /// forward from the previous snapshot. Built by
    /// `ladder_maintenance::ladder_maintenance_block`. Absent without a tracked ladder.
    /// Left out of the state hash: it is worked out from the hashed state and the clocks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_maintenance: Option<serde_json::Value>,
    /// Calls to action as structured events (snapshot 2.11.0, issue #169): id, tier
    /// (top | quiet), what changed, numbers, deep link and what the operator would sign,
    /// so a later push channel can carry them. Built by `events::events_block`. Absent in
    /// a snapshot stored before it: not reported, never "nothing needs you". Left out of
    /// the state hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    events: Option<serde_json::Value>,
    /// The ladder shape (snapshot 2.11.0, #169): every deployed NOCK range as a bar on a log
    /// USD-per-NOCK axis, its height capital / ln(high/low) so its area is its capital, the
    /// stacked depth, the view window and the markers. Built by
    /// `ladder_profile::ladder_profile_block`. Absent without a tracked ladder. Left out of
    /// the state hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_profile: Option<serde_json::Value>,
    /// The WETH/NOCK bet card (snapshot 2.12.0, issue #181): the bet pool read this cycle,
    /// the bets tracked (`role: bet`) with their status and AERO, and, when the operator's
    /// settings, the gas floor, the NOCK floor and "no bet in range" all allow it, one
    /// suggested range with exact amounts and the Aero deposit link. Built by
    /// `bet_suggest::attach_bet_suggestion`. Absent when `operator_profile.nock_bets` is not
    /// set. Left out of the state hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bet_suggestion: Option<serde_json::Value>,
    /// The exit preview (snapshot 2.16.0): where the NOCK is (the wallet, and each position
    /// that holds NOCK with what it sits with), what would remain against the operator's
    /// floor with the wallet's NOCK sold, and what the recorded cost covers. A measurement,
    /// not a plan: no proceeds, no quote, no amount to sell. Built from this snapshot alone
    /// by `exit_quotes::attach_exit_preview`, which reads nothing. The quotes themselves are
    /// never in a snapshot (GET /v1/exit/quotes/latest). Left out of the state hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exit_preview: Option<serde_json::Value>,
    /// Below the ladder bottom (snapshot 2.15.0, issue #198): the alert with the clocks it
    /// carries from the previous snapshot, the doubled LP tranche rebuild, the buy with the
    /// USDC saved by waiting and the descriptive market signals, with every rule's missing
    /// settings. Built by `below_bottom.rs`. Absent when `operator_profile.below_bottom` is
    /// not set. Left out of the state hash; the doubled suggestions themselves are in
    /// `lp_rebuild`, which is hashed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    below_bottom: Option<BelowBottom>,
}

/// Fees per unit of liquidity measured on our own tracked ranges (2.10.0). One pool
/// entry per USDC/NOCK pool with a measuring range. Everything in it is measured from
/// stored snapshots of our own positions; the stored market volume of another pool is
/// never read. See fee_yield.rs for the rules.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FeeYield {
    /// measured | unavailable
    status: String,
    reason: Option<String>,
    /// When the history was last measured (RFC 3339).
    computed_at: Option<String>,
    /// The trailing window, the longest gap between two rows that still counts, the
    /// fewest measured seconds a day needs to enter the spread, and how often the history
    /// is measured. Measurement and display constants, echoed; not operator settings.
    window_days: i64,
    max_gap_seconds: i64,
    day_min_seconds: i64,
    refresh_seconds: i64,
    constants_note: String,
    pools: Vec<FeeYieldPool>,
    /// Positions with a NOCK leg that do not measure, each with its reason.
    excluded: Vec<FeeYieldExcluded>,
    statement: String,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FeeYieldExcluded {
    position_id: String,
    reason: String,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FeeYieldPool {
    pool_id: String,
    label: String,
    /// The one measuring range of this pool (position_id).
    measured_by: String,
    fee_tier_bps: u32,
    tick_spacing: Option<i32>,
    /// The measuring range's own ticks [lower, upper): outside them nothing is measured.
    covered_tick_lower: i32,
    covered_tick_upper: i32,
    /// measured | no_intervals
    status: String,
    reason: Option<String>,
    /// From the first to the last stored row read (RFC 3339).
    from: Option<String>,
    to: Option<String>,
    rows: u32,
    intervals: u32,
    /// Gaps longer than max_gap_seconds whose two rows hold the same fees, liquidity and
    /// tick: counted as zero-fee time (the worker stores no row while nothing changes).
    zero_fee_gap_intervals: u32,
    measured_seconds: f64,
    skipped: FeeYieldSkips,
    skipped_seconds: FeeYieldSkipSeconds,
    /// Fees per raw unit of liquidity per day, in token units, e-notation.
    usdc_per_liquidity_day: Option<String>,
    nock_per_liquidity_day: Option<String>,
    /// Stamped every cycle: this cycle's pool price, the NOCK leg valued at it, and the
    /// USD figure per 1e15 raw liquidity per day.
    pool_price_usd: Option<String>,
    usd_per_liquidity_day: Option<String>,
    usd_per_1e15_liquidity_day: Option<String>,
    /// One entry per UTC date (an interval counts on the date it starts).
    #[serde(default)]
    by_day: Vec<FeeYieldDay>,
    /// Intervals aggregated by the tick-spacing bins of their two endpoint ticks.
    #[serde(default)]
    spans: Vec<FeeYieldSpan>,
    spans_reason: Option<String>,
    /// Set in a stored row, whose by_day and spans are left out (they are kept in the
    /// worker's memory and served from the latest snapshot): why they are absent here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detail_note: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq)]
struct FeeYieldSkips {
    liquidity_changed: u32,
    zero_liquidity: u32,
    fees_fell: u32,
    pool_inactive: u32,
    out_of_range: u32,
    gap: u32,
    unreadable: u32,
    /// Intervals with either row staked in a gauge (or carrying a fees note): those
    /// fees went to the gauge, so the time is not LP time (review of #166 rungs).
    #[serde(default)]
    staked: u32,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq)]
struct FeeYieldSkipSeconds {
    liquidity_changed: f64,
    zero_liquidity: f64,
    fees_fell: f64,
    pool_inactive: f64,
    out_of_range: f64,
    gap: f64,
    unreadable: f64,
    #[serde(default)]
    staked: f64,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FeeYieldDay {
    /// A UTC date, YYYY-MM-DD.
    date: String,
    seconds: f64,
    usdc_per_liquidity_day: String,
    nock_per_liquidity_day: String,
    /// Stamped every cycle at that cycle's pool price.
    usd_per_liquidity_day: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FeeYieldSpan {
    /// The tick-spacing bins of the lower and the higher endpoint tick.
    bin_lo: i32,
    bin_hi: i32,
    seconds: f64,
    usdc_per_liquidity: String,
    nock_per_liquidity: String,
}

/// NOCK cost basis in two layers (v0.6.0, issue #98). `plan_buys` is exact: it comes only
/// from receipt-verified rows in the accumulation ledger. `whole_stack` exists only when
/// the operator enters an opening basis in config; NockNock cannot derive it from the
/// chain and never invents it.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct CostBasis {
    /// NOCK/USD spot the differences below are measured at; null when there is no price.
    spot_price_usd: Option<String>,
    plan_buys: PlanBuysBasis,
    whole_stack: WholeStackBasis,
}

/// Average cost of the receipt-verified buys, across every plan in the ledger.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct PlanBuysBasis {
    /// ok | no_fills | unavailable
    status: String,
    /// Why the figures are unavailable; null otherwise.
    reason: Option<String>,
    /// Verified buys counted. Null when the ledger could not be read (unknown, not 0);
    /// 0 only when it was read and holds none.
    fills: Option<i64>,
    spent_usdc: Option<String>,
    acquired_nock: Option<String>,
    /// Σ USDC spent / Σ NOCK received; null without a verified buy.
    avg_cost_usd: Option<String>,
    first_fill_at: Option<String>,
    last_fill_at: Option<String>,
    /// `acquired_nock` at the current spot; null when there is no price.
    value_at_spot_usd: Option<String>,
    /// `value_at_spot_usd` less `spent_usdc`, signed. A measurement, not advice.
    unrealized_usd: Option<String>,
    /// The same difference as a percentage of `spent_usdc`, signed.
    unrealized_pct: Option<String>,
    /// The same figures for each plan id, oldest plan first.
    #[serde(default)]
    plans: Vec<PlanBasis>,
    /// Exactly what these figures count, and what they leave out.
    #[serde(default)]
    includes: Vec<String>,
    #[serde(default)]
    excludes: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct PlanBasis {
    plan_id: String,
    fills: i64,
    spent_usdc: String,
    acquired_nock: String,
    avg_cost_usd: String,
    first_fill_at: String,
    last_fill_at: String,
}

/// Blended average of the operator-entered opening basis and the verified buys made
/// after it: (opening cost + USDC spent since) / (opening NOCK + NOCK bought since).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct WholeStackBasis {
    /// not_configured | ok | invalid | unavailable
    status: String,
    /// The configuration error (invalid) or the failed read (unavailable); null otherwise.
    reason: Option<String>,
    /// The operator's own note on where the opening figures came from.
    source: Option<String>,
    /// The instant the opening figures were read (RFC 3339, UTC).
    as_of: Option<String>,
    opening_nock: Option<String>,
    opening_cost_usd: Option<String>,
    opening_avg_cost_usd: Option<String>,
    /// Verified buys confirmed after `as_of`, and their totals.
    fills_since: Option<i64>,
    bought_since_usdc: Option<String>,
    bought_since_nock: Option<String>,
    /// Opening plus bought since: the NOCK and the cost this average covers.
    basis_nock: Option<String>,
    basis_cost_usd: Option<String>,
    avg_cost_usd: Option<String>,
    /// `basis_nock` at the current spot, and its difference from `basis_cost_usd`.
    value_at_spot_usd: Option<String>,
    unrealized_usd: Option<String>,
    unrealized_pct: Option<String>,
    /// NOCK NockNock reads now (wallet plus tracked LP), to the nearest whole NOCK, for
    /// comparison with `basis_nock`: the two differ by everything the basis does not track.
    held_nock: Option<String>,
    /// Receipt-verified ladder buys added to the basis (2.9.0, #167): the net NOCK each
    /// tracked ladder bought since its `deposit_tx`, at the net USDC it spent, for ladders
    /// deposited after `as_of`. Included in `basis_nock` and `basis_cost_usd`. Absent when
    /// no ladder is tracked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_buys_since: Option<LadderBuysSince>,
    #[serde(default)]
    includes: Vec<String>,
    #[serde(default)]
    excludes: Vec<String>,
}

/// The ladder part of the whole-stack basis (#167).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct LadderBuysSince {
    /// Ladders whose verified net buys are in the basis.
    ladders_counted: i64,
    /// Their net NOCK bought and net USDC spent since their deposits, summed.
    nock: String,
    usdc: String,
    /// Each tracked ladder left out, with the reason ("position_id: reason").
    #[serde(default)]
    not_counted: Vec<String>,
}

/// Plan progress as emitted in snapshots. Everything here derives from the plan
/// config plus receipt-verified rows in `accumulation_events` (zero-mock).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct AccumulationPlanStatus {
    plan_id: String,
    /// pending | tranche_due | waiting | paused | blocked | complete | invalid
    status: String,
    /// The operator's venue label from the config, or null when none is set (2.8.1,
    /// issue #132: no default venue is presented as the operator's).
    #[serde(default)]
    venue: Option<String>,
    /// 1-based index of the NEXT tranche (verified fills + 1).
    tranche_index: u32,
    tranches_total: u32,
    /// Amount advised for the next tranche after all guardrails ("0.00" unless due).
    tranche_usdc: String,
    /// budget / tranches, before guardrails.
    nominal_tranche_usdc: String,
    next_due_at: Option<String>,
    budget_usdc: String,
    spent_usdc: String,
    remaining_usdc: String,
    acquired_nock: String,
    fills: i64,
    last_fill_at: Option<String>,
    /// Σ USDC spent / Σ NOCK received across verified fills; null before the first fill.
    avg_price_usd: Option<String>,
    /// NOCK the whole budget would have bought at the first fill's price — the
    /// "bought it all on day one" counterfactual; null before the first fill.
    lump_sum_nock: Option<String>,
    /// Plain-words reason when paused / blocked / invalid, or the limiting guardrail
    /// when a due tranche was sized below nominal.
    binding_constraint: Option<String>,
    /// Protected cash reserve the plan never draws below; null when none is set.
    #[serde(default)]
    cash_reserve_usdc: Option<String>,
    /// Swaps found on-chain that look like plan buys, offered for confirmation, and
    /// whether the check ran (v0.6.0, issue #118). Offers are not progress: `fills`,
    /// `spent_usdc` and the cadence count ledger rows only. Null in snapshots from
    /// before v0.6.0.
    #[serde(default)]
    fill_detection: Option<FillDetection>,
    /// Read-only quotes for this exact tranche on Aero and on Uniswap (v0.7.0, issue
    /// #115). Present only while `status` is `tranche_due` and quoting is on; null
    /// otherwise and in older snapshots. A quote is a contract read at a stated block:
    /// the whole object is left out of the state hash, so it never forces a new
    /// snapshot row.
    #[serde(default)]
    route_quotes: Option<RouteQuotes>,
    /// True when this cycle could not read the accumulation ledger (2.8.1, issue #130):
    /// status is `blocked`, `spent_usdc`, `remaining_usdc` and `acquired_nock` read
    /// "unknown", and `fills`, `tranche_index` and `tranches_total` are not progress.
    /// Absent (false) whenever the ledger was read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    progress_unknown: bool,
    /// The operator's NOCK target (2.18.0, #228); absent without `target_nock`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target_nock: Option<String>,
    /// Target less the NOCK acquired, never below zero; "unknown" with the ledger unread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target_remaining_nock: Option<String>,
    /// Share of the target acquired, one decimal, rounded down and at most 100.0;
    /// "unknown" with the ledger unread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target_progress_pct: Option<String>,
    /// target | budget: which one ended a complete plan. Absent without a target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    completed_by: Option<String>,
    /// The dip rule read at this cycle's price (2.18.0, #228); absent without `dip_rule`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dip_rule: Option<DipRuleStatus>,
    /// The next buy while none is due (2.18.0, #228); absent without either setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next_buy: Option<NextBuyStatus>,
}

/// The size of a buy that is not due yet, from the nominal amount, the dip rule and what
/// is left of the budget and the target, before guardrails (#228). The words beside the
/// amount are here so that every surface says the same.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct NextBuyStatus {
    usdc: String,
    /// Why it is not simply the nominal amount, or how far a dip can take it.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

/// The operator's dip rule and what it asks for at this cycle's spot price (#228). It says
/// what the rule asks before any guardrail; the advised amount is `tranche_usdc`.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct DipRuleStatus {
    reference_price_usd: String,
    /// This cycle's spot, with the decimals the step prices have; null when unreadable
    /// (no step is then reached).
    spot_price_usd: Option<String>,
    /// Shallowest first.
    steps: Vec<DipStepStatus>,
    /// `below_pct` of the step that applies at this spot; null when none is reached.
    reached_below_pct: Option<String>,
    /// The multiple that applies at this spot: "1" when no step is reached.
    multiple: String,
    /// Nominal tranche × `multiple`.
    asks_usdc: String,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct DipStepStatus {
    below_pct: String,
    multiple: String,
    /// The price the step starts at: reference less `below_pct` percent.
    price_usd: String,
    /// Nominal tranche × this step's multiple.
    asks_usdc: String,
}

/// Quotes for one due tranche, both venues read at the same block (v0.7.0, issue #115).
/// It compares execution routes for a buy the operator's plan already sized. It is not
/// a recommendation to buy, and nothing here is an estimate: a venue that could not be
/// quoted is `unavailable` with the reason.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct RouteQuotes {
    /// ok (both venues quoted) | partial (one) | unavailable (none).
    status: String,
    /// Plain-words reason for partial and unavailable.
    #[serde(default)]
    detail: Option<String>,
    /// The plan's own tranche amount that was quoted, in USDC. Never another size.
    amount_usdc: String,
    /// Block every quote was read at, and that block's time. Null when no block was read.
    #[serde(default)]
    block_number: Option<i64>,
    #[serde(default)]
    quoted_at: Option<String>,
    /// The snapshot's NOCK/USD reference spot the costs are measured against.
    #[serde(default)]
    reference_spot_usd: Option<String>,
    #[serde(default)]
    venues: Vec<VenueQuote>,
    /// The venue that returns more NOCK at that block. Null unless both venues were
    /// quoted and their amounts differ.
    #[serde(default)]
    more_nock_venue: Option<String>,
    /// How much more, in percent of the other venue's amount.
    #[serde(default)]
    more_nock_by_pct: Option<String>,
    /// The comparison as one sentence of fact.
    #[serde(default)]
    comparison: String,
}

/// One venue's best verified route for the tranche, or why it could not be quoted.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct VenueQuote {
    /// "Aero" | "Uniswap"
    venue: String,
    /// quoted | unavailable
    status: String,
    /// Why, when unavailable.
    #[serde(default)]
    reason: Option<String>,
    /// The venue's own swap page. No token or amount is prefilled.
    swap_url: String,
    #[serde(default)]
    nock_out: Option<String>,
    /// USDC per NOCK for this amount along this route, eight decimals.
    #[serde(default)]
    effective_price_usd: Option<String>,
    /// (effective price / reference spot − 1) × 100. Null without a reference spot.
    #[serde(default)]
    cost_over_spot_pct: Option<String>,
    /// The best route's tokens, e.g. "USDC → WETH → NOCK".
    #[serde(default)]
    route: Option<String>,
    #[serde(default)]
    hops: Vec<RouteHop>,
    /// Every candidate route tried for this venue with its own result.
    #[serde(default)]
    routes_tried: Vec<RouteAttempt>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct RouteHop {
    /// Pool address, or the pool id for a Uniswap v4 pool.
    pool: String,
    /// "Aero basic volatile" | "Aero concentrated" | "Uniswap v3" | "Uniswap v4"
    pool_kind: String,
    token_in: String,
    token_out: String,
    /// Swap fee in percent. Null when the fee read failed (the quote itself stands).
    #[serde(default)]
    fee_pct: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct RouteAttempt {
    route_id: String,
    route: String,
    #[serde(default)]
    nock_out: Option<String>,
    /// Why this route gave no quote.
    #[serde(default)]
    reason: Option<String>,
}

/// One cycle's fill-detection result (v0.6.0, issue #118).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FillDetection {
    /// ok | partial | unavailable | not_run. `unavailable` means "could not check",
    /// which is not "checked, nothing found" (`ok` with no offers).
    status: String,
    /// Plain-words reason for partial, unavailable and not_run.
    #[serde(default)]
    detail: Option<String>,
    /// How far back the transfer history was read: the plan anchor after a complete
    /// check, a later time when the check was cut short. Null when it did not run.
    #[serde(default)]
    checked_back_to: Option<String>,
    /// Time of the last successful check. A wall-clock field: it is left out of the
    /// state hash, so it never forces a new snapshot row.
    #[serde(default)]
    last_checked_at: Option<String>,
    /// Detected swaps waiting for the operator: confirm, or mark as not part of the plan.
    #[serde(default)]
    offers: Vec<FillOffer>,
    /// Detected swaps the operator marked "not part of the plan". Kept and restorable.
    #[serde(default)]
    dismissed: Vec<FillOffer>,
}

/// A detected USDC→NOCK swap. Every figure comes from the transaction's receipt and
/// block header, checked with the rules of the record endpoint.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FillOffer {
    tx_hash: String,
    /// Block time of the swap.
    confirmed_at: String,
    block_number: i64,
    usdc_spent: String,
    nock_received: String,
    effective_price_usd: String,
    /// early | on_schedule: early when the swap landed less than one plan interval
    /// after the buy before it (a recorded fill, or an older swap still on offer).
    timing: String,
    /// Stored NOCK/USD price nearest the swap's block time; null when none was near.
    #[serde(default)]
    reference_spot_usd: Option<String>,
    #[serde(default)]
    reference_spot_source: Option<String>,
    /// (effective price / reference spot − 1) × 10,000; null without a reference.
    #[serde(default)]
    execution_cost_bps: Option<i32>,
}

/// Standing bias toward re-establishing LP ranges. Moving NOCK and USDC the wallet
/// already holds into positions is a reposition, not a purchase: the stable total
/// (`total_stable_usd` = wallet USDC + USDC inside positions) does not change.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct LpRebuild {
    /// under_target | on_target | over_target
    status: String,
    target_usd: String,
    actual_usd: String,
    /// target − actual, floored at zero.
    gap_usd: String,
    target_weight_bps: i32,
    /// Concrete deposits that would close the gap, one per eligible position (2.2.0).
    #[serde(default)]
    suggestions: Vec<LpSuggestion>,
    /// Tracked positions deliberately left out, with the reason (2.2.0).
    #[serde(default)]
    excluded: Vec<LpExclusion>,
    /// NOCK the operator tolerates below the floor in a full LP sell-out (2.2.0).
    #[serde(default)]
    floor_tolerance_nock: Option<String>,
    /// Total NOCK left if every range, existing and suggested, sold all its NOCK (2.2.0).
    #[serde(default)]
    worst_case_nock: Option<String>,
}

/// The floor-crossing price (snapshot 2.9.0, issue #165). Tracked NOCK (wallet NOCK +
/// uncollected NOCK fees + every NOCK-pair range at that price) as NOCK rises by a
/// multiple of spot, and the lowest multiple at which it drops below the floor and below
/// the tolerated level. A measurement, never advice. Built by `floor_breach::floor_breach`.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FloorBreach {
    /// The hard floor's status: crosses | already_below | never | no_floor | unavailable.
    status: String,
    /// `treasury_floor_nock`, `{:.0}`.
    floor_nock: String,
    /// NOCK/USD spot the multiples apply to; null when unavailable or no floor.
    spot_price_usd: Option<String>,
    /// The hard floor (`treasury_floor_nock`). Null when unavailable or no floor.
    crossing: Option<FloorCrossing>,
    /// The tolerated level (floor less `lp_floor_tolerance_bps`); null when the tolerance
    /// is 0, unavailable or no floor.
    tolerated: Option<FloorCrossing>,
    /// Tracked NOCK at spot: equals `global_status.total_nock_amount`.
    nock_now: Option<String>,
    /// Wallet NOCK, the part no price move sells.
    wallet_nock: Option<String>,
    /// Uncollected NOCK fees, counted as held.
    fees_nock: Option<String>,
    /// NOCK left if every range sold all its NOCK: `wallet_nock` + `fees_nock`.
    nock_if_all_sold: Option<String>,
    /// The range that sells the most NOCK between spot and the hard-floor crossing; null
    /// unless `status` is crosses.
    largest_seller: Option<String>,
    /// The NOCK range with the lowest sell-out multiple; null when only full-range pools
    /// (or no ranges) hold NOCK.
    first_to_sell_out: Option<String>,
    /// Every NOCK-pair position, in snapshot order.
    #[serde(default)]
    positions: Vec<FloorBreachPosition>,
    /// The assumptions the figure rests on, stated.
    assumption: String,
    /// Why the figure is unavailable; null otherwise.
    reason: Option<String>,
}

/// One level's crossing (#165).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FloorCrossing {
    level_nock: String,
    /// crosses | already_below | never
    status: String,
    /// Multiple of spot at which tracked NOCK first drops below the level, `{:.4}`;
    /// "1.0000" when already below; null when never.
    multiple: Option<String>,
    /// spot × multiple, USD per NOCK, `{:.6}`.
    price_usd: Option<String>,
    /// (multiple − 1) × 100, `{:.1}`.
    pct_above_spot: Option<String>,
}

/// One NOCK-pair position in the floor-breach figure (#165).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct FloorBreachPosition {
    position_id: String,
    label: String,
    full_range: bool,
    /// The position's NOCK at spot, `{:.0}`.
    nock_now: String,
    /// Its NOCK at the hard-floor crossing; null unless the status is crosses.
    nock_at_crossing: Option<String>,
    /// The multiple of spot at which the range holds no NOCK (tick-based, as the rebuild
    /// computes it), `{:.4}`; null for a full-range pool or a range already past its edge.
    sold_out_at_multiple: Option<String>,
    sold_out_at_price_usd: Option<String>,
    note: Option<String>,
}

/// One suggested deposit into an existing tracked position. Amounts are what the
/// position's range takes at the pool's current price for `add_usd` of value; the
/// operator makes the deposit in the Uniswap app, and the worker sees it on-chain.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct LpSuggestion {
    position_id: String,
    nft_id: u64,
    protocol: String,
    label: String,
    /// This position's share of the LP target, and what it holds now.
    target_usd: String,
    current_usd: String,
    add_usd: String,
    token0_symbol: String,
    amount0: String,
    token1_symbol: String,
    amount1: String,
    /// Guardrail that shrank the suggestion below its target, in plain words.
    limited_by: Option<String>,
    /// Price multiple (NOCK against the pool's other token) at which this range has
    /// sold ALL of its NOCK: 1.44 means a 44% rise empties it. Selling is gradual on
    /// the way there. Null when the range holds no NOCK at the current price.
    #[serde(default)]
    nock_sold_out_at_multiple: Option<String>,
    /// Where to act: the position's page in the Uniswap app, or for a new position the
    /// app's new-position page with the range filled in (empty when no link is known).
    url: String,
    /// 2.16.0 (#198, re-anchoring): true when this deposit opens a NEW position (a new
    /// NFT) at a re-anchored range instead of adding to `position_id`, the tracked range
    /// it re-anchors; `nft_id` is then 0. Absent (false) otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    new_position: bool,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct LpExclusion {
    position_id: String,
    nft_id: u64,
    label: String,
    reason: String,
}

/// Below the ladder bottom (snapshot 2.15.0, issue #198): `derived_metrics.below_bottom`.
/// Every figure is the snapshot's own or a stored snapshot's; nothing here signs anything.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottom {
    /// The settings as written, by key (`operator_profile.below_bottom.*` and
    /// `operator_profile.ladder_bottom_usd`), as strings; null when unset.
    settings: std::collections::BTreeMap<String, Option<String>>,
    /// `ladder_bottom_usd` when valid, `{:.6}`; null when unset or invalid.
    bottom_usd: Option<String>,
    /// The NOCK/USD spot the alert compares (the price `floor_breach.spot_price_usd` uses), `{:.6}`.
    spot_usd: Option<String>,
    /// Spot is below a valid bottom this cycle.
    below: bool,
    /// One entry per rule: alert, double, buy, signals.
    rules: Vec<BelowBottomRule>,
    /// Below the bottom with `reserve_funds_below_bottom: true` and the double rule on: the
    /// standing reserve may fund the double and the buy, and the reserve event is quiet.
    reserve_released: bool,
    /// What the standing reserve can fund this cycle (wallet USDC above the liquid floor, at
    /// most the reserve), `{:.2}`; null when no reserve is set or it is not released.
    reserve_available_usdc: Option<String>,
    #[serde(default)]
    alert: Option<BelowBottomAlert>,
    #[serde(default)]
    double: Option<BelowBottomDouble>,
    #[serde(default)]
    buy: Option<BelowBottomBuy>,
    #[serde(default)]
    signals: Option<BelowBottomSignals>,
    statement: String,
}

/// One rule of the below-bottom block and the settings it still needs (#198).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottomRule {
    /// alert | double | buy | signals
    rule: String,
    /// on | off (a setting is missing) | invalid (a setting is set to a value it cannot take)
    status: String,
    /// Settings not set, by full key.
    missing: Vec<String>,
    /// Settings set to a value the rule cannot use, by full key.
    invalid: Vec<String>,
    text: String,
}

/// The below-bottom alert (#198). Its clocks are carried from the previous stored snapshot,
/// never from memory, so a restart neither swallows nor repeats a push.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottomAlert {
    /// Spot is below the bottom this cycle.
    active: bool,
    bottom_usd: String,
    spot_usd: String,
    /// Start of the current stretch below the bottom (RFC 3339); null while at or above it.
    below_since: Option<String>,
    /// Hours of that stretch, `{:.1}`.
    hours_below: Option<String>,
    /// The crossing that opened the episode: pushed once. Null once the alert re-armed.
    episode_started_at: Option<String>,
    /// Since when the worker's reads are unbroken in this episode: the crossing, or the
    /// first cycle after a gap it cannot vouch for. The low and the stretch below are
    /// measured from it, never across the gap.
    #[serde(default)]
    observed_since: Option<String>,
    /// The lowest spot read by a cycle since `observed_since`, `{:.6}`, and when.
    low_usd: Option<String>,
    low_at: Option<String>,
    /// While the episode is open and spot is at or above the bottom: since when, without a
    /// break the worker could see.
    above_since: Option<String>,
    /// `rearm_hours_above`, as set.
    rearm_hours_above: String,
    /// When the alert re-arms if spot stays at or above the bottom; null otherwise.
    rearms_at: Option<String>,
    /// No episode is open: the next crossing below the bottom is pushed.
    armed: bool,
    text: String,
}

/// The doubled LP tranche rebuild (#198).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottomDouble {
    /// applied (the doubled suggestions are in lp_rebuild) | usual_kept (the funds allow no
    /// more than the usual) | not_below | lp_not_empty | not_under_target | no_positions
    /// | nothing_eligible | off
    status: String,
    /// `lp_multiplier`, as set.
    multiplier: String,
    /// The doubled deposits' value over the usual ones', `{:.2}`; null when not computed.
    applied_multiple: Option<String>,
    /// usdc | nock | usdc_and_nock; null when the funds did not bind.
    limited_by: Option<String>,
    /// "×2 of the usual" or "×1.4: limited by USDC".
    label: Option<String>,
    usual_add_usd: Option<String>,
    doubled_add_usd: Option<String>,
    /// NOCK strictly above `treasury_floor_nock` (the tolerance band is not used), `{:.0}`.
    nock_above_floor: Option<String>,
    /// USDC the doubled deposits may use: wallet USDC above the liquid floor, less the
    /// reserve unless it is released, `{:.2}`.
    usdc_available: Option<String>,
    usdc_in_tranches: Option<String>,
    nock_in_tranches: Option<String>,
    text: String,
    /// 2.16.0: `min_room_below_pct` as set; null when unset or invalid (the reanchor rule
    /// is then off and says which setting it needs).
    #[serde(default)]
    min_room_below_pct: Option<String>,
    /// 2.16.0: one entry per concentrated USDC/NOCK range the double considered, with its
    /// room below spot, its USDC share at spot and, when re-anchored, the new range.
    #[serde(default)]
    ranges: Vec<BelowBottomRoom>,
}

/// One concentrated USDC/NOCK range of the double (2.16.0, #198 re-anchoring). Pure figures
/// from this cycle's pool read.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottomRoom {
    position_id: String,
    nft_id: u64,
    label: String,
    /// The range's edges in USD per NOCK, `{:.8}`.
    range_lower_usd: String,
    range_upper_usd: String,
    /// The pool's own NOCK/USD price, `{:.6}`.
    spot_usd: String,
    /// Spot between the range's edges.
    in_range: bool,
    /// (1 − range_lower_usd / spot) × 100, `{:.1}`; 0 when spot is below the range bottom.
    room_below_pct: String,
    /// The USDC part of a deposit's value at spot, percent, `{:.1}`; null when not priced.
    usdc_share_pct: Option<String>,
    /// kept (the deposit goes into this range) | reanchored (a new position instead) |
    /// out_of_range (below its bottom, no deposit, not re-anchored) | usual_kept (a
    /// re-anchor was due, but the usual suggestion stands) | reanchor_unavailable (a
    /// re-anchor was due and cannot be placed; the reason is in `text`)
    status: String,
    #[serde(default)]
    reanchor: Option<BelowBottomReanchor>,
    text: String,
}

/// A re-anchored range: where the new position goes and what it takes (2.16.0).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottomReanchor {
    /// The tracked range's edges over `ladder_bottom_usd`: the new edges are spot times these.
    lower_multiple: String,
    upper_multiple: String,
    /// Pool ticks, snapped to `tick_spacing` outward (never narrower).
    tick_lower: i32,
    tick_upper: i32,
    tick_spacing: i32,
    /// The snapped edges in USD per NOCK, `{:.8}`.
    lower_usd: String,
    upper_usd: String,
    room_below_pct: String,
    usdc_share_pct: Option<String>,
    /// The deposit, by mint_math's exact amounts at the pool's tick and sqrt price.
    add_usd: String,
    usdc: String,
    nock: String,
    usdc_raw: String,
    nock_raw: String,
    liquidity_raw: String,
    limited_by: Option<String>,
    /// The Uniswap new-position page with the range filled in; null with the reason in
    /// `url_note` when none can be built.
    url: Option<String>,
    url_note: Option<String>,
}

/// What one doubled deposit needs at the bottom and at spot, same range, same NOCK (#198).
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottomSaved {
    position_id: String,
    label: String,
    nock: String,
    usdc_at_bottom: Option<String>,
    usdc_at_spot: Option<String>,
    saved_usdc: Option<String>,
    /// mint_math (exact integer amounts for the range) | full_range_ratio (an x*y=k pool:
    /// USDC = NOCK × the pool price) | mint_math_reanchored (2.16.0: mint_math on the
    /// re-anchored range the double suggests, not the tracked one) | none
    method: String,
    note: Option<String>,
}

/// The buy with the USDC saved by waiting (#198). A statement of the rule, never a
/// transaction.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottomBuy {
    /// stated | nothing_saved | no_usdc_left
    status: String,
    saved_usdc: String,
    /// USDC the doubled deposits leave of `double.usdc_available`, `{:.2}`.
    usdc_left_after_tranches: String,
    buy_usdc: String,
    /// What `buy_usdc` buys at spot, `{:.0}`.
    nock_at_spot: String,
    spot_usd: String,
    bottom_usd: String,
    /// usdc_left: the cap bound the buy; null otherwise.
    limited_by: Option<String>,
    ranges: Vec<BelowBottomSaved>,
    /// The venue the plan's route quotes found more NOCK on this cycle; null when none was quoted.
    venue: Option<String>,
    venue_note: String,
    text: String,
}

/// The descriptive market signals on hourly closes (#198). They never change an amount or
/// the directive.
#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq)]
struct BelowBottomSignals {
    /// measured | insufficient | unavailable
    status: String,
    reason: Option<String>,
    /// When the stored history was last read (RFC 3339): at most once per UTC hour.
    computed_at: Option<String>,
    /// The last completed UTC hour whose close is used.
    through_hour: Option<String>,
    lookback_hours: String,
    nock_closes: usize,
    eth_closes: usize,
    nock_close_usd: Option<String>,
    nock_low_usd: Option<String>,
    nock_low_hour: Option<String>,
    nock_hours_since_low: Option<i64>,
    /// The most recent NOCK close within `knife_new_low_hours` that was strictly below every
    /// close of the `lookback_hours` before it; null when none was.
    #[serde(default)]
    nock_last_new_low_hour: Option<String>,
    nock_pct_above_low: Option<String>,
    eth_close_usd: Option<String>,
    eth_low_usd: Option<String>,
    eth_low_hour: Option<String>,
    eth_high_since_low_usd: Option<String>,
    eth_rebound_pct: Option<String>,
    eth_fade_pct: Option<String>,
    falling_knife: bool,
    bottom_may_be_in: bool,
    observed: Vec<String>,
    not_observed: Vec<String>,
    /// The card's one line: the measured numbers and which signals were observed.
    line: String,
    note: String,
}

/// What the wallet can put into LP without breaking another rule.
#[derive(Debug, Default, Clone, Copy)]
struct RebuildFunds {
    /// NOCK that may go into LP: what sits above the floor plus the tolerated overage.
    nock: f64,
    /// The tolerated overage included in `nock` (for the explanation text).
    floor_tolerance_nock: f64,
    /// Whether the operator set a floor. Without one, `nock` is the wallet stack and the
    /// explanation must not name a floor rule that does not exist.
    floor_set: bool,
    /// Liquid USDC above what must stay in the wallet (cash target, tax reserve and
    /// the accumulation plan's remaining tranches).
    usdc: f64,
}

/// Aggregate of receipt-verified fills for one plan id.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct PlanFills {
    count: i64,
    spent_usdc: f64,
    acquired_nock: f64,
    last_at: Option<DateTime<Utc>>,
    /// Effective price of the earliest fill (USDC per NOCK).
    first_price: Option<f64>,
}

/// Live inputs the plan must respect. All in USD except `spot_price` (USD per NOCK).
#[derive(Debug, Default, Clone, Copy)]
struct PlanGuards {
    overextended: bool,
    spot_price: f64,
    /// Liquid USDC in the wallet (USDC inside LP positions cannot be spent).
    wallet_usdc: f64,
    /// USDC held inside NOCK-pair LP positions. Counts toward the protected cash reserve
    /// (operator decision, 2026-11-14: rebuilding LP is cash-neutral). USDC inside a
    /// range with no NOCK leg (a gas-side ETH/USDC range) is left out (#151). Ladders
    /// (#167) are not in it: their USDC is `ladder_usdc`.
    lp_usdc: f64,
    /// USDC held inside tracked ladders (#167). Counted toward the reserve like `lp_usdc`
    /// and named apart, so the text can say where it is. 0 with no ladder.
    ladder_usdc: f64,
    tax_reserve_usd: f64,
    cash_target_usd: f64,
    /// The standing reserve, `operator_profile.cash_reserve_usdc` (#162). A plan never
    /// draws below it or below its own `cash_reserve_usdc`, whichever binds first.
    standing_reserve_usdc: Option<f64>,
}

/// Everything `compute_derived_metrics` needs about the plan for one cycle.
#[derive(Debug, Clone)]
struct PlanContext {
    cfg: Option<AccumulationPlanConfig>,
    fills: PlanFills,
    /// True when the accumulation ledger could not be read this cycle. The plan then
    /// reports `blocked` — never "zero fills", which would re-advise a buy already made.
    ledger_unavailable: bool,
    now: DateTime<Utc>,
}

impl PlanContext {
    fn none() -> Self {
        Self { cfg: None, fills: PlanFills::default(), ledger_unavailable: false, now: Utc::now() }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum PlanDirective {
    Invalid { reason: String },
    Pending { starts_at: DateTime<Utc> },
    TrancheDue { usdc: f64, limited_by: Option<String> },
    Waiting { next_due_at: DateTime<Utc> },
    Paused { reason: String },
    Blocked { reason: String },
    Complete,
}

/// Virtual harvest sub-ledger over receipt-verified harvests (no on-chain address change).
/// The split follows `operator_profile.tax_reserve_ratio`; 0 (the default) books no reserve.
#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct SovereignLedger {
    cumulative_harvested_usd: String,
    tax_reserve_usd: String,
    growth_dry_powder_usd: String,
    harvest_count: i64,
    last_harvest_at: Option<String>,
    /// The configured ratio the split uses, e.g. "0.40"; "0.00" when none is configured (2.4.0).
    #[serde(default)]
    tax_reserve_ratio: String,
    /// Harvest rows with no USD value (no price found at their block), left out of the
    /// total rather than valued at a substitute price (2.4.0).
    #[serde(default)]
    unpriced_count: i64,
}

#[derive(Debug, Default, Clone, Copy)]
struct LedgerAggregate {
    total_usd: f64,
    harvest_count: i64,
    last_at: Option<DateTime<Utc>>,
    unpriced_count: i64,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct GlobalStatus {
    total_portfolio_usd: String,
    total_native_usd: String,
    total_stable_usd: String,
    total_fees_accrued_usd: String,
    total_fees_claimable_usd: String,
    gas_to_fee_delta_usd: String,
    high_water_mark_usd: String,
    high_water_mark_date: String,
    #[serde(default)]
    total_nock_amount: String,
    #[serde(default)]
    nock_floor_delta: String,
    #[serde(default = "default_floor_target_string")]
    nock_floor_target: String,
    #[serde(default)]
    total_usdc_amount: String,
    #[serde(default)]
    shot_advice_action: String,
    #[serde(default)]
    shot_advice_details: String,
    #[serde(default)]
    regime: String,
    /// Wilder RSI(14) over the 5-minute snapshot series (short-term momentum)
    #[serde(default)]
    rsi_14: Option<String>,
    /// Wilder RSI(14) over daily closes — the industry-standard "daily RSI";
    /// drives `regime` and the Overextension Cooldown
    #[serde(default)]
    rsi_14_1d: Option<String>,
    /// Live ETH/USD used to value gas and LP WETH (2.3.0). Null when unpriced or absent
    /// from an older snapshot: every 2.3.0 field is optional so stored rows still parse.
    #[serde(default)]
    eth_price_usd: Option<String>,
    /// Wallet ETH + WETH, the gas pillar (2.3.0). Counted in total_portfolio_usd; never
    /// cash, never deployable, no target.
    #[serde(default)]
    wallet_gas_eth: Option<String>,
    #[serde(default)]
    wallet_gas_usd: Option<String>,
    /// The ETH pillar: wallet gas plus the ETH/WETH legs of tracked LP (2.3.0).
    #[serde(default)]
    total_eth_amount: Option<String>,
    #[serde(default)]
    total_eth_usd: Option<String>,
    /// AERO/USD from the AERO price pool (v0.6.0, #93). Null when it could not be read
    /// (`aero_note` says why) or the field is absent from an older snapshot.
    #[serde(default)]
    aero_price_usd: Option<String>,
    /// Wallet AERO, the fourth pillar (v0.6.0, #93). Counted in total_portfolio_usd; never
    /// cash, never deployable, no target, and NockNock gives no advice about it.
    #[serde(default)]
    wallet_aero_amount: Option<String>,
    #[serde(default)]
    wallet_aero_usd: Option<String>,
    /// AERO earned in the gauges of tracked staked positions and not claimed (v0.6.0,
    /// #93). NOT counted in total_portfolio_usd, like uncollected LP fees. Null when any
    /// Aero position's gauge was not read (a failed read, a gauge that pays another
    /// token, or no gauge_address): never a partial sum, never 0.
    #[serde(default)]
    unclaimed_aero_amount: Option<String>,
    #[serde(default)]
    unclaimed_aero_usd: Option<String>,
    /// Stated reason whenever an AERO figure above is null in a live cycle (v0.6.0, #93).
    #[serde(default)]
    aero_note: Option<String>,
    /// Collectible gauge rewards of the tracked staked positions, in USD (#142): the
    /// tracked gauges' summed amount at the cycle's AERO price, the same figure as
    /// `unclaimed_aero_usd`. It can differ by a cent per position from the sum of the
    /// rounded positions[].collectible_reward.usd values. Null when a gauge was not read
    /// or a non-zero reward is unpriced (`collectible_rewards_note` says which): never a
    /// partial sum, never 0 for something not read. NOT in total_portfolio_usd, and no
    /// directive, notification or threshold reads it.
    #[serde(default)]
    collectible_rewards_usd: Option<String>,
    /// Why `collectible_rewards_usd` and `total_collectible_usd` are null in a live cycle.
    #[serde(default)]
    collectible_rewards_note: Option<String>,
    /// Collectible LP fees (`total_fees_claimable_usd`, which keeps meaning LP fees only)
    /// plus `collectible_rewards_usd` (#142). Null whenever the rewards part is null.
    /// A statement of what is collectible; NOT in total_portfolio_usd.
    #[serde(default)]
    total_collectible_usd: Option<String>,
    /// How many configured positions are closed (2.8.0, #144): the length of
    /// `data.closed_positions`. Absent when none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    closed_positions_count: Option<u32>,
    /// One sentence naming the closed positions, that they are in no total, and that
    /// their config entries can be removed (2.8.0, #144). Absent when none is closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    closed_positions_note: Option<String>,
    /// The standing protected cash reserve, `operator_profile.cash_reserve_usdc` (2.8.3,
    /// #162). Absent when the operator set none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cash_reserve_usdc: Option<String>,
    /// The stable balance the reserve is measured on (2.8.3, #162): wallet USDC plus USDC
    /// inside NOCK-pair LP and, since 2.9.0, inside tracked ladders (#167); gas-side
    /// ETH/USDC ranges are left out. Absent with no reserve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reserve_stable_usdc: Option<String>,
    /// `reserve_stable_usdc` less the reserve (2.8.3, #162), signed: negative when the
    /// stable balance is below it. Absent with no reserve or an invalid one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reserve_headroom_usdc: Option<String>,
    /// The ladder USDC included in `reserve_stable_usdc` (2.9.0, #167). Absent with no
    /// reserve or no tracked ladder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reserve_ladder_usdc: Option<String>,
    /// Liquid dry powder in USDC (2.8.3, #162): wallet USDC less the larger of the cash
    /// target and the virtual tax reserve, and never more than `reserve_headroom_usdc`.
    /// The same figure the advice names. "0.00" when there is none; absent when the
    /// standing reserve is invalid (`reserve_note` says so): unknown, never a made-up 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dry_powder_usdc: Option<String>,
    /// Why the configured standing reserve is not applied (2.8.3, #162): it is not zero
    /// or positive. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reserve_note: Option<String>,
    /// The NOCK that may go into LP (2.9.0, #166): wallet NOCK − treasury_floor_nock + the
    /// tolerated overage, the same figure as the rebuild's "only N NOCK may go into LP",
    /// emitted every cycle, 4 dp, signed. Measured on wallet NOCK (the floor-crossing price
    /// is measured on total tracked NOCK). With no floor it is the wallet's NOCK. Null in
    /// a snapshot stored before the field existed: unknown, never 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lp_nock_budget: Option<String>,
    /// Why `lp_nock_budget` is not a plain budget (2.9.0, #166): no floor is set, or it is
    /// negative ("none: wallet NOCK is N below ..."). Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lp_nock_budget_note: Option<String>,
    /// `operator_profile.lp_floor_tolerance_bps` (2.9.0, #166): the parameter of
    /// `lp_nock_budget` and of `floor_breach.tolerated`, so a what-if over the stored
    /// snapshot reads it from there and never from config. Null in an older snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lp_floor_tolerance_bps: Option<u32>,
    /// `operator_profile.ladder_bottom_usd` (2.10.0), 8 dp: where the ladder simulator
    /// reads its reserve gate when it is below a ladder's deepest bottom. Absent when the
    /// operator set none, or set one that is not above 0 (`ladder_bottom_note` says so).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_bottom_usd: Option<String>,
    /// Why `operator_profile.ladder_bottom_usd` is not applied (2.10.0). Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_bottom_note: Option<String>,
    /// `operator_profile.ladder_rungs` as validated (2.10.0), top down: the operator's
    /// ladder shape. Absent when none is set or it is invalid (`ladder_rungs_note`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_rungs: Option<Vec<LadderRungSetting>>,
    /// Why `operator_profile.ladder_rungs` is not applied: the configuration error, named
    /// (2.10.0). Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ladder_rungs_note: Option<String>,
}

/// One rung of the operator's ladder shape as the snapshot states it (2.10.0).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct LadderRungSetting {
    /// cap | near | deep
    rung: String,
    /// Its share of the USDC left after the cap, as configured; null for the cap.
    share: Option<String>,
    /// Its top: `band` for the cap (the tick band containing spot), `spot` (the usable
    /// tick at or below the pool price) for the first other rung, otherwise the rung
    /// above's bottom, USD per NOCK (8 dp).
    high: String,
    /// Its bottom, USD per NOCK (8 dp); null for the cap.
    low_usd: Option<String>,
}

/// Snapshot spec version the worker emits (specs/core/snapshot.yaml info.version).
const SNAPSHOT_SPEC_VERSION: &str = "2.18.0";

/// The gas (wallet ETH + WETH) and ETH pillar figures, each None when it cannot be
/// measured: unread wallet balances or an unpriced ETH. Never a zero stand-in.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct GasPillars {
    wallet_gas_eth: Option<f64>,
    wallet_gas_usd: Option<f64>,
    total_eth_amount: Option<f64>,
    total_eth_usd: Option<f64>,
}

/// A stored payload without the field has no known floor: "" reads as unavailable,
/// never someone else's 100000.
fn default_floor_target_string() -> String {
    String::new()
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct AssetAggregationSeries {
    time_points: Vec<String>,
    /// Wallet NOCK valued in USD (kept for the dollar composition panels).
    safe_haven_series: Vec<String>,
    /// Wallet NOCK in token units (issue #85): what the floor chart must plot.
    #[serde(default)]
    wallet_nock_series: Vec<String>,
    active_protocol_series: Vec<String>,
    #[serde(default)]
    positions_nock: Vec<PositionNockSeries>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct TotalValueVsBaseline {
    time_points: Vec<String>,
    portfolio_value_series: Vec<String>,
    token_price_series: Vec<String>,
    high_water_mark_series: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct TickBracketHypervisor {
    current_price: String,
    brackets: Vec<TickBracket>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct TickBracket {
    lower_price: String,
    upper_price: String,
    liquidity_usd: String,
    in_range: bool,
    /// Signed bps from spot to the nearest edge — only when the bracket is denominated
    /// like the spot (USD/NOCK). Cross-denomination rows (ETH-pools) emit null rather
    /// than a meaningless cross-unit number (zero-mock).
    distance_bps: Option<i32>,
    /// True when the position spans every price; its bounds are then not meaningful
    /// and clients should not draw it as a bracket. (2.2.0)
    #[serde(default)]
    full_range: bool,
    /// The position this bracket belongs to (positions[].position_id), so clients pair
    /// them by id rather than by array index (2.8.2, #152). Absent in older snapshots.
    #[serde(default)]
    position_id: String,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct PortfolioDeviationMatrix {
    allocations: Vec<AllocationDeviation>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct AllocationDeviation {
    bucket_name: String,
    target_weight_bps: i32,
    actual_weight_bps: i32,
    deviation_bps: i32,
    status: String,
}

/// `derived_metrics.structural_channels` (#200): the channels on NOCK's hourly closes, the
/// closes themselves, the break rule's state and the windows. Built by
/// structural_channels.rs. Every field but `channels` is absent from a snapshot stored
/// before v0.12.0, whose channel was on the stored total portfolio value.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct StructuralChannels {
    /// Oldest first: the ended channels, then the live one last.
    channels: Vec<RegressionChannel>,
    /// What the lines are drawn on: `nock_usd_hourly_close`.
    #[serde(default = "channel_series_before_200")]
    series: String,
    /// measured | insufficient | unavailable. Null in a snapshot stored before v0.12.0.
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    break_rule: Option<ChannelBreakRule>,
    #[serde(default)]
    window: Option<ChannelWindow>,
    /// The published hourly closes, oldest first: `time` is the end of the UTC hour.
    #[serde(default)]
    closes: Vec<LinePoint>,
    /// When the hourly closes were read from the stored history.
    #[serde(default)]
    computed_at: Option<String>,
    #[serde(default)]
    note: Option<String>,
    /// Only in a stored row: what it leaves out (`structural_channels::slim_stored_channels`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detail_note: Option<String>,
}

fn channel_series_before_200() -> String {
    CHANNEL_SERIES_BEFORE_200.to_string()
}

/// No closes and no settings: the block of a cycle that loaded nothing yet.
impl Default for StructuralChannels {
    fn default() -> Self {
        let mut block = channels_from_closes(&[], None, Utc.timestamp_opt(0, 0).unwrap(), ChannelWindows::production(), None);
        if let Some(w) = block.window.as_mut() {
            w.from = None;
            w.through = None;
        }
        block
    }
}

/// The break rule's state (`structural_channels::break_rule_state`). `state` is on | off |
/// invalid; with off or invalid no close is compared with a band, so a null `break_point`
/// says nothing was measured. `band_sigma` and `closes_outside` are the operator's
/// settings as written, null when not set.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
struct ChannelBreakRule {
    state: String,
    reason: String,
    band_sigma: Option<f64>,
    closes_outside: Option<i64>,
}

/// The windows of the channels: `loaded_hours` of hourly closes are used and the last
/// `published_hours` are published, `from` to `through` (close times, both included).
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
struct ChannelWindow {
    loaded_hours: i64,
    published_hours: i64,
    from: Option<String>,
    through: Option<String>,
    closes_loaded: usize,
    closes_published: usize,
    /// With the rule on: whether nothing published depends on where the loaded window
    /// starts: 19 closes in a row that start no run end at or before the first published
    /// close, or no row was stored before the loaded window (a young history). Null with
    /// the rule off.
    settled: Option<bool>,
}

/// One channel on NOCK's hourly closes: a moving average of its last 20 closes with 1 sigma
/// and 2 sigma bands (structural_channels.rs). The name is the schema's and is kept for its
/// consumers: no regression is fitted.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct RegressionChannel {
    /// The time of its first published point.
    start_time: String,
    /// The time of the close it broke at; null for the live channel.
    end_time: Option<String>,
    center_line: Vec<LinePoint>,
    upper_1sd: Vec<LinePoint>,
    lower_1sd: Vec<LinePoint>,
    upper_2sd: Vec<LinePoint>,
    lower_2sd: Vec<LinePoint>,
    /// True for the last channel of the list, the live one; false for one that broke.
    is_active: bool,
    /// The first close of the run outside the band that ended it; null for the live
    /// channel. With the rule off it is always null and says nothing was measured. A
    /// snapshot stored before #200 carries the time of its last centre-line point here.
    break_point: Option<String>,
    /// break | window: whether `start_time` is the break that started it, or the first
    /// published point of a channel that started before the published window.
    #[serde(default)]
    started_by: Option<String>,
    /// The first published point at which it holds 20 closes, from which it is tested
    /// for a break; null while it holds fewer.
    #[serde(default)]
    tested_from: Option<String>,
    /// above | below: the side of the band its breaking run closed on; null for the live
    /// channel.
    #[serde(default)]
    break_side: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct LinePoint {
    time: String,
    value: String,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct StrategyCounterfactual {
    time_points: Vec<String>,
    active_portfolio_series: Vec<String>,
    passive_baseline_series: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
struct VelocityGasSandbox {
    contracts: Vec<FeeCollectionIndex>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct FeeCollectionIndex {
    contract_address: String,
    contract_name: String,
    claimable_usd: String,
    gas_break_even_usd: String,
    efficiency_ratio: f64,
    recommended_action: String,
    /// With `not_claimable`: the position's own reason, when it has one (an Aero CL
    /// position staked in its gauge). Absent otherwise. (v0.6.0, #91)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    /// `gauge_reward` when the row's reported earnings are the position's gauge reward
    /// (`reward`), drawn as its own series. Only ever beside `not_claimable`: a row with
    /// a fee action (claim_now, claim_recommended, accumulate) carries no reward, so no
    /// harvest word ever labels AERO. Absent for a row whose earnings are LP fees. (#142)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earnings_kind: Option<String>,
    /// The gauge reward: amount, USD, the gauge and how it is collected. (#142)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reward: Option<CollectibleReward>,
    /// With `not_claimable`: the reason alone, without the AERO statement `note` adds. (#142)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lp_fees_note: Option<String>,
}

// ============================================================
// App State
// ============================================================

struct AppState {
    db: PgPool,
    http_client: Client,
    config: Arc<AppConfig>,
    latest_snapshot: Mutex<Option<SnapshotEnvelope>>,
    last_sync_duration_ms: std::sync::atomic::AtomicU64,
    /// Error from the most recent ingestion cycle, cleared by the next success (issue #87).
    last_ingest_error: std::sync::Mutex<Option<(DateTime<Utc>, String)>>,
    /// One ingestion cycle at a time, scheduled or requested (issue #134).
    cycle_gate: CycleGate,
    /// When POST /v1/accumulation/quotes/refresh last read the chain (issue #133).
    quote_refresh_at: std::sync::Mutex<Option<std::time::Instant>>,
    /// The exit quotes a signed-in viewer last read and that read's own cooldown slot
    /// (exit_quotes.rs). Memory only: never stored, hashed or put in a snapshot.
    exit: ExitState,
    /// Whether the transaction inventory is being read, and its cooldown (history_read.rs).
    history: HistoryState,
    /// Signed-in viewers, their heartbeat and when the last cycle started (presence.rs).
    presence: Presence,
}

// ============================================================
// Main
// ============================================================

/// Build the worker config from layered sources (issue #86).
///
/// `example_path` is the base layer. It is loaded with an explicit YAML format: the
/// `config` crate infers format from the file extension, and `.example` is not one it
/// knows, so `File::with_name("config.yaml.example")` was silently skipped and a
/// partial config.yaml (for instance one without `positions:`) failed ingestion.
/// `config_path` None means "config.{yaml,toml,json,...}" in the working directory.
fn load_app_config(example_path: &str, config_path: Option<&str>, include_env: bool) -> Result<AppConfig> {
    let mut builder = Config::builder()
        .add_source(config::File::new(example_path, config::FileFormat::Yaml).required(false));
    builder = match config_path {
        Some(path) => builder.add_source(config::File::new(path, config::FileFormat::Yaml).required(false)),
        None => builder.add_source(config::File::with_name("config").required(false)),
    };
    if include_env {
        builder = builder
            .add_source(config::Environment::with_prefix("APP").separator("__"))
            .add_source(config::Environment::default());
    }
    Ok(builder.build()?.try_deserialize::<AppConfig>()?)
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    // Load config: config.yaml.example is the base layer, config.yaml overrides it,
    // environment variables override both.
    let config = load_app_config("config.yaml.example", None, true)?;
    // An unknown position protocol fails every cycle with this message (visible in
    // /health); say it once at boot as well. The worker keeps serving so the error
    // can be read from the dashboard and MCP rather than from a crash loop.
    if let Err(e) = validate_positions_config(&config.positions) {
        tracing::error!("{e}");
    }
    // A half-filled cost_basis.opening does not stop the worker: every cycle reports it
    // as `whole_stack.status = invalid` with this reason. Say it once in the log too.
    if let OpeningBasisState::Invalid(reason) = resolve_opening_basis(config.opening_basis(), Utc::now()) {
        tracing::error!("Configuration error: {reason}");
    }
    // An invalid ladder shape is stated in every snapshot (ladder_rungs_note); say it once
    // in the log too.
    if let Some(Err(reason)) = config.operator_profile.ladder_rungs.as_ref().map(|r| validate_ladder_rungs(r, config.operator_profile.ladder_bottom_usd)) {
        tracing::error!("Configuration error: {reason}");
    }

    // Initialize database
    let db = PgPool::connect(&config.database_url)
        .await
        .expect("Failed to connect to PostgreSQL");

    // Run migrations
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .expect("Failed to run migrations");

    // Initialize HTTP client
    let http_client = Client::builder()
        .user_agent("nocknock-ingestion-worker/0.1.0")
        .build()?;

    // Load existing latest snapshot from database on boot
    use sqlx::Row;
    let initial_latest = sqlx::query(
        "SELECT snapshot_id, generated_at, state_hash, version, data FROM snapshots ORDER BY generated_at DESC LIMIT 1"
    )
    .fetch_optional(&db)
    .await
    .ok()
    .flatten()
    .and_then(|r| {
        let snapshot_id: uuid::Uuid = r.try_get("snapshot_id").ok()?;
        let generated_at: DateTime<Utc> = r.try_get("generated_at").ok()?;
        let state_hash: String = r.try_get("state_hash").ok()?;
        let version: String = r.try_get("version").ok()?;
        let data_val: serde_json::Value = r.try_get("data").ok()?;
        let mut data: SnapshotData = serde_json::from_value(data_val).ok()?;
        // Stored quotes are not current ones (issue #115); the first cycle reads new ones.
        forget_stored_route_quotes(&mut data);
        Some(SnapshotEnvelope {
            meta: SnapshotMeta {
                generated_at,
                state_hash,
                version,
                snapshot_id,
            },
            data,
        })
    });

    let state = Arc::new(AppState {
        db: db.clone(),
        http_client,
        config: Arc::new(config),
        latest_snapshot: Mutex::new(initial_latest),
        last_sync_duration_ms: std::sync::atomic::AtomicU64::new(0),
        last_ingest_error: std::sync::Mutex::new(None),
        cycle_gate: CycleGate::default(),
        quote_refresh_at: std::sync::Mutex::new(None),
        exit: ExitState::default(),
        history: HistoryState::default(),
        presence: Presence::default(),
    });
    // Sessions stored before the restart: nobody is signed out by it.
    restore_sessions(&state).await;

    // Historical price backfill (v0.3.0): heal multi-hour/multi-day gaps left by
    // laptop sleep or downtime before the first cycle computes the daily RSI.
    // Fail-open by design; never blocks startup.
    ensure_price_history(&state).await;

    // Start ingestion scheduler
    let state_clone = state.clone();
    tokio::spawn(async move {
        // The first pass finds no cycle yet and runs one at once (freshness on boot).
        // After that a tick is due one window after the last one STARTED, scheduled or
        // requested, and a tick is a full cycle only when the cheap evidence does not
        // show that nothing moved (quiet.rs). The window is `idle_sync_window_seconds` while nobody is looking,
        // `sync_window_seconds` while a signed-in viewer is present (presence.rs). A
        // viewer's heartbeat wakes this loop, so an arrival is served without waiting
        // out the idle window.
        loop {
            let now = std::time::Instant::now();
            let delay = next_cycle_delay(state_clone.presence.since_last_cycle(now), state_clone.cycle_window_seconds(now));
            if delay.is_zero() {
                if let Err(e) = run_scheduled_tick(&state_clone).await {
                    eprintln!("Ingestion error: {e}");
                }
                continue;
            }
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = state_clone.presence.wake.notified() => {}
            }
        }
    });

    // Start API server
    let app = api_router(state.clone());

    let port = state.config.port;
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port))
        .await?;
    println!(
        "🚀 NockNock ingestion worker listening on http://{}",
        listener.local_addr()?
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    println!("👋 Ingestion worker shut down cleanly.");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => println!("Received Ctrl+C, shutting down gracefully..."),
        _ = terminate => println!("Received SIGTERM, shutting down gracefully..."),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
struct ParsedHarvestTransfer {
    token_address: String,
    token_symbol: String,
    from_address: String,
    recipient: String,
    amount_raw: String,
    amount_human: String,
    decimals: i32,
}

/// Market regime inputs consumed by the advice engine (computed by the worker
/// from historical prices; the advice engine itself stays pure math).
///
/// Industry convention: RSI(14) means a 14-period lookback — 14 bars of the
/// underlying timeframe, not 14 days. The two series below are therefore named
/// by timeframe: `rsi_5m` is the short-term momentum pulse, `rsi_1d` is the
/// daily RSI(14) that spans the multi-day trend.
#[derive(Debug, Default, Clone, Copy)]
struct MarketRegime {
    /// Latest Wilder RSI(14) over the 5-minute snapshot closes (micro)
    rsi_5m: Option<f64>,
    /// Latest Wilder RSI(14) over daily closes (macro); drives `overextended`
    rsi_1d: Option<f64>,
    /// Overextension: daily RSI(14) >= 70 (overbought exhaustion). At 70+, buy/deploy
    /// advice is suppressed; NockNock advises no sale and no buy.
    overextended: bool,
}

// ============================================================
// Market Price History & Backfill Engine (v0.3.0)
// ============================================================

/// A third-party OHLCV candle keyed by its open time (UTC).
#[derive(Debug, Clone, Copy, PartialEq)]
struct PriceCandle {
    timestamp: DateTime<Utc>,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: Option<f64>,
}

/// What the gap detector wants backfilled, decided purely from stored history
/// bounds and wall-clock time (no I/O — unit-testable).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct BackfillPlan {
    /// Hourly candles are missing between the newest stored point and now
    backfill_hourly: bool,
    /// Daily history is shallower than the multi-day RSI lookback
    backfill_daily: bool,
    /// A provider single-point fallback seed is allowed if OHLCV fetches fail
    seed_fallback_point: bool,
}

/// Notification config for directive-transition dispatch (issue #28).
#[derive(Deserialize, Debug, Clone, Default)]
struct NotificationConfig {
    telegram_bot_token: Option<String>,
    telegram_chat_id: Option<String>,
    pushover_token: Option<String>,
    /// The Pushover *user key*.
    pushover_user: Option<String>,
    /// The same key under the name the example config documented until v0.5.3, while the
    /// worker read only `pushover_user`: a copied example left Pushover silently off
    /// (#89). Its own field, not a serde alias: an alias makes a config that carries both
    /// names fail to load ("duplicate field"), which stops the worker at startup. Read
    /// only through `notify::pushover_user_key`, where `pushover_user` wins.
    pushover_user_key: Option<String>,
    webhook_url: Option<String>,
    /// Hermes Agent's webhook route, in full: `http://<host>:8644/webhooks/<route>` (#192).
    hermes_webhook_url: Option<String>,
    /// That route's HMAC secret. Signs each post; never sent, logged or returned.
    hermes_webhook_secret: Option<String>,
    cockpit_url: Option<String>,
}

/// One notification channel's state (#89): what `GET /v1/notifications/status` and
/// `POST /v1/notifications/test` report per channel. `status` is `configured`,
/// `incomplete` or `not_configured` before a send, and `delivered` or `failed` after one.
/// `detail` never carries a token, a user key or a webhook URL.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct ChannelReport {
    channel: String,
    status: String,
    detail: String,
}

/// Where each provider is reached. Production uses the defaults; tests point these at a
/// local server so delivery is exercised without touching the providers.
#[derive(Debug, Clone)]
struct NotifyEndpoints {
    telegram_base: String,
    pushover_url: String,
}

/// One cycle's reading of the price-source range against spot (#89). Kept in memory
/// from one cycle to the next so a range exit can be pushed when the directive's action
/// does not change with it. Never stored and never part of a snapshot.
#[derive(Debug, Clone, PartialEq)]
struct RangeTopReading {
    position_id: String,
    label: String,
    spot: f64,
    top: f64,
    /// Spot is at or above the top of the range: the RANGE EXIT condition.
    above: bool,
}

impl Default for NotifyEndpoints {
    fn default() -> Self {
        Self {
            telegram_base: "https://api.telegram.org".to_string(),
            pushover_url: "https://api.pushover.net/1/messages.json".to_string(),
        }
    }
}

#[derive(Deserialize)]
struct RecordAccumulationRequest {
    tx_hash: String,
}

#[derive(Serialize, Debug, Clone)]
struct ClaimFeeAction {
    platform: String,
    label: String,
    to: String,
    data: String,
    value: String,
    expected_amount_0: Option<String>,
    expected_amount_1: Option<String>,
    expected_usd: Option<String>,
    gas_estimate: Option<String>,
    gas_usd: Option<String>,
    /// "success" | "failed" | "unavailable" — clients must only dispatch "success"
    simulation: String,
    simulation_detail: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
struct ClaimFeesPayload {
    chain_id: u64,
    from: String,
    generated_at: String,
    gross_usd: Option<String>,
    estimated_gas_usd: Option<String>,
    net_after_gas_usd: Option<String>,
    actions: Vec<ClaimFeeAction>,
    /// Collectible LP fees: the same figure as `gross_usd`, under its own name (#142).
    collectible_lp_fees_usd: Option<String>,
    /// Collectible gauge rewards in USD; null when not totalled (the note says why). (#142)
    collectible_rewards_usd: Option<String>,
    collectible_rewards_note: Option<String>,
    /// LP fees plus gauge rewards; null whenever the rewards part is null. (#142)
    total_collectible_usd: Option<String>,
    /// One row per position with a gauge reward (#142). Information only: a row has no
    /// `to` and no `data`, so nothing here can be sent to a wallet. NockNock builds no
    /// transaction for a reward; it is collected in the Aero app.
    rewards: Vec<ClaimRewardRow>,
}

/// A position's gauge reward in the claim payload (#142): what is collectible, where,
/// and what collecting it would cost in gas when that call is verified for the gauge.
#[derive(Serialize, Debug, Clone, PartialEq)]
struct ClaimRewardRow {
    position_id: String,
    label: String,
    /// read | not_read
    status: String,
    token_symbol: String,
    amount: Option<String>,
    usd: Option<String>,
    gauge: Option<String>,
    collected_in: String,
    collect_url: String,
    /// Why the reward was not read; null when it was.
    note: Option<String>,
    /// Gas units of the verified claim call, hex, estimated from the wallet. Null unless
    /// the call is verified for this gauge and the estimate succeeded.
    gas_estimate: Option<String>,
    gas_usd: Option<String>,
    /// The gas statement in words, e.g. why there is no estimate.
    gas_note: String,
}
#[derive(Deserialize, Debug)]
struct RecordHarvestRequest {
    platform: String,
    tx_hash: String,
}

#[derive(Serialize, Debug, Clone)]
struct HarvestExportRow {
    platform: String,
    tx_hash: String,
    token_symbol: String,
    amount_human: String,
    usd_value: Option<String>,
    confirmed_at: String,
    /// Set for fees netted into a deposit, which never arrived in the wallet (#229). The CSV
    /// has it as the row's description; a JSON row without it has no such key.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

/// Decoded `positions(uint256)` return (12 words).
#[derive(Debug, Clone)]
struct V3PositionDecoded {
    token0: String,
    token1: String,
    /// Fee in Uniswap units (hundredths of a basis point; 10000 = 1%)
    fee: u64,
    tick_lower: i32,
    tick_upper: i32,
    liquidity: u128,
    fee_growth_inside0_last: U256,
    fee_growth_inside1_last: U256,
    tokens_owed0: u128,
    tokens_owed1: u128,
}

// ============================================================
// Unit Tests
// ============================================================

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_aero_cl;
#[cfg(test)]
mod tests_aero_rewards;
#[cfg(test)]
mod tests_fills;
#[cfg(test)]
mod tests_quotes;
#[cfg(test)]
mod tests_cost_basis;
#[cfg(test)]
mod tests_notify;
#[cfg(test)]
mod tests_rewards;
#[cfg(test)]
mod tests_closed;
#[cfg(test)]
mod tests_burndown;
#[cfg(test)]
mod tests_gas_lp;
#[cfg(test)]
mod tests_harvest_principal;
#[cfg(test)]
mod tests_reserve;
#[cfg(test)]
mod tests_floor_breach;
#[cfg(test)]
mod tests_ladder;
#[cfg(test)]
mod tests_ladder_track;
#[cfg(test)]
mod tests_fee_yield;
#[cfg(test)]
mod tests_ladder_rungs;
#[cfg(test)]
mod tests_ladder_suggest;
#[cfg(test)]
mod tests_ladder_bottle;
#[cfg(test)]
mod tests_ladder_liquidity;
#[cfg(test)]
mod tests_tracked;
#[cfg(test)]
mod tests_position_detect;
#[cfg(test)]
mod tests_ladder_maintenance;
#[cfg(test)]
mod tests_ladder_profile;
#[cfg(test)]
mod tests_presence;
#[cfg(test)]
mod tests_quiet;
#[cfg(test)]
mod tests_bets;
#[cfg(test)]
mod tests_bet_field;
#[cfg(test)]
mod tests_v3_bet;
#[cfg(test)]
mod tests_empty_bet;
#[cfg(test)]
mod tests_exit;
#[cfg(test)]
mod tests_below_bottom;
#[cfg(test)]
mod tests_closed_events;
#[cfg(test)]
mod tests_reserve_path;
#[cfg(test)]
mod tests_untrack_many;
#[cfg(test)]
mod tests_ladder_reoffer;
#[cfg(test)]
mod tests_records_range;
#[cfg(test)]
mod tests_gauge_reward;
#[cfg(test)]
mod tests_structural_channels;
#[cfg(test)]
mod tests_v4_withdrawal;
#[cfg(test)]
mod tests_v4_deposit;
#[cfg(test)]
mod tests_plan_rules;
#[cfg(test)]
mod tests_history;
