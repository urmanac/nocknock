/**
 * Below the ladder bottom (issue #198): the worker's own block for the operator's wallet as
 * stored at 2026-12-06T05:50:06Z (NOCK $0.009598 under the $0.01 bottom, NOCK LP empty),
 * copied from ingestion-worker/testdata/below_bottom/golden_below_bottom_text.json. The
 * alert's 0.0 h is that golden's: it was computed with no previous snapshot.
 *
 * The re-anchor case (snapshot 2.16.0) is that golden's `reanchored_at_0006_min_room_20`:
 * the same wallet with both USDC/NOCK pools moved to $0.006 and min_room_below_pct 20, so
 * #3163450 (8.3% room below spot) is re-anchored to a new position.
 */
import type { BelowBottom } from './belowBottom';
import type { LpRebuild } from './types/snapshot';
import type { SnapshotEvent } from './events';

export const BELOW_BOTTOM_2026_12_06: BelowBottom = {
  "alert": {
    "above_since": null,
    "active": true,
    "armed": false,
    "below_since": "2026-12-06T05:50:06+00:00",
    "bottom_usd": "0.010000",
    "episode_started_at": "2026-12-06T05:50:06+00:00",
    "hours_below": "0.0",
    "low_at": "2026-12-06T05:50:06+00:00",
    "low_usd": "0.009598",
    "observed_since": "2026-12-06T05:50:06+00:00",
    "rearm_hours_above": "24",
    "rearms_at": null,
    "spot_usd": "0.009598",
    "text": "NOCK $0.009598 is below your $0.010000 ladder bottom, for 0.0 h (since 2026-12-06 05:50 UTC). Lowest since crossing: $0.009598 (2026-12-06 05:50 UTC). Standing reserve $950.00: $950.00 of it is available, released below the bottom, as set."
  },
  "below": true,
  "bottom_usd": "0.010000",
  "buy": {
    "bottom_usd": "0.010000",
    "buy_usdc": "47.52",
    "limited_by": null,
    "nock_at_spot": "4951",
    "ranges": [
      {
        "label": "v4 USDC/NOCK 3.00% #3163450",
        "method": "mint_math",
        "nock": "45609",
        "note": null,
        "position_id": "uniswap-v4:base:3163450",
        "saved_usdc": "26.73",
        "usdc_at_bottom": "232.59",
        "usdc_at_spot": "205.86"
      },
      {
        "label": "Aero USDC/NOCK 0.30% (full range)",
        "method": "full_range_ratio",
        "nock": "33902",
        "note": null,
        "position_id": "aerodrome:base:0x770fe8fc9248c6382950a86e39a9391b41d59e0a",
        "saved_usdc": "20.79",
        "usdc_at_bottom": "339.02",
        "usdc_at_spot": "318.23"
      }
    ],
    "saved_usdc": "47.52",
    "spot_usd": "0.009598",
    "status": "stated",
    "text": "Waiting for this price saved $47.52: the same deposits (same ranges, same NOCK) would need $571.61 of USDC at the $0.010000 bottom and need $524.09 at $0.009598. The rule: buy NOCK with the USDC saved, $47.52, about 4951 NOCK at spot. A statement of the rule; NockNock signs nothing.",
    "usdc_left_after_tranches": "430.05",
    "venue": null,
    "venue_note": "No venue was quoted for this buy: NockNock quotes venues only for a due plan tranche."
  },
  "double": {
    "applied_multiple": "2.00",
    "doubled_add_usd": "1287.22",
    "label": "×2 of the usual",
    "limited_by": null,
    "min_room_below_pct": null,
    "multiplier": "2",
    "nock_above_floor": "87264",
    "nock_in_tranches": "79511",
    "ranges": [
      {
        "in_range": true,
        "label": "v4 USDC/NOCK 3.00% #3163450",
        "nft_id": 3163450,
        "position_id": "uniswap-v4:base:3163450",
        "range_lower_usd": "0.00550148",
        "range_upper_usd": "0.04105518",
        "reanchor": null,
        "room_below_pct": "42.7",
        "spot_usd": "0.009598",
        "status": "kept",
        "text": "v4 USDC/NOCK 3.00% #3163450: range $0.00550148 to $0.04105518; at $0.009598 it has 42.7% room below spot (1 − bottom/spot) and a deposit at spot is 32.0% USDC. operator_profile.below_bottom.min_room_below_pct is not set, so no range is re-anchored; the deposit goes into this position.",
        "usdc_share_pct": "32.0"
      }
    ],
    "status": "applied",
    "text": "×2 of the usual: $1287.22 of deposits instead of the usual $643.60, while NOCK is below the $0.010000 ladder bottom and NOCK LP holds nothing. NOCK comes only from the 87264 NOCK strictly above the 100000 floor (no tolerance band); USDC from $954.13 of wallet USDC above the liquid floor (the standing reserve may fund it below the bottom, as set). In-range USDC/NOCK LP sells its USDC for NOCK as the price keeps falling: USDC the reserve counts inside a range is spent that way automatically, without a further directive.",
    "usdc_available": "954.13",
    "usdc_in_tranches": "524.08",
    "usual_add_usd": "643.60"
  },
  "reserve_available_usdc": "950.00",
  "reserve_released": true,
  "rules": [
    {
      "invalid": [],
      "missing": [],
      "rule": "alert",
      "status": "on",
      "text": "The alert rule is on."
    },
    {
      "invalid": [],
      "missing": [],
      "rule": "double",
      "status": "on",
      "text": "The double rule is on."
    },
    {
      "invalid": [],
      "missing": [
        "operator_profile.below_bottom.min_room_below_pct"
      ],
      "rule": "reanchor",
      "status": "off",
      "text": "The reanchor rule is off until set: operator_profile.below_bottom.min_room_below_pct."
    },
    {
      "invalid": [],
      "missing": [],
      "rule": "buy",
      "status": "on",
      "text": "The buy rule is on."
    },
    {
      "invalid": [],
      "missing": [],
      "rule": "signals",
      "status": "on",
      "text": "The signals rule is on."
    }
  ],
  "settings": {
    "operator_profile.below_bottom.bottom_market_max_fade_pct": "3",
    "operator_profile.below_bottom.bottom_market_min_rebound_pct": "5",
    "operator_profile.below_bottom.bottom_no_new_low_hours": "6",
    "operator_profile.below_bottom.bottom_nock_max_above_low_pct": "10",
    "operator_profile.below_bottom.knife_new_low_hours": "12",
    "operator_profile.below_bottom.lookback_hours": "72",
    "operator_profile.below_bottom.lp_multiplier": "2",
    "operator_profile.below_bottom.min_room_below_pct": null,
    "operator_profile.below_bottom.rearm_hours_above": "24",
    "operator_profile.below_bottom.reserve_funds_below_bottom": "true",
    "operator_profile.ladder_bottom_usd": "0.01"
  },
  "signals": {
    "bottom_may_be_in": true,
    "computed_at": "2026-12-06T06:30:00+00:00",
    "eth_close_usd": "1384.55",
    "eth_closes": 72,
    "eth_fade_pct": "0.9",
    "eth_high_since_low_usd": "1397.69",
    "eth_low_hour": "2026-12-05T16:00:00+00:00",
    "eth_low_usd": "1278.49",
    "eth_rebound_pct": "8.3",
    "falling_knife": true,
    "line": "NOCK $0.009598: no new 72 h low for 11 h, 7.1% above its 72 h low; ETH +8.3% off its 72 h low and within 0.9% of its high since (hourly closes through 2026-12-06 05:00 UTC). Observed: falling knife; a bottom may be in. Not observed: none.",
    "lookback_hours": "72",
    "nock_close_usd": "0.009598",
    "nock_closes": 72,
    "nock_hours_since_low": 11,
    "nock_last_new_low_hour": "2026-12-05T18:00:00+00:00",
    "nock_low_hour": "2026-12-05T18:00:00+00:00",
    "nock_low_usd": "0.008962",
    "nock_pct_above_low": "7.1",
    "not_observed": [],
    "note": "Descriptive only, on hourly closes (the last stored reading of each completed UTC hour): these signals never change an amount or the directive, and they are not a forecast.",
    "observed": [
      "falling knife (NOCK's last new 72 h low close was 11 h ago; within 12 h counts)",
      "a bottom may be in (NOCK no new low for 6 h or more, ETH 5% or more off its low and within 3% of its high since, NOCK at most 10% above its low)"
    ],
    "reason": null,
    "status": "measured",
    "through_hour": "2026-12-06T05:00:00+00:00"
  },
  "spot_usd": "0.009598",
  "statement": "Below the ladder bottom (#198): the alert, the doubled LP tranches and the buy follow your below_bottom settings; the market signals are descriptive only and change no amount."
};

export const LP_REBUILD_2026_12_06: LpRebuild = {
  "actual_usd": "0.00",
  "excluded": [],
  "floor_tolerance_nock": "10000",
  "gap_usd": "643.61",
  "status": "under_target",
  "suggestions": [
    {
      "add_usd": "643.61",
      "amount0": "205.86",
      "amount1": "45609",
      "current_usd": "0.00",
      "label": "v4 USDC/NOCK 3.00% #3163450",
      "limited_by": null,
      "nft_id": 3163450,
      "nock_sold_out_at_multiple": "4.28",
      "position_id": "uniswap-v4:base:3163450",
      "protocol": "uniswap-v4",
      "target_usd": "643.61",
      "token0_symbol": "USDC",
      "token1_symbol": "NOCK",
      "url": "https://app.uniswap.org/positions/v4/base/3163450"
    },
    {
      "add_usd": "643.61",
      "amount0": "318.22",
      "amount1": "33902",
      "current_usd": "0.00",
      "label": "Aero USDC/NOCK 0.30% (full range)",
      "limited_by": null,
      "nft_id": 0,
      "nock_sold_out_at_multiple": null,
      "position_id": "aerodrome:base:0x770fe8fc9248c6382950a86e39a9391b41d59e0a",
      "protocol": "aerodrome",
      "target_usd": "643.61",
      "token0_symbol": "USDC",
      "token1_symbol": "NOCK",
      "url": "https://app.aero.xyz/deposit/8453-0x770fe8fc9248c6382950a86e39a9391b41d59e0a"
    }
  ],
  "target_usd": "643.61",
  "target_weight_bps": 2000,
  "worst_case_nock": "107753"
};

export const BELOW_BOTTOM_EVENTS_2026_12_06: SnapshotEvent[] = [
  {
    "card": "accumulation_plan",
    "deep_link": "#event-below-bottom",
    "id": "below_bottom",
    "kind": "below_bottom",
    "links": [],
    "numbers": {
      "bottom_usd": "0.010000",
      "buy_usdc": "47.52",
      "hours_below": "0.0",
      "low_usd": "0.009598",
      "lp_multiple": "2.00",
      "reserve_available_usdc": "950.00",
      "saved_usdc": "47.52",
      "spot_usd": "0.009598"
    },
    "since": "2026-12-06T05:50:06+00:00",
    "source": "derived_metrics.below_bottom",
    "text": "NOCK $0.009598 is below your $0.010000 ladder bottom, for 0.0 h (since 2026-12-06 05:50 UTC). Lowest since crossing: $0.009598 (2026-12-06 05:50 UTC). Standing reserve $950.00: $950.00 of it is available, released below the bottom, as set. LP tranches: ×2 of the usual: $1287.22 of deposits instead of the usual $643.60, while NOCK is below the $0.010000 ladder bottom and NOCK LP holds nothing. NOCK comes only from the 87264 NOCK strictly above the 100000 floor (no tolerance band); USDC from $954.13 of wallet USDC above the liquid floor (the standing reserve may fund it below the bottom, as set). In-range USDC/NOCK LP sells its USDC for NOCK as the price keeps falling: USDC the reserve counts inside a range is spent that way automatically, without a further directive. v4 USDC/NOCK 3.00% #3163450: range $0.00550148 to $0.04105518; at $0.009598 it has 42.7% room below spot (1 − bottom/spot) and a deposit at spot is 32.0% USDC. operator_profile.below_bottom.min_room_below_pct is not set, so no range is re-anchored; the deposit goes into this position. Buy: Waiting for this price saved $47.52: the same deposits (same ranges, same NOCK) would need $571.61 of USDC at the $0.010000 bottom and need $524.09 at $0.009598. The rule: buy NOCK with the USDC saved, $47.52, about 4951 NOCK at spot. A statement of the rule; NockNock signs nothing.",
    "tier": "top",
    "title": "NOCK BELOW THE LADDER BOTTOM",
    "what_changed": "NOCK is below your $0.010000 ladder bottom.",
    "would_sign": null
  }
];

export const BELOW_BOTTOM_REANCHORED_0006: BelowBottom = {
  "alert": {
    "above_since": null,
    "active": true,
    "armed": false,
    "below_since": "2026-12-06T05:50:06+00:00",
    "bottom_usd": "0.010000",
    "episode_started_at": "2026-12-06T05:50:06+00:00",
    "hours_below": "0.0",
    "low_at": "2026-12-06T05:50:06+00:00",
    "low_usd": "0.006000",
    "observed_since": "2026-12-06T05:50:06+00:00",
    "rearm_hours_above": "24",
    "rearms_at": null,
    "spot_usd": "0.006000",
    "text": "NOCK $0.006000 is below your $0.010000 ladder bottom, for 0.0 h (since 2026-12-06 05:50 UTC). Lowest since crossing: $0.006000 (2026-12-06 05:50 UTC). Standing reserve $950.00: $950.00 of it is available, released below the bottom, as set."
  },
  "below": true,
  "bottom_usd": "0.010000",
  "buy": {
    "bottom_usd": "0.010000",
    "buy_usdc": "584.34",
    "limited_by": null,
    "nock_at_spot": "97390",
    "ranges": [
      {
        "label": "new v4 USDC/NOCK 3.00% position, ticks 267300 to 287700 (re-anchored from #3163450)",
        "method": "mint_math_reanchored",
        "nock": "49428",
        "note": null,
        "position_id": "uniswap-v4:base:3163450",
        "saved_usdc": "433.00",
        "usdc_at_bottom": "590.46",
        "usdc_at_spot": "157.46"
      },
      {
        "label": "Aero USDC/NOCK 0.30% (full range)",
        "method": "full_range_ratio",
        "nock": "37836",
        "note": null,
        "position_id": "aerodrome:base:0x770fe8fc9248c6382950a86e39a9391b41d59e0a",
        "saved_usdc": "151.34",
        "usdc_at_bottom": "378.36",
        "usdc_at_spot": "227.02"
      }
    ],
    "saved_usdc": "584.34",
    "spot_usd": "0.006000",
    "status": "stated",
    "text": "Waiting for this price saved $584.34: the same deposits (same ranges, same NOCK) would need $968.82 of USDC at the $0.010000 bottom and need $384.48 at $0.006000. The rule: buy NOCK with the USDC saved, $584.34, about 97390 NOCK at spot. A statement of the rule; NockNock signs nothing.",
    "usdc_left_after_tranches": "604.85",
    "venue": null,
    "venue_note": "No venue was quoted for this buy: NockNock quotes venues only for a due plan tranche."
  },
  "double": {
    "applied_multiple": "1.81",
    "doubled_add_usd": "908.05",
    "label": "×1.8: limited by NOCK above the floor",
    "limited_by": "nock",
    "min_room_below_pct": "20",
    "multiplier": "2",
    "nock_above_floor": "87264",
    "nock_in_tranches": "87264",
    "ranges": [
      {
        "in_range": true,
        "label": "v4 USDC/NOCK 3.00% #3163450",
        "nft_id": 3163450,
        "position_id": "uniswap-v4:base:3163450",
        "range_lower_usd": "0.00550148",
        "range_upper_usd": "0.04105518",
        "reanchor": {
          "add_usd": "454.02",
          "limited_by": "only 87264 NOCK sits above the hard floor (a range can sell its NOCK as price rises, so floor NOCK is never placed in LP)",
          "liquidity_raw": "755651419028757",
          "lower_multiple": "0.550148",
          "lower_usd": "0.00320607",
          "nock": "49428",
          "nock_raw": "494284792180583863030",
          "room_below_pct": "46.6",
          "tick_lower": 267300,
          "tick_spacing": 300,
          "tick_upper": 287700,
          "upper_multiple": "4.105518",
          "upper_usd": "0.02465409",
          "url": "https://app.uniswap.org/positions/add/new?chain=base&protocolVersion=v4&currencyA=0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913&currencyB=0x9B5E262cF9bb04869ab40b19AF91D2dc85761722&fee=%7B%22feeAmount%22%3A30000%2C%22isDynamic%22%3Afalse%2C%22tickSpacing%22%3A300%7D&priceRangeState=%7B%22fullRange%22%3Afalse%2C%22maxTick%22%3A287700%2C%22minTick%22%3A267300%2C%22priceInverted%22%3Afalse%7D&step=1",
          "url_note": null,
          "usdc": "157.45",
          "usdc_raw": "157459123",
          "usdc_share_pct": "34.7"
        },
        "room_below_pct": "8.3",
        "spot_usd": "0.006000",
        "status": "reanchored",
        "text": "v4 USDC/NOCK 3.00% #3163450: range $0.00550148 to $0.04105518; at $0.006000 it has 8.3% room below spot (1 − bottom/spot) and a deposit at spot is 6.4% USDC. 8.3% room below spot is less than the 20% operator_profile.below_bottom.min_room_below_pct, so the doubled deposit for it opens a new position instead: ticks 267300 to 287700 (tick spacing 300), $0.00320607 to $0.02465409, which is 0.550148× to 4.105518× spot, the range's own edges over the $0.010000 ladder bottom, rounded outward to the tick spacing; 46.6% room below spot, 34.7% USDC at spot. Deposit 157.45 USDC + 49428 NOCK ($454.02), limited: only 87264 NOCK sits above the hard floor (a range can sell its NOCK as price rises, so floor NOCK is never placed in LP). It opens a new position (a new NFT); NockNock signs nothing and picks the new position up from the chain afterwards.",
        "usdc_share_pct": "6.4"
      }
    ],
    "status": "applied",
    "text": "×1.8: limited by NOCK above the floor: $908.05 of deposits instead of the usual $502.90, while NOCK is below the $0.010000 ladder bottom and NOCK LP holds nothing. NOCK comes only from the 87264 NOCK strictly above the 100000 floor (no tolerance band); USDC from $989.31 of wallet USDC above the liquid floor (the standing reserve may fund it below the bottom, as set). In-range USDC/NOCK LP sells its USDC for NOCK as the price keeps falling: USDC the reserve counts inside a range is spent that way automatically, without a further directive.",
    "usdc_available": "989.31",
    "usdc_in_tranches": "384.46",
    "usual_add_usd": "502.90"
  },
  "reserve_available_usdc": "950.00",
  "reserve_released": true,
  "rules": [
    {
      "invalid": [],
      "missing": [],
      "rule": "alert",
      "status": "on",
      "text": "The alert rule is on."
    },
    {
      "invalid": [],
      "missing": [],
      "rule": "double",
      "status": "on",
      "text": "The double rule is on."
    },
    {
      "invalid": [],
      "missing": [],
      "rule": "reanchor",
      "status": "on",
      "text": "The reanchor rule is on."
    },
    {
      "invalid": [],
      "missing": [],
      "rule": "buy",
      "status": "on",
      "text": "The buy rule is on."
    },
    {
      "invalid": [],
      "missing": [],
      "rule": "signals",
      "status": "on",
      "text": "The signals rule is on."
    }
  ],
  "settings": {
    "operator_profile.below_bottom.bottom_market_max_fade_pct": "3",
    "operator_profile.below_bottom.bottom_market_min_rebound_pct": "5",
    "operator_profile.below_bottom.bottom_no_new_low_hours": "6",
    "operator_profile.below_bottom.bottom_nock_max_above_low_pct": "10",
    "operator_profile.below_bottom.knife_new_low_hours": "12",
    "operator_profile.below_bottom.lookback_hours": "72",
    "operator_profile.below_bottom.lp_multiplier": "2",
    "operator_profile.below_bottom.min_room_below_pct": "20",
    "operator_profile.below_bottom.rearm_hours_above": "24",
    "operator_profile.below_bottom.reserve_funds_below_bottom": "true",
    "operator_profile.ladder_bottom_usd": "0.01"
  },
  "signals": null,
  "spot_usd": "0.006000",
  "statement": "Below the ladder bottom (#198): the alert, the doubled LP tranches and the buy follow your below_bottom settings; the market signals are descriptive only and change no amount."
};

export const LP_REBUILD_REANCHORED_0006: LpRebuild = {
  "actual_usd": "0.00",
  "excluded": [],
  "floor_tolerance_nock": "10000",
  "gap_usd": "502.91",
  "status": "under_target",
  "suggestions": [
    {
      "add_usd": "454.02",
      "amount0": "157.45",
      "amount1": "49428",
      "current_usd": "0.00",
      "label": "new v4 USDC/NOCK 3.00% position, ticks 267300 to 287700 (re-anchored from #3163450)",
      "limited_by": "only 87264 NOCK sits above the hard floor (a range can sell its NOCK as price rises, so floor NOCK is never placed in LP)",
      "new_position": true,
      "nft_id": 0,
      "nock_sold_out_at_multiple": "4.11",
      "position_id": "uniswap-v4:base:3163450",
      "protocol": "uniswap-v4",
      "target_usd": "502.91",
      "token0_symbol": "USDC",
      "token1_symbol": "NOCK",
      "url": "https://app.uniswap.org/positions/add/new?chain=base&protocolVersion=v4&currencyA=0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913&currencyB=0x9B5E262cF9bb04869ab40b19AF91D2dc85761722&fee=%7B%22feeAmount%22%3A30000%2C%22isDynamic%22%3Afalse%2C%22tickSpacing%22%3A300%7D&priceRangeState=%7B%22fullRange%22%3Afalse%2C%22maxTick%22%3A287700%2C%22minTick%22%3A267300%2C%22priceInverted%22%3Afalse%7D&step=1"
    },
    {
      "add_usd": "454.03",
      "amount0": "227.01",
      "amount1": "37836",
      "current_usd": "0.00",
      "label": "Aero USDC/NOCK 0.30% (full range)",
      "limited_by": "only 87264 NOCK sits above the hard floor (a range can sell its NOCK as price rises, so floor NOCK is never placed in LP)",
      "nft_id": 0,
      "nock_sold_out_at_multiple": null,
      "position_id": "aerodrome:base:0x770fe8fc9248c6382950a86e39a9391b41d59e0a",
      "protocol": "aerodrome",
      "target_usd": "502.91",
      "token0_symbol": "USDC",
      "token1_symbol": "NOCK",
      "url": "https://app.aero.xyz/deposit/8453-0x770fe8fc9248c6382950a86e39a9391b41d59e0a"
    }
  ],
  "target_usd": "502.91",
  "target_weight_bps": 2000,
  "worst_case_nock": "100000"
};
