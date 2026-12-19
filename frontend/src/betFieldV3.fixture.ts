/**
 * A Uniswap v3 WETH/NOCK bet on the field (#211), on real data.
 *
 * BET_FIELD_V3 is ingestion-worker/testdata/bets/live_v3_bet_2026-12-19.json without its
 * positions and pool rows: the deployed worker's snapshot of 2026-12-19 19:04 UTC, with the
 * operator's v3 bet #6991992 (the 1% pool, valued at its own pool's price) beside two Aero
 * CL bets. betField.test.ts checks the copy against the file when it is present.
 */
import type { BetSuggestion } from './betSuggestion';

export const BET_FIELD_V3 = {
  "bet_suggestion": {
    "bets": [
      {
        "aero_note": null,
        "earns": "swap_fees",
        "fees_note": null,
        "fees_usd": "0.053316",
        "high_usd": "0.01355643",
        "in_bet_pool": false,
        "line": "Bet $0.009271\u2013$0.01356 per NOCK on Uniswap v3 1.00%: in range; $226.38 now; $0.053316 of swap fees uncollected (WETH and NOCK, not AERO).",
        "low_usd": "0.00927090",
        "nock": "9312.072676",
        "nock_per_weth_high": "166841",
        "nock_per_weth_low": "114099",
        "nock_usd": "105.79",
        "position_id": "uniswap-v3:base:6991992",
        "price_from": "own_pool",
        "source": null,
        "staked": false,
        "status": "in_range",
        "tick_lower": 70400,
        "tick_upper": 74200,
        "unclaimed_aero": null,
        "unclaimed_aero_usd": null,
        "value_usd": "226.38",
        "venue": "Uniswap v3 1.00%",
        "weth": "0.078148",
        "weth_usd": "120.88"
      },
      {
        "aero_note": null,
        "earns": "aero",
        "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
        "fees_usd": null,
        "high_usd": "0.01251422",
        "in_bet_pool": true,
        "line": "Bet $0.01155\u2013$0.01251 per NOCK: out of range, cashed out: it holds only NOCK; $42.14 now; 7.26 AERO earned ($2.90).",
        "low_usd": "0.01155212",
        "nock": "3719.852975",
        "nock_per_weth_high": "133895",
        "nock_per_weth_low": "123601",
        "nock_usd": "42.25",
        "position_id": "aerodrome-cl:base:8301529",
        "price_from": "bet_pool",
        "source": "tracked",
        "staked": true,
        "status": "out_of_range",
        "tick_lower": 71200,
        "tick_upper": 72000,
        "unclaimed_aero": "7.260740",
        "unclaimed_aero_usd": "2.90",
        "value_usd": "42.14",
        "venue": "Aero CL",
        "weth": "0.000000",
        "weth_usd": "0.00"
      },
      {
        "aero_note": null,
        "earns": "aero",
        "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
        "fees_usd": null,
        "high_usd": "0.01155212",
        "in_bet_pool": true,
        "line": "Bet $0.01066\u2013$0.01155 per NOCK: in range; $43.68 now; 5.14 AERO earned ($2.05).",
        "low_usd": "0.01066400",
        "nock": "826.926561",
        "nock_per_weth_high": "145046",
        "nock_per_weth_low": "133895",
        "nock_usd": "9.39",
        "position_id": "aerodrome-cl:base:8777750",
        "price_from": "bet_pool",
        "source": "tracked",
        "staked": true,
        "status": "in_range",
        "tick_lower": 72000,
        "tick_upper": 72800,
        "unclaimed_aero": "5.135705",
        "unclaimed_aero_usd": "2.05",
        "value_usd": "43.68",
        "venue": "Aero CL",
        "weth": "0.022181",
        "weth_usd": "34.31"
      }
    ],
    "heavy_side": {
      "anchor": "#bet-field",
      "bets_counted": 3,
      "bets_left_out": 0,
      "block": 72583352,
      "crossing": null,
      "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
      "heavy_bets": [],
      "invalid": null,
      "left_out": [],
      "levels_pct": null,
      "nock_pct": "50.4",
      "nock_usd": "157.43",
      "previous": {
        "block": 72581359,
        "nock_pct": "60.1",
        "reason": null,
        "status": "known",
        "weth_pct": "39.9"
      },
      "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
      "statement": "A measurement of the bet field, each bet at its own pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
      "status": "no_setting",
      "text": "Bet field: 50.4% NOCK, 49.6% WETH; no heavy-side levels are configured (operator_profile.nock_bets.heavy_side_levels_pct).",
      "total_usd": "312.62",
      "weth_pct": "49.6",
      "weth_usd": "155.19"
    },
    "pool": {
      "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
      "block": 72583352,
      "fee_pct": "0.97",
      "fee_pips": 9700,
      "gauge": "0x3bf70c880adc8370917994ab0df68e763b7a60fd",
      "label": "the Aero CL200 WETH/NOCK 0.97% pool",
      "liquidity": "211950298028410142221",
      "nock_per_weth": "136190",
      "sqrt_price_x96": "0000000000000000000000000000000000000024e799cdd5c8be29566bb0c29b",
      "tick": 72170,
      "tick_spacing": 200,
      "token0": "0x4200000000000000000000000000000000000006",
      "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722",
      "usd_per_nock": "0.01135741"
    }
  },
  "eth_price_usd": "1546.77",
  "from": "GET /v1/snapshot/latest of the deployed worker (branch feat/211-v3-bet-in-field, snapshot 2.17.0 with the #211 fields), 2026-12-19; only the parts the bet field reads",
  "meta": {
    "generated_at": "2026-12-19T19:04:15.952974782Z",
    "snapshot_id": "661310a4-d62a-440c-9c44-96be82c90df7",
    "state_hash": "145fd4d94d2f287801543cb128e61e84474ac8dee14fe6f12235215819c7e8ed",
    "version": "2.17.0"
  }
};

/** The recorded bets and pool as a bet card (the parts the bet field reads). */
export const BET_FIELD_V3_CARD = BET_FIELD_V3.bet_suggestion as unknown as BetSuggestion;
export const BET_FIELD_V3_ETH = Number(BET_FIELD_V3.eth_price_usd);
