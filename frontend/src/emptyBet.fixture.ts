/**
 * A bet emptied without burning its NFT (#216), on real data.
 *
 * `bet_suggestion` and `events` are ingestion-worker/testdata/bets/golden_empty_bet.json: the
 * card and the bet events the worker builds from the deployed worker's snapshot of
 * 2026-12-24 00:38 UTC. `positions` and `eth_price_usd` are that snapshot's own
 * (testdata/bets/live_empty_v3_bet_2026-12-23.json). emptyBet.test.tsx checks each copy
 * against its file when it is present.
 */
import type { BetSuggestion } from './betSuggestion';

export const EMPTY_BET = {
  "eth_price_usd": "1530.23",
  "bet_suggestion": {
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
        "earns": "swap_fees",
        "fees_note": null,
        "fees_usd": "0.000000",
        "high_usd": "0.01341147",
        "in_bet_pool": false,
        "line": "Bet $0.009172–$0.01341 per NOCK on Uniswap v3 1.00%: empty: its liquidity was withdrawn and its NFT still exists; $0.00 now; $0.000000 of swap fees uncollected (WETH and NOCK, not AERO).",
        "low_usd": "0.00917176",
        "nock": "0.000000",
        "nock_per_weth_high": "166841",
        "nock_per_weth_low": "114099",
        "nock_usd": "0.00",
        "position_id": "uniswap-v3:base:6991992",
        "price_from": "own_pool",
        "source": null,
        "staked": false,
        "status": "empty",
        "tick_lower": 70400,
        "tick_upper": 74200,
        "unclaimed_aero": null,
        "unclaimed_aero_usd": null,
        "value_usd": "0.00",
        "venue": "Uniswap v3 1.00%",
        "weth": "0.000000",
        "weth_usd": "0.00"
      }
    ],
    "detection": {
      "checked_at_block": 74411580,
      "deferred": 0,
      "reason": null,
      "refresh_deferred": 0,
      "staked_in_gauge": 0,
      "statement": "NockNock reads the bet pool's gauge for the NFTs your wallet staked there. It tracks one by itself only when your wallet sent the deposit, the NFT was minted to the Aero router and moved to the gauge in that same transaction, and the pool is the bet pool; anything else waits for one tap and is not counted until then. It never signs or sends.",
      "status": "ok",
      "unread": 0
    },
    "floor_crossing": {
      "after": {
        "pct_above_spot": null,
        "price_usd": null,
        "status": "never"
      },
      "before": {
        "pct_above_spot": null,
        "price_usd": null,
        "status": "never"
      },
      "reason": null,
      "status": "never",
      "text": "No rise of NOCK sells the stack below the 100,000 NOCK floor, with this bet or without it."
    },
    "found_not_counted": [],
    "gas": {
      "above_floor_eth": "0.035565",
      "deposit_token": "ETH",
      "eth_usdc_ranges": 1,
      "eth_usdc_ranges_weth": "0.000000",
      "gas_floor_eth": "0.005",
      "needed_eth": "0.012506",
      "short_by_eth": null,
      "state": "covered",
      "text": "Gas floor: the wallet holds 0.0400 ETH and 0.0006 WETH; 0.0356 ETH is above your 0.005 ETH gas floor, and the bet's ETH side is 0.0125 WETH. The wallet's WETH does not cover it and its ETH does, so the link deposits native ETH.",
      "wallet_eth": "0.039998",
      "wallet_weth": "0.000567"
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
        "text": "Gas floor: the wallet holds 0.0400 ETH and 0.0006 WETH; 0.0356 ETH is above your 0.005 ETH gas floor, and the bet's ETH side is 0.0125 WETH. The wallet's WETH does not cover it and its ETH does, so the link deposits native ETH."
      },
      {
        "gate": "nock_floor",
        "status": "pass",
        "text": "NOCK floor: total NOCK held is 230,413, at or above your 100,000 NOCK floor; NOCK moved into a bet is still held."
      },
      {
        "gate": "no_bet_in_range",
        "status": "pass",
        "text": "No bet in range: 1 tracked, and it is empty (withdrawn)."
      },
      {
        "gate": "gauge_read",
        "status": "pass",
        "text": "Gauge: every stake of your wallet in the bet gauge was read this cycle."
      }
    ],
    "headline": "Bet: $40 of WETH/NOCK from $0.009546 to $0.01034 per NOCK, staked for AERO.",
    "heavy_side": {
      "anchor": "#bet-field",
      "bets_counted": 0,
      "bets_left_out": 0,
      "block": 74411580,
      "crossing": null,
      "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
      "heavy_bets": [],
      "invalid": null,
      "left_out": [],
      "levels_pct": null,
      "nock_pct": null,
      "nock_usd": null,
      "previous": {
        "block": null,
        "nock_pct": null,
        "reason": "the previous snapshot's bets were not valued at its bet pool's price",
        "status": "unknown",
        "weth_pct": null
      },
      "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
      "statement": "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
      "status": "no_bets",
      "text": "Bet field: no bets counted this cycle. 1 bet is empty (#6991992): withdrawn, holding nothing.",
      "total_usd": null,
      "weth_pct": null,
      "weth_usd": null
    },
    "id": "bet_suggestion:WETH/NOCK",
    "invalid": [],
    "missing": [],
    "nock": {
      "floor": "100000",
      "needed_nock": "2103.4395",
      "text": "NOCK floor: total NOCK held is 230,413, at or above your 100,000 NOCK floor; NOCK moved into a bet is still held.",
      "total_held": "230413",
      "wallet_nock": "230412.5741"
    },
    "pool": {
      "address": "0x957256c98d61a714081de2ee70ae3a96c9b40874",
      "block": 74411580,
      "fee_pct": "0.97",
      "fee_pips": 9700,
      "gauge": "0x3bf70c880adc8370917994ab0df68e763b7a60fd",
      "label": "the Aero CL200 WETH/NOCK 0.97% pool",
      "liquidity": "296250839618273398437",
      "nock_per_weth": "154277",
      "sqrt_price_x96": "0000000000000000000000000000000000000027476695ebeefee9c4fecf4c88",
      "tick": 73417,
      "tick_spacing": 200,
      "token0": "0x4200000000000000000000000000000000000006",
      "token1": "0x9b5e262cf9bb04869ab40b19af91d2dc85761722",
      "usd_per_nock": "0.00991874"
    },
    "reason": null,
    "settings": {
      "bet_usd": "40.00",
      "gas_floor_eth": "0.005",
      "heavy_side_levels_pct": null,
      "pool": "0x957256c98d61A714081DE2EE70ae3A96c9b40874",
      "width_pct": null,
      "width_ticks": 400,
      "width_ticks_used": 400
    },
    "shown": true,
    "statement": "A measurement from this cycle's reads of what a bet would be. NockNock does not choose its size, width or pool, builds no transaction, and signs and sends nothing.",
    "status": "ready",
    "suggestion": {
      "amount0_raw": "12506240923809562",
      "amount1_raw": "21034395360624094965",
      "bet_usd": "40.00",
      "deposit_token": "ETH",
      "high_pct": "+4.3%",
      "high_usd": "0.01034107",
      "link": {
        "amounts_to_enter": "Amounts to enter in the Aero app: 0.012506 ETH and 2103.44 NOCK",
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
        "url": "https://app.aero.xyz/deposit/8453-0x957256c98d61A714081DE2EE70ae3A96c9b40874?range=custom&tickLow=73000&tickHigh=73800&native=true"
      },
      "liquidity": "25927943299562444383",
      "low_pct": "-3.8%",
      "low_usd": "0.00954605",
      "nock": "2103.44",
      "nock_usd": "20.86",
      "outcomes": [
        {
          "kind": "fall",
          "text": "If NOCK falls to $0.009546 (-3.8%) or below, the bet holds only NOCK: about 4,070 NOCK, its WETH spent buying NOCK."
        },
        {
          "kind": "rise",
          "text": "If NOCK rises to $0.01034 (+4.3%) or above, the bet holds only WETH: about 0.0264 WETH, its NOCK sold."
        },
        {
          "kind": "staked",
          "text": "Staked in the gauge it earns AERO while in range; its swap fees go to the gauge, so it has no LP-claimable fee."
        }
      ],
      "pool_usd_per_nock": "0.00991831",
      "range_text": "$0.009546–$0.01034 per NOCK (-3.8% to +4.3% of the pool's $0.009918), ticks 73000..73800, ±400 ticks rounded to the pool's 200-tick spacing.",
      "staked": true,
      "tick_lower": 73000,
      "tick_upper": 73800,
      "value_usd": "40.00",
      "weth": "0.012506",
      "weth_usd": "19.14",
      "width": "±400 ticks"
    },
    "tier": "top",
    "what_changed": "No bet is in range, and one fits your settings."
  },
  "events": [
    {
      "card": "bet_suggestion",
      "deep_link": "#event-bet-suggestion-weth-nock-ready",
      "id": "bet_suggestion:WETH/NOCK:ready",
      "kind": "bet_suggestion",
      "links": [],
      "numbers": {
        "nock": "2103.44",
        "tick_lower": 73000,
        "tick_upper": 73800,
        "value_usd": "40.00",
        "weth": "0.012506"
      },
      "since": "2026-12-24T00:38:17+00:00",
      "source": "derived_metrics.bet_suggestion",
      "text": "Bet: $40 of WETH/NOCK from $0.009546 to $0.01034 per NOCK, staked for AERO.",
      "tier": "top",
      "title": "WETH/NOCK BET",
      "what_changed": "No bet is in range, and one fits your settings.",
      "would_sign": null
    },
    {
      "card": "bet_suggestion",
      "deep_link": "#event-bet-uniswap-v3-base-6991992",
      "id": "bet:uniswap-v3:base:6991992",
      "kind": "bet",
      "links": [],
      "numbers": {
        "value_usd": "0.00"
      },
      "since": "2026-12-24T00:38:17+00:00",
      "source": "derived_metrics.bet_suggestion.bets",
      "text": "Bet $0.009172–$0.01341 per NOCK on Uniswap v3 1.00%: empty: its liquidity was withdrawn and its NFT still exists; $0.00 now; $0.000000 of swap fees uncollected (WETH and NOCK, not AERO).",
      "tier": "quiet",
      "title": "BET EMPTY",
      "what_changed": "A bet is empty: its liquidity was withdrawn and its NFT still exists.",
      "would_sign": null
    }
  ],
  "positions": [
    {
      "amount0": "0.000000",
      "amount1": "0.000000",
      "amount_usd": "0.00",
      "fee_raw": 30000,
      "fee_tier_bps": 300,
      "fees_usd": "0.000000",
      "full_range": false,
      "hooks": "0x0000000000000000000000000000000000000000",
      "in_range": true,
      "is_price_source": true,
      "liquidity_amount": "0",
      "lower_price": "0.00550148",
      "lower_tick": 262200,
      "network": "base",
      "nft_id": 3163450,
      "pool_active": true,
      "pool_id": "0x064a5df2ecfcb7c05779b147aa38e4b0e91c966267fbdbc8cf16addd83636b13",
      "position_id": "uniswap-v4:base:3163450",
      "protocol": "uniswap-v4",
      "tick_spacing": 300,
      "token0": {
        "address": "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913",
        "decimals": 6,
        "symbol": "USDC"
      },
      "token1": {
        "address": "0x9B5E262cF9bb04869ab40b19AF91D2dc85761722",
        "decimals": 16,
        "symbol": "NOCK"
      },
      "tokens_owed_0": "0.000000",
      "tokens_owed_1": "0.000000",
      "upper_price": "0.04106",
      "upper_tick": 282300,
      "wallet": "0xeE114cC97eC5adeB34bA5645e315B497D8487a45"
    },
    {
      "amount0": "0.000000",
      "amount1": "0.000000",
      "amount_usd": "0.00",
      "collectible_reward": {
        "amount": "0.000000",
        "collect_url": "https://app.aero.xyz",
        "collected_in": "the Aero app",
        "gauge": "0xc82782ee66d82c4d19db0429652091a085083526",
        "note": null,
        "status": "read",
        "token_address": "0x3f5bF3EdAc59d650D8fDf9657a71F2f904A3a4Ee",
        "token_symbol": "AERO",
        "usd": "0.00"
      },
      "fee_tier_bps": 30,
      "fees_usd": "0.000000",
      "full_range": true,
      "in_range": true,
      "is_price_source": false,
      "liquidity_amount": "0",
      "lower_price": "0",
      "lower_tick": -887272,
      "network": "base",
      "nft_id": 0,
      "pool_active": true,
      "pool_id": "0x770fe8fc9248c6382950a86e39a9391b41d59e0a",
      "position_id": "aerodrome:base:0x770fe8fc9248c6382950a86e39a9391b41d59e0a",
      "protocol": "aerodrome",
      "token0": {
        "address": "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913",
        "decimals": 6,
        "symbol": "USDC"
      },
      "token1": {
        "address": "0x9B5E262cF9bb04869ab40b19AF91D2dc85761722",
        "decimals": 16,
        "symbol": "NOCK"
      },
      "tokens_owed_0": "0.000000",
      "tokens_owed_1": "0.000000",
      "unclaimed_aero": "0.000000",
      "unclaimed_aero_usd": "0.00",
      "upper_price": "0",
      "upper_tick": 887272,
      "wallet": "0xeE114cC97eC5adeB34bA5645e315B497D8487a45"
    },
    {
      "amount0": "0.000000",
      "amount1": "0.000000",
      "amount_usd": "0.00",
      "fee_tier_bps": 5,
      "fees_usd": "0.000000",
      "full_range": false,
      "in_range": true,
      "is_price_source": false,
      "liquidity_amount": "0",
      "lower_price": "0.000338833",
      "lower_tick": -203320,
      "network": "base",
      "nft_id": 6607225,
      "npm_address": "0x03a520b32C04BF3bEEf7BEb72E919cf822Ed34f1",
      "pool_active": true,
      "pool_id": "0xd0b53d9277642d899df5c87a3966a349a798f224",
      "position_id": "uniswap-v3:base:6607225",
      "protocol": "uniswap-v3",
      "token0": {
        "address": "0x4200000000000000000000000000000000000006",
        "decimals": 18,
        "symbol": "WETH"
      },
      "token1": {
        "address": "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913",
        "decimals": 6,
        "symbol": "USDC"
      },
      "tokens_owed_0": "0.000000",
      "tokens_owed_1": "0.000000",
      "upper_price": "0.000675513",
      "upper_tick": -196420,
      "wallet": "0xeE114cC97eC5adeB34bA5645e315B497D8487a45"
    },
    {
      "amount0": "0.000000",
      "amount1": "0.000000",
      "amount_usd": "0.00",
      "fee_tier_bps": 100,
      "fees_usd": "0.000000",
      "full_range": false,
      "in_range": true,
      "is_price_source": false,
      "liquidity_amount": "0",
      "lower_price": "0.00000599371",
      "lower_tick": 70400,
      "network": "base",
      "nft_id": 6991992,
      "npm_address": "0x03a520b32C04BF3bEEf7BEb72E919cf822Ed34f1",
      "pool_active": true,
      "pool_id": "0x71a4a6f6ea5c26ce486b7ed0d8723a897ef5ad9a",
      "position_id": "uniswap-v3:base:6991992",
      "protocol": "uniswap-v3",
      "role": "bet",
      "token0": {
        "address": "0x4200000000000000000000000000000000000006",
        "decimals": 18,
        "symbol": "WETH"
      },
      "token1": {
        "address": "0x9B5E262cF9bb04869ab40b19AF91D2dc85761722",
        "decimals": 16,
        "symbol": "NOCK"
      },
      "tokens_owed_0": "0.000000",
      "tokens_owed_1": "0.000000",
      "upper_price": "0.00000876435",
      "upper_tick": 74200,
      "wallet": "0xeE114cC97eC5adeB34bA5645e315B497D8487a45"
    }
  ]
};

export const EMPTY_BET_CARD = EMPTY_BET.bet_suggestion as unknown as BetSuggestion;
