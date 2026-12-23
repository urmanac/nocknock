/**
 * The bet field (#196) on real data.
 *
 * - BET_FIELD_GOLDEN is ingestion-worker/testdata/bets/golden_bet_field.json, which
 *   tests_bets.rs writes from the deployed worker's snapshot of 2026-12-06 16:15 UTC (four
 *   tracked bets, the Aero CL200 WETH/NOCK pool at tick 72174, ETH/USD 1455.68), with the
 *   2.16.0 fields. betField.test.ts checks the copy against the file when it is present.
 * - BET_FIELD_LIVE is that snapshot's derived_metrics.bet_suggestion as the worker served
 *   it (2.13.0), with its bets[] replaced by the golden's: the worker test proves every
 *   2.13.0 field of each bet is unchanged, so only the four 2.16.0 fields differ.
 * - BET_FIELD_HISTORY is every stored snapshot with a bet card that GET
 *   /v1/snapshot/historical returned for the recorded times from 2026-11-29 to 2026-12-05
 *   (snapshot 2.12.0, before the 2.16.0 fields), trimmed to the parts the bet field reads.
 */
import type { BetSuggestion } from './betSuggestion';
import type { HistoryEntry } from './timeline';

export const BET_FIELD_GOLDEN = {
  "bets": [
    {
      "aero_note": null,
      "earns": "aero",
      "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
      "fees_usd": null,
      "high_usd": "0.01003599",
      "in_bet_pool": true,
      "line": "Bet $0.009264\u2013$0.01004 per NOCK: out of range, cashed out: it holds only WETH; $39.12 now; 3.42 AERO earned ($1.12).",
      "low_usd": "0.00926442",
      "nock": "0.000000",
      "nock_per_weth_high": "157126",
      "nock_per_weth_low": "145046",
      "nock_usd": "0.00",
      "position_id": "aerodrome-cl:base:6543553",
      "price_from": "bet_pool",
      "source": "tracked",
      "staked": true,
      "status": "out_of_range",
      "tick_lower": 72800,
      "tick_upper": 73600,
      "unclaimed_aero": "3.419925",
      "unclaimed_aero_usd": "1.12",
      "value_usd": "39.12",
      "venue": "Aero CL",
      "weth": "0.026873",
      "weth_usd": "39.12"
    },
    {
      "aero_note": null,
      "earns": "aero",
      "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
      "fees_usd": null,
      "high_usd": "0.01131548",
      "in_bet_pool": true,
      "line": "Bet $0.01045\u2013$0.01132 per NOCK: in range; $40.38 now; 2.95 AERO earned ($0.97).",
      "low_usd": "0.01044554",
      "nock": "2781.476608",
      "nock_per_weth_high": "139359",
      "nock_per_weth_low": "128645",
      "nock_usd": "29.72",
      "position_id": "aerodrome-cl:base:6556250",
      "price_from": "bet_pool",
      "source": "tracked",
      "staked": true,
      "status": "in_range",
      "tick_lower": 71600,
      "tick_upper": 72400,
      "unclaimed_aero": "2.951028",
      "unclaimed_aero_usd": "0.97",
      "value_usd": "40.38",
      "venue": "Aero CL",
      "weth": "0.008069",
      "weth_usd": "11.75"
    },
    {
      "aero_note": null,
      "earns": "aero",
      "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
      "fees_usd": null,
      "high_usd": "0.01201515",
      "in_bet_pool": true,
      "line": "Bet $0.01109\u2013$0.01202 per NOCK: out of range, cashed out: it holds only NOCK; $37.68 now; 0.52 AERO earned ($0.17).",
      "low_usd": "0.01109143",
      "nock": "3660.201785",
      "nock_per_weth_high": "131244",
      "nock_per_weth_low": "121154",
      "nock_usd": "39.11",
      "position_id": "aerodrome-cl:base:6565296",
      "price_from": "bet_pool",
      "source": "tracked",
      "staked": true,
      "status": "out_of_range",
      "tick_lower": 71000,
      "tick_upper": 71800,
      "unclaimed_aero": "0.520227",
      "unclaimed_aero_usd": "0.17",
      "value_usd": "37.68",
      "venue": "Aero CL",
      "weth": "0.000000",
      "weth_usd": "0.00"
    },
    {
      "aero_note": null,
      "earns": "aero",
      "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
      "fees_usd": null,
      "high_usd": "0.01065655",
      "in_bet_pool": true,
      "line": "Bet $0.009837\u2013$0.01066 per NOCK: out of range, cashed out: it holds only WETH; $40.98 now; 0.01 AERO earned ($0.00).",
      "low_usd": "0.00983727",
      "nock": "0.000000",
      "nock_per_weth_high": "147976",
      "nock_per_weth_low": "136600",
      "nock_usd": "0.00",
      "position_id": "aerodrome-cl:base:6727969",
      "price_from": "bet_pool",
      "source": "tracked",
      "staked": true,
      "status": "out_of_range",
      "tick_lower": 72200,
      "tick_upper": 73000,
      "unclaimed_aero": "0.010656",
      "unclaimed_aero_usd": "0.00",
      "value_usd": "40.98",
      "venue": "Aero CL",
      "weth": "0.028153",
      "weth_usd": "40.98"
    }
  ],
  "eth_price_usd": "1455.68",
  "from": "testdata/bets/live_bets_2026-12-06.json, rebuilt by tests_bets.rs::live_bet_card",
  "generated_at": "2026-12-06T16:15:10.644071363Z",
  "pool": {
    "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
    "block": 66916618,
    "fee_pct": "0.97",
    "fee_pips": 9700,
    "gauge": "0x3bf70c880adc8370917994ab0df68e763b7a60fd",
    "label": "the Aero CL200 WETH/NOCK 0.97% pool",
    "liquidity": "174849257812608291552",
    "nock_per_weth": "136245",
    "sqrt_price_x96": "0000000000000000000000000000000000000024e9ad931b2c80d551fe8b7af3",
    "tick": 72174,
    "tick_spacing": 200,
    "token0": "0x4200000000000000000000000000000000000006",
    "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722",
    "usd_per_nock": "0.01068429"
  }
};

export const BET_FIELD_LIVE: BetSuggestion = {
  "after_deposit": "After you deposit there is nothing to copy or configure. The Aero app stakes the bet in the pool's gauge (its default, rewards=aero), and NockNock reads that gauge for your wallet's stakes at the start of every cycle (CHECK NOW runs one at once). A bet your wallet deposited itself into this pool is tracked by itself; anything else it finds staked there waits for one tap.",
  "assumptions": [
    "Both sides are valued at the pool's price: WETH at this cycle's ETH/USD, NOCK at the pool's own NOCK per WETH.",
    "The amounts are exact for the pool's price this cycle; the app recomputes the other side from whichever amount is typed.",
    "Staked in the gauge, a bet earns AERO instead of swap fees: it has no LP-claimable fee figure.",
    "A bet that leaves its range holds one token only and earns nothing more; it counts as cashed out and does not stop a new one.",
    "The outcomes hold ETH/USD constant: a NOCK/USD move is the same NOCK/ETH move."
  ],
  "bets": [
    {
      "aero_note": null,
      "earns": "aero",
      "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
      "fees_usd": null,
      "high_usd": "0.01003599",
      "in_bet_pool": true,
      "line": "Bet $0.009264\u2013$0.01004 per NOCK: out of range, cashed out: it holds only WETH; $39.12 now; 3.42 AERO earned ($1.12).",
      "low_usd": "0.00926442",
      "nock": "0.000000",
      "nock_per_weth_high": "157126",
      "nock_per_weth_low": "145046",
      "nock_usd": "0.00",
      "position_id": "aerodrome-cl:base:6543553",
      "price_from": "bet_pool",
      "source": "tracked",
      "staked": true,
      "status": "out_of_range",
      "tick_lower": 72800,
      "tick_upper": 73600,
      "unclaimed_aero": "3.419925",
      "unclaimed_aero_usd": "1.12",
      "value_usd": "39.12",
      "venue": "Aero CL",
      "weth": "0.026873",
      "weth_usd": "39.12"
    },
    {
      "aero_note": null,
      "earns": "aero",
      "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
      "fees_usd": null,
      "high_usd": "0.01131548",
      "in_bet_pool": true,
      "line": "Bet $0.01045\u2013$0.01132 per NOCK: in range; $40.38 now; 2.95 AERO earned ($0.97).",
      "low_usd": "0.01044554",
      "nock": "2781.476608",
      "nock_per_weth_high": "139359",
      "nock_per_weth_low": "128645",
      "nock_usd": "29.72",
      "position_id": "aerodrome-cl:base:6556250",
      "price_from": "bet_pool",
      "source": "tracked",
      "staked": true,
      "status": "in_range",
      "tick_lower": 71600,
      "tick_upper": 72400,
      "unclaimed_aero": "2.951028",
      "unclaimed_aero_usd": "0.97",
      "value_usd": "40.38",
      "venue": "Aero CL",
      "weth": "0.008069",
      "weth_usd": "11.75"
    },
    {
      "aero_note": null,
      "earns": "aero",
      "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
      "fees_usd": null,
      "high_usd": "0.01201515",
      "in_bet_pool": true,
      "line": "Bet $0.01109\u2013$0.01202 per NOCK: out of range, cashed out: it holds only NOCK; $37.68 now; 0.52 AERO earned ($0.17).",
      "low_usd": "0.01109143",
      "nock": "3660.201785",
      "nock_per_weth_high": "131244",
      "nock_per_weth_low": "121154",
      "nock_usd": "39.11",
      "position_id": "aerodrome-cl:base:6565296",
      "price_from": "bet_pool",
      "source": "tracked",
      "staked": true,
      "status": "out_of_range",
      "tick_lower": 71000,
      "tick_upper": 71800,
      "unclaimed_aero": "0.520227",
      "unclaimed_aero_usd": "0.17",
      "value_usd": "37.68",
      "venue": "Aero CL",
      "weth": "0.000000",
      "weth_usd": "0.00"
    },
    {
      "aero_note": null,
      "earns": "aero",
      "fees_note": "not LP-claimable (staked: swap fees on staked liquidity go to the gauge)",
      "fees_usd": null,
      "high_usd": "0.01065655",
      "in_bet_pool": true,
      "line": "Bet $0.009837\u2013$0.01066 per NOCK: out of range, cashed out: it holds only WETH; $40.98 now; 0.01 AERO earned ($0.00).",
      "low_usd": "0.00983727",
      "nock": "0.000000",
      "nock_per_weth_high": "147976",
      "nock_per_weth_low": "136600",
      "nock_usd": "0.00",
      "position_id": "aerodrome-cl:base:6727969",
      "price_from": "bet_pool",
      "source": "tracked",
      "staked": true,
      "status": "out_of_range",
      "tick_lower": 72200,
      "tick_upper": 73000,
      "unclaimed_aero": "0.010656",
      "unclaimed_aero_usd": "0.00",
      "value_usd": "40.98",
      "venue": "Aero CL",
      "weth": "0.028153",
      "weth_usd": "40.98"
    }
  ],
  "detection": {
    "checked_at_block": 66916618,
    "deferred": 0,
    "reason": null,
    "refresh_deferred": 0,
    "staked_in_gauge": 4,
    "statement": "NockNock reads the bet pool's gauge for the NFTs your wallet staked there. It tracks one by itself only when your wallet sent the deposit, the NFT was minted to the Aero router and moved to the gauge in that same transaction, and the pool is the bet pool; anything else waits for one tap and is not counted until then. It never signs or sends.",
    "status": "ok",
    "unread": 0
  },
  "floor_crossing": null,
  "found_not_counted": [],
  "gas": {
    "above_floor_eth": "0.119387",
    "deposit_token": "ETH",
    "eth_usdc_ranges": 1,
    "eth_usdc_ranges_weth": "0.000000",
    "gas_floor_eth": "0.005",
    "needed_eth": "0.014597",
    "short_by_eth": null,
    "state": "covered",
    "text": "Gas floor: the wallet holds 0.1187 ETH and 0.0057 WETH; 0.1194 ETH is above your 0.005 ETH gas floor, and the bet's ETH side is 0.0146 WETH. The wallet's WETH does not cover it and its ETH does, so the link deposits native ETH.",
    "wallet_eth": "0.118722",
    "wallet_weth": "0.005665"
  },
  "gates": [
    {
      "gate": "settings",
      "status": "pass",
      "text": "Settings: all set."
    },
    {
      "gate": "gas_floor",
      "status": "pass",
      "text": "Gas floor: the wallet holds 0.1187 ETH and 0.0057 WETH; 0.1194 ETH is above your 0.005 ETH gas floor, and the bet's ETH side is 0.0146 WETH. The wallet's WETH does not cover it and its ETH does, so the link deposits native ETH."
    },
    {
      "gate": "nock_floor",
      "status": "pass",
      "text": "NOCK floor: total NOCK held is 192,170, at or above your 100,000 NOCK floor; NOCK moved into a bet is still held."
    },
    {
      "gate": "no_bet_in_range",
      "status": "fail",
      "text": "A bet is in range (1 of 4 tracked): it is shown instead of a new one."
    }
  ],
  "headline": "Bets: a bet is in range. No new one is suggested.",
  "id": "bet_suggestion:WETH/NOCK",
  "invalid": [],
  "missing": [],
  "nock": {
    "floor": "100000",
    "needed_nock": "1755.1853",
    "text": "NOCK floor: total NOCK held is 192,170, at or above your 100,000 NOCK floor; NOCK moved into a bet is still held.",
    "total_held": "192170",
    "wallet_nock": "185727.8533"
  },
  "pool": {
    "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
    "block": 66916618,
    "fee_pct": "0.97",
    "fee_pips": 9700,
    "gauge": "0x3bf70c880adc8370917994ab0df68e763b7a60fd",
    "label": "the Aero CL200 WETH/NOCK 0.97% pool",
    "liquidity": "174849257812608291552",
    "nock_per_weth": "136245",
    "sqrt_price_x96": "0000000000000000000000000000000000000024e9ad931b2c80d551fe8b7af3",
    "tick": 72174,
    "tick_spacing": 200,
    "token0": "0x4200000000000000000000000000000000000006",
    "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722",
    "usd_per_nock": "0.01068429"
  },
  "reason": "A bet is in range (1 of 4 tracked): it is shown instead of a new one.",
  "settings": {
    "bet_usd": "40.00",
    "gas_floor_eth": "0.005",
    "pool": "0x957256c98d61A714081DE2EE70ae3A96c9b40874",
    "width_pct": null,
    "width_ticks": 400,
    "width_ticks_used": 400
  },
  "shown": false,
  "statement": "A measurement from this cycle's reads of what a bet would be. NockNock does not choose its size, width or pool, builds no transaction, and signs and sends nothing.",
  "status": "bet_in_range",
  "suggestion": {
    "amount0_raw": "14596994126859186",
    "amount1_raw": "17551853168346765774",
    "bet_usd": "40.00",
    "deposit_token": "ETH",
    "high_pct": "+3.8%",
    "high_usd": "0.01109143",
    "link": {
      "amounts_to_enter": "Amounts to enter in the Aero app: 0.014597 ETH and 1755.19 NOCK",
      "format_note": "The link opens the bet pool's deposit page with the range filled in. The Aero app has no amount in its link: type the amounts shown here. Check the pool and the range in the app against the figures here.",
      "host": "app.aero.xyz",
      "native": true,
      "not_prefilled": [
        "amounts"
      ],
      "prefilled": [
        "pool",
        "range ticks"
      ],
      "url": "https://app.aero.xyz/deposit/8453-0x957256c98d61A714081DE2EE70ae3A96c9b40874?range=custom&tickLow=71800&tickHigh=72600&native=true"
    },
    "liquidity": "25614473216924170487",
    "low_pct": "-4.2%",
    "low_usd": "0.01023872",
    "nock": "1755.19",
    "nock_usd": "18.75",
    "outcomes": [
      {
        "kind": "fall",
        "text": "If NOCK falls to $0.01024 (-4.2%) or below, the bet holds only NOCK: about 3,787 NOCK, its WETH spent buying NOCK."
      },
      {
        "kind": "rise",
        "text": "If NOCK rises to $0.01109 (+3.8%) or above, the bet holds only WETH: about 0.0277 WETH, its NOCK sold."
      },
      {
        "kind": "staked",
        "text": "Staked in the gauge it earns AERO while in range; its swap fees go to the gauge, so it has no LP-claimable fee."
      }
    ],
    "pool_usd_per_nock": "0.01068346",
    "range_text": "$0.01024\u2013$0.01109 per NOCK (-4.2% to +3.8% of the pool's $0.01068), ticks 71800..72600, \u00b1400 ticks rounded to the pool's 200-tick spacing.",
    "staked": true,
    "tick_lower": 71800,
    "tick_upper": 72600,
    "value_usd": "40.00",
    "weth": "0.014597",
    "weth_usd": "21.25",
    "width": "\u00b1400 ticks"
  },
  "tier": "quiet"
};

/** The live snapshot data around the card: ETH/USD of the same cycle. */
export const BET_FIELD_LIVE_DATA = { derived_metrics: { bet_suggestion: BET_FIELD_LIVE, global_status: { eth_price_usd: "1455.68" } } };
export const BET_FIELD_LIVE_GENERATED_AT = "2026-12-06T16:15:10.644071363Z";

export const BET_FIELD_HISTORY: Array<HistoryEntry & { meta: { generated_at: string; version: string } }> = [
  {
    "meta": {
      "generated_at": "2026-11-29T02:56:19.952808Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1644.51"
        },
        "bet_suggestion": {
          "status": "ready",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 63652994,
            "tick": 71172,
            "nock_per_weth": "123255",
            "usd_per_nock": "0.01334229",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": []
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-11-29T05:56:20.227594Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1651.42"
        },
        "bet_suggestion": {
          "status": "ready",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 63706994,
            "tick": 71629,
            "nock_per_weth": "129019",
            "usd_per_nock": "0.01279986",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:5477100",
              "status": "out_of_range",
              "tick_lower": 70800,
              "tick_upper": 71600,
              "nock": "3032.771810",
              "weth": "0.000000",
              "value_usd": "39.44",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-11-29T11:56:20.612055Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1634.70"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 63814994,
            "tick": 71408,
            "nock_per_weth": "126199",
            "usd_per_nock": "0.01295338",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:5477100",
              "status": "in_range",
              "tick_lower": 70800,
              "tick_upper": 71600,
              "nock": "2293.904602",
              "weth": "0.005799",
              "value_usd": "39.31",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-11-30T11:56:22.144355Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1652.40"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 64246994,
            "tick": 70691,
            "nock_per_weth": "117467",
            "usd_per_nock": "0.01406687",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:5477100",
              "status": "out_of_range",
              "tick_lower": 70800,
              "tick_upper": 71600,
              "nock": "0.000000",
              "weth": "0.024537",
              "value_usd": "40.54",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:5560041",
              "status": "in_range",
              "tick_lower": 70400,
              "tick_upper": 71200,
              "nock": "1039.466384",
              "weth": "0.015340",
              "value_usd": "39.89",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:5584842",
              "status": "out_of_range",
              "tick_lower": 69600,
              "tick_upper": 70400,
              "nock": "1858.242910",
              "weth": "0.000000",
              "value_usd": "25.99",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-01T11:56:22.046832Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1708.90"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 64678994,
            "tick": 70415,
            "nock_per_weth": "114270",
            "usd_per_nock": "0.01495495",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:5477100",
              "status": "out_of_range",
              "tick_lower": 70800,
              "tick_upper": 71600,
              "nock": "0.000000",
              "weth": "0.024537",
              "value_usd": "41.93",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:5560041",
              "status": "in_range",
              "tick_lower": 70400,
              "tick_upper": 71200,
              "nock": "53.501372",
              "weth": "0.023850",
              "value_usd": "41.54",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:5584842",
              "status": "out_of_range",
              "tick_lower": 69600,
              "tick_upper": 70400,
              "nock": "1858.242910",
              "weth": "0.000000",
              "value_usd": "27.18",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-02T11:56:22.062661Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1681.69"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 65110994,
            "tick": 70862,
            "nock_per_weth": "119493",
            "usd_per_nock": "0.01407350",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:5477100",
              "status": "in_range",
              "tick_lower": 70800,
              "tick_upper": 71600,
              "nock": "528.671458",
              "weth": "0.050993",
              "value_usd": "93.25",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:5560041",
              "status": "in_range",
              "tick_lower": 70400,
              "tick_upper": 71200,
              "nock": "3306.705336",
              "weth": "0.020215",
              "value_usd": "80.87",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:5584842",
              "status": "out_of_range",
              "tick_lower": 69600,
              "tick_upper": 70400,
              "nock": "1858.242910",
              "weth": "0.000000",
              "value_usd": "26.34",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-03T11:59:21.490624Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1519.92"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 65543889,
            "tick": 71109,
            "nock_per_weth": "122481",
            "usd_per_nock": "0.01240939",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:5477100",
              "status": "in_range",
              "tick_lower": 70800,
              "tick_upper": 71600,
              "nock": "2616.063024",
              "weth": "0.033739",
              "value_usd": "83.60",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:5560041",
              "status": "in_range",
              "tick_lower": 70400,
              "tick_upper": 71200,
              "nock": "5098.186822",
              "weth": "0.005408",
              "value_usd": "71.20",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:5584842",
              "status": "out_of_range",
              "tick_lower": 69600,
              "tick_upper": 70400,
              "nock": "1858.242910",
              "weth": "0.000000",
              "value_usd": "22.96",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-04T11:59:19.838495Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1564.48"
        },
        "bet_suggestion": {
          "status": "ready",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 65975889,
            "tick": 72351,
            "nock_per_weth": "138678",
            "usd_per_nock": "0.01128140",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": []
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-04T17:59:20.918873Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1550.09"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 66083889,
            "tick": 72422,
            "nock_per_weth": "139666",
            "usd_per_nock": "0.01109856",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:6509593",
              "status": "in_range",
              "tick_lower": 72000,
              "tick_upper": 72800,
              "nock": "1899.690000",
              "weth": "0.012172",
              "value_usd": "39.86",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-04T19:09:20.636680Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1554.64"
        },
        "bet_suggestion": {
          "status": "ready",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 66104889,
            "tick": 72993,
            "nock_per_weth": "147872",
            "usd_per_nock": "0.01051339",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:6509593",
              "status": "out_of_range",
              "tick_lower": 72000,
              "tick_upper": 72800,
              "nock": "3632.157965",
              "weth": "0.000000",
              "value_usd": "39.06",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-04T20:59:21.025027Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1536.23"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 66137888,
            "tick": 72560,
            "nock_per_weth": "141607",
            "usd_per_nock": "0.01084858",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:6509593",
              "status": "in_range",
              "tick_lower": 72000,
              "tick_upper": 72800,
              "nock": "2531.549664",
              "weth": "0.007679",
              "value_usd": "38.93",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-04T21:44:20.756840Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1507.91"
        },
        "bet_suggestion": {
          "status": "ready",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 66151389,
            "tick": 73131,
            "nock_per_weth": "149927",
            "usd_per_nock": "0.01005762",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:6509593",
              "status": "out_of_range",
              "tick_lower": 72000,
              "tick_upper": 72800,
              "nock": "3632.157965",
              "weth": "0.000000",
              "value_usd": "37.23",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-04T22:29:20.497508Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1496.91"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 66164889,
            "tick": 73219,
            "nock_per_weth": "151252",
            "usd_per_nock": "0.00989678",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:6543553",
              "status": "in_range",
              "tick_lower": 72800,
              "tick_upper": 73600,
              "nock": "2104.690000",
              "weth": "0.012663",
              "value_usd": "40.14",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-04T23:59:20.701907Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1407.79"
        },
        "bet_suggestion": {
          "status": "ready",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 66191888,
            "tick": 72284,
            "nock_per_weth": "137752",
            "usd_per_nock": "0.01021976",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:6543553",
              "status": "out_of_range",
              "tick_lower": 72800,
              "tick_upper": 73600,
              "nock": "0.000000",
              "weth": "0.026873",
              "value_usd": "37.83",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-05T05:59:21.642416Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1396.80"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 66299888,
            "tick": 71654,
            "nock_per_weth": "129342",
            "usd_per_nock": "0.01079931",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:6543553",
              "status": "out_of_range",
              "tick_lower": 72800,
              "tick_upper": 73600,
              "nock": "0.000000",
              "weth": "0.026873",
              "value_usd": "37.54",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:6556250",
              "status": "in_range",
              "tick_lower": 71600,
              "tick_upper": 72400,
              "nock": "260.724586",
              "weth": "0.027057",
              "value_usd": "40.62",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:6565296",
              "status": "in_range",
              "tick_lower": 71000,
              "tick_upper": 71800,
              "nock": "2983.956341",
              "weth": "0.005190",
              "value_usd": "39.56",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  },
  {
    "meta": {
      "generated_at": "2026-12-05T11:52:39.408510Z",
      "version": "2.12.0"
    },
    "data": {
      "derived_metrics": {
        "global_status": {
          "eth_price_usd": "1372.99"
        },
        "bet_suggestion": {
          "status": "bet_in_range",
          "pool": {
            "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
            "block": 66405877,
            "tick": 71866,
            "nock_per_weth": "132113",
            "usd_per_nock": "0.01039256",
            "token0": "0x4200000000000000000000000000000000000006",
            "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722"
          },
          "bets": [
            {
              "position_id": "aerodrome-cl:base:6543553",
              "status": "out_of_range",
              "tick_lower": 72800,
              "tick_upper": 73600,
              "nock": "0.000000",
              "weth": "0.026873",
              "value_usd": "36.90",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:6556250",
              "status": "in_range",
              "tick_lower": 71600,
              "tick_upper": 72400,
              "nock": "1280.732592",
              "weth": "0.019254",
              "value_usd": "40.09",
              "in_bet_pool": true
            },
            {
              "position_id": "aerodrome-cl:base:6565296",
              "status": "out_of_range",
              "tick_lower": 71000,
              "tick_upper": 71800,
              "nock": "3660.201785",
              "weth": "0.000000",
              "value_usd": "39.01",
              "in_bet_pool": true
            }
          ]
        }
      }
    }
  }
];
