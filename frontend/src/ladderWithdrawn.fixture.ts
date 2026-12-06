/**
 * A ladder suggestion whose three rungs were all withdrawn: `derived_metrics.ladder_suggestion`
 * from the live snapshot of 2026-12-06, a verbatim copy of
 * ingestion-worker/testdata/exit/ladder_suggestion_3_withdrawn.json, which the worker
 * saved for the quiet-line wording defect ("Ladder: all 0 rungs deployed").
 * LadderShapeChart.render.test.tsx checks the copy against the file when the worker
 * directory is present.
 */
import type { LadderSuggestion } from './ladderSuggestion';

export const LADDER_3_WITHDRAWN = {
  "after_deposit": null,
  "assumptions": [
    "The amounts are your own shape (operator_profile.ladder_rungs): until a near or deep rung is deposited it is sized to what the standing reserve allows at the gate price; from then on that rung fixes the plan. When the reserve allows less than what is left, every deposit is cut in proportion and the shortfall is stated. Fees and gas are not counted in them.",
    "A cap is in range now and holds NOCK; every other rung holds only USDC now and earns no fees until NOCK falls to its top.",
    "Each rung is measured by its liquidity, which does not change with the price: a deposited rung stays deposited when the price moves, and only what is left is listed. A remainder under $1.00 is not offered.",
    "The ladder's USDC is outside the NOCK LP target and the rebuild: the two are separate figures.",
    "Each fee line is a past measurement on our own tracked range scaled to the rung's liquidity: an estimate, not a forecast."
  ],
  "candidates": null,
  "excluded": [],
  "fit": null,
  "found_note": null,
  "freshness_rule": "Shown only while the snapshot is fresh: the dashboard's sync status is not stale, or the worker's health is ok.",
  "gates": null,
  "headline": "Ladder: nothing is left to deposit (3 withdrawn).",
  "id": "ladder_suggestion:NOCK",
  "minimum_usdc": "1.00",
  "mint_note": null,
  "missing": [],
  "numbers": null,
  "outcomes": [],
  "picture": null,
  "reason": "Nothing is left to deposit: of the 3 rungs of your shape, 3 withdrawn. Their readings are in the Ladders card.",
  "rungs": [],
  "sentence": null,
  "shape": {
    "below_minimum": 0,
    "deployed": 0,
    "found": 0,
    "held": 0,
    "left": 0,
    "none": 0,
    "of": 3,
    "over": 0,
    "passed": 0,
    "rest_rule": "frozen by the near rung already deposited (the first deposited, by its deposit block): its $111.09 of USDC at its top is its share of $740.60, which the near and deep shares divide; it does not move with the price",
    "rest_usdc": "740.60",
    "rungs": [
      {
        "bounds_usd": {
          "high": "0.01353085",
          "low": "0.01313098"
        },
        "counterparts": [
          "uniswap-v4:base:3244699"
        ],
        "deployed_nock": "0.0000",
        "deployed_usdc": "0.00",
        "found": [],
        "holds_now": {
          "nock": "0.0000",
          "usdc": "0.00"
        },
        "in_range_now": false,
        "index": 1,
        "note": null,
        "of": 3,
        "over_by_usdc": null,
        "reason": "it holds no liquidity now; it is not offered again (re-laddering is #169's)",
        "remaining_nock": "0.0000",
        "remaining_usdc": "0.00",
        "rung": "cap",
        "status": "withdrawn",
        "target_liquidity": "1595712642669859",
        "target_nock": "0.0000",
        "target_usdc": "0.00",
        "text": "Deposit 1 of 3 (cap): withdrawn. It holds no liquidity now; it is not offered again (re-laddering is #169's).",
        "tick_lower": 273300,
        "tick_upper": 273600,
        "tracked_liquidity": "1595712642669859"
      },
      {
        "bounds_usd": {
          "high": "0.01313098",
          "low": "0.01096801"
        },
        "counterparts": [
          "uniswap-v4:base:3244700"
        ],
        "deployed_nock": null,
        "deployed_usdc": "111.09",
        "found": [],
        "holds_now": {
          "nock": "0.0000",
          "usdc": "0.00"
        },
        "in_range_now": false,
        "index": 2,
        "note": null,
        "of": 3,
        "over_by_usdc": null,
        "reason": "it holds no liquidity now; it is not offered again (re-laddering is #169's)",
        "remaining_nock": "0.0000",
        "remaining_usdc": "0.00",
        "rung": "near",
        "status": "withdrawn",
        "target_liquidity": "1126422639810375",
        "target_nock": null,
        "target_usdc": "111.09",
        "text": "Deposit 2 of 3 (near rung): withdrawn. It holds no liquidity now; it is not offered again (re-laddering is #169's).",
        "tick_lower": 273600,
        "tick_upper": 275400,
        "tracked_liquidity": "1126422639810375"
      },
      {
        "bounds_usd": {
          "high": "0.01096801",
          "low": "0.01002405"
        },
        "counterparts": [
          "uniswap-v4:base:3244701"
        ],
        "deployed_nock": null,
        "deployed_usdc": "629.52",
        "found": [],
        "holds_now": {
          "nock": "0.0000",
          "usdc": "0.00"
        },
        "in_range_now": false,
        "index": 3,
        "note": null,
        "of": 3,
        "over_by_usdc": null,
        "reason": "it holds no liquidity now; it is not offered again (re-laddering is #169's)",
        "remaining_nock": "0.0000",
        "remaining_usdc": "0.00",
        "rung": "deep",
        "status": "withdrawn",
        "target_liquidity": "13660995725341992",
        "target_nock": null,
        "target_usdc": "629.51",
        "text": "Deposit 3 of 3 (deep rung): withdrawn. It holds no liquidity now; it is not offered again (re-laddering is #169's).",
        "tick_lower": 275400,
        "tick_upper": 276300,
        "tracked_liquidity": "13661212735329632"
      }
    ],
    "source": "operator_profile.ladder_rungs",
    "status": "deployed",
    "total_usdc": "740.60",
    "tracked_usdc": "0.00",
    "unmatched": [
      {
        "deployed_usdc": "0.00",
        "note": "it fills no configured rung; the reserve gate counts what it holds like any other range",
        "position_id": "uniswap-v4:base:3249844",
        "reason": "every configured cap rung already has a tracked counterpart",
        "rung": "cap",
        "tick_lower": 271800,
        "tick_upper": 273600
      }
    ]
  },
  "shown": false,
  "stated": null,
  "statement": "A measurement from this cycle's reads of what your ladder shape would do. NockNock does not choose the shape, the bottom or the amounts, builds no transaction, and signs and sends nothing.",
  "status": "ladder_deployed",
  "tier": "top",
  "token": "NOCK",
  "tracked": [
    {
      "label": "v4 USDC/NOCK 3.00% #3244699",
      "position_id": "uniswap-v4:base:3244699",
      "rung": "cap",
      "source": "tracked",
      "state": "empty"
    },
    {
      "label": "v4 USDC/NOCK 3.00% #3244700",
      "position_id": "uniswap-v4:base:3244700",
      "rung": "near",
      "source": "tracked",
      "state": "empty"
    },
    {
      "label": "v4 USDC/NOCK 3.00% #3244701",
      "position_id": "uniswap-v4:base:3244701",
      "rung": "deep",
      "source": "tracked",
      "state": "empty"
    },
    {
      "label": "v4 USDC/NOCK 3.00% #3249844",
      "position_id": "uniswap-v4:base:3249844",
      "rung": "cap",
      "source": "tracked",
      "state": "empty"
    }
  ],
  "wallet_after": null,
  "what_changed": null
} as unknown as LadderSuggestion;
