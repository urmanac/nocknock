/**
 * Below the ladder bottom (issue #198): the worker's own block for the operator's wallet as
 * stored at 2026-12-06T05:50:06Z (NOCK $0.009598 under the $0.01 bottom, NOCK LP empty),
 * copied from ingestion-worker/testdata/below_bottom/golden_below_bottom_text.json. The
 * alert's 0.0 h is that golden's: it was computed with no previous snapshot.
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
    "multiplier": "2",
    "nock_above_floor": "87264",
    "nock_in_tranches": "79511",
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
    "text": "NOCK $0.009598 is below your $0.010000 ladder bottom, for 0.0 h (since 2026-12-06 05:50 UTC). Lowest since crossing: $0.009598 (2026-12-06 05:50 UTC). Standing reserve $950.00: $950.00 of it is available, released below the bottom, as set. LP tranches: ×2 of the usual: $1287.22 of deposits instead of the usual $643.60, while NOCK is below the $0.010000 ladder bottom and NOCK LP holds nothing. NOCK comes only from the 87264 NOCK strictly above the 100000 floor (no tolerance band); USDC from $954.13 of wallet USDC above the liquid floor (the standing reserve may fund it below the bottom, as set). In-range USDC/NOCK LP sells its USDC for NOCK as the price keeps falling: USDC the reserve counts inside a range is spent that way automatically, without a further directive. Buy: Waiting for this price saved $47.52: the same deposits (same ranges, same NOCK) would need $571.61 of USDC at the $0.010000 bottom and need $524.09 at $0.009598. The rule: buy NOCK with the USDC saved, $47.52, about 4951 NOCK at spot. A statement of the rule; NockNock signs nothing.",
    "tier": "top",
    "title": "NOCK BELOW THE LADDER BOTTOM",
    "what_changed": "NOCK is below your $0.010000 ladder bottom.",
    "would_sign": null
  }
];
