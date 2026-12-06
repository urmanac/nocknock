/**
 * The exit preview as the worker states it (snapshot 2.13.0). Each constant is a verbatim
 * copy of a file the worker's own tests write and pin under
 * ingestion-worker/testdata/exit/ (keys in the worker's alphabetical order):
 *
 * - EXIT_PREVIEW_BLOCK: exit_preview_block.json, `derived_metrics.exit_preview` built by
 *   the worker from its live snapshot of 2026-12-06 (generated 13:48:27 UTC). No chain
 *   read is behind it.
 * - EXIT_PREVIEW_EVENT: exit_preview_event.json, the quiet event the worker emits for
 *   that snapshot (its `since` is the fixed time the worker's test gives the cycle).
 * - EXIT_QUOTES_BLOCK_66880123: exit_quotes_payload_block_66880123.json, the read the
 *   worker holds after one read at Base block 66880123 (2026-12-06 14:13:20 UTC),
 *   recorded through the worker's own read path against base-rpc.publicnode.com: real
 *   contract answers, two amounts, nine routes, three places. `age_seconds` is null in
 *   the held read; the worker sets it when it serves the body.
 * - EXIT_QUOTES_PARTIAL_BLOCK_66880123: exit_quotes_partial_block_66880123.json, the
 *   worker's answer on the same recorded answers when the mid, the supply and the
 *   reserves get an RPC error, a fee read fails and the v2 pool's own quote is answered
 *   HTTP 429: status "partial", one place unavailable, no mid, a fee not read.
 * - EXIT_QUOTES_NOT_READ: exit_quotes_not_read.json, the body of
 *   GET /v1/exit/quotes/latest before any read.
 *
 * exit.test.ts checks each copy against its file when the worker directory is present.
 * Typed, so a field the worker emits and the dashboard's type does not know fails the
 * type check.
 */
import type { SnapshotEvent } from './events';
import type { ExitPreview, ExitQuotes } from './types/snapshot';

/** Base block of the recorded read, and its time. */
export const EXIT_FIXTURE_BLOCK = 66880123;
export const EXIT_FIXTURE_QUOTED_AT = '2026-12-06T14:13:20+00:00';

/** derived_metrics.exit_preview */
export const EXIT_PREVIEW_BLOCK: ExitPreview = {
  "basis": {
    "cost_usd": "1525.05",
    "covered_nock": "90086.7900",
    "held_nock": "195449",
    "text": "Recorded cost covers 90,086.79 of the 195,449 NOCK held: $1,525.05. No cost is recorded for the other 105,362.21 NOCK."
  },
  "floor": {
    "configured": true,
    "delta_nock": "95449",
    "nock_after_wallet_sale": "8185",
    "target_nock": "100000",
    "text": "Your floor is 100,000 NOCK and you hold 195,449 NOCK, 95,449 above it. With the wallet's 187,264.2333 NOCK sold, 8,185 NOCK would remain, 91,815 below the floor. While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push."
  },
  "locked": [
    {
      "label": "WETH/NOCK bet #6543553 (Aero CL)",
      "nock": "631.623137",
      "other_token": "WETH",
      "page_url": null,
      "position_id": "aerodrome-cl:base:6543553",
      "staked_in_gauge": true
    },
    {
      "label": "WETH/NOCK bet #6556250 (Aero CL)",
      "nock": "3893.355112",
      "other_token": "WETH",
      "page_url": null,
      "position_id": "aerodrome-cl:base:6556250",
      "staked_in_gauge": true
    },
    {
      "label": "WETH/NOCK bet #6565296 (Aero CL)",
      "nock": "3660.201785",
      "other_token": "WETH",
      "page_url": null,
      "position_id": "aerodrome-cl:base:6565296",
      "staked_in_gauge": true
    }
  ],
  "sizes": [
    {
      "id": "wallet",
      "nock": "187264.2333"
    },
    {
      "id": "above_floor",
      "nock": "95449"
    }
  ],
  "statement": "This measures where your NOCK is and what one swap could sell from the wallet now; it is a preview, not a plan, and NockNock builds, signs and sends nothing.",
  "status": "ok",
  "total_nock": "195449",
  "wallet_nock": "187264.2333"
};

/** The quiet event of derived_metrics.events for that block */
export const EXIT_PREVIEW_EVENT: SnapshotEvent = {
  "card": "exit",
  "deep_link": "#event-exit-preview-nock",
  "id": "exit_preview:NOCK",
  "kind": "exit_preview",
  "links": [],
  "numbers": {
    "locked_positions": "3",
    "total_nock": "195449",
    "wallet_nock": "187264.2333"
  },
  "since": "2026-12-06T14:18:20+00:00",
  "source": "derived_metrics.exit_preview",
  "text": "Exit preview: 187,264.2333 NOCK in the wallet of 195,449 NOCK held, the rest in 3 positions. Quotes are read only on a signed-in viewer's tap.",
  "tier": "quiet",
  "title": "EXIT PREVIEW",
  "what_changed": "Where the NOCK is, as measured this cycle.",
  "would_sign": null
};

/** The read held after POST /v1/exit/quotes/refresh at block 66880123 */
export const EXIT_QUOTES_BLOCK_66880123: ExitQuotes = {
  "age_seconds": null,
  "block_number": 66880123,
  "caveat": "Quotes are contract reads at the stated block: estimates as of that time, not a promise. A pool is shallower once your own liquidity is withdrawn from it. The wallet app's own router may route differently. This compares routes; it is not advice to sell.",
  "cooldown": false,
  "depth": {
    "label": "Aerodrome v2 volatile USDC/NOCK pool",
    "nock_reserve": "33297567.2515376574089942",
    "pool": "0x85f1aa3a70fedd1c52705c15baed143e675cd626",
    "sale_share_of_nock_reserve_pct": "0.56",
    "usdc_reserve": "321722.947058"
  },
  "detail": null,
  "holder_rank": {
    "reason": "no keyless source of the NOCK holder list on Base answered on 2026-12-06; rank is not shown",
    "status": "not_read"
  },
  "quoted_at": "2026-12-06T14:13:20+00:00",
  "reference": {
    "label": "Uniswap v4 USDC/NOCK 3% pool (the price source)",
    "mid_usd": "0.00945088",
    "pool": "0x064a5df2ecfcb7c05779b147aa38e4b0e91c966267fbdbc8cf16addd83636b13"
  },
  "sizes": [
    {
      "comparison": "Aerodrome v2 pool returns more USDC by 6.04% ($102.19) for 187,264.2333 NOCK at block 66880123: 1,793.870971 USDC against 1,691.683056 on Uniswap and 452.036896 on Aero.",
      "id": "wallet",
      "more_usdc_by_pct": "6.04",
      "more_usdc_by_usd": "102.19",
      "more_usdc_venue": "Aerodrome v2 pool",
      "nock_in": "187264.2332922150918107",
      "venues": [
        {
          "drained": true,
          "effective_price_usd": "0.00241390",
          "reason": "drained: the price for this amount is more than 50% under the mid",
          "route": {
            "hops": [
              {
                "fee_pct": "0.3",
                "kind": "Aero basic volatile",
                "pool": "0x770fe8fc9248c6382950a86e39a9391b41d59e0a"
              }
            ],
            "id": "aero-basic-direct",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": true,
              "id": "aero-basic-direct",
              "label": "NOCK → USDC",
              "reason": "drained: the price for this amount is more than 50% under the mid",
              "status": "ok",
              "usdc_out": "452.036896"
            },
            {
              "drained": true,
              "id": "aero-cl50-weth",
              "label": "NOCK → WETH → USDC",
              "reason": "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give",
              "status": "ok",
              "usdc_out": "295.447292"
            },
            {
              "drained": true,
              "id": "aero-cl100-weth",
              "label": "NOCK → WETH → USDC",
              "reason": "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give",
              "status": "ok",
              "usdc_out": "295.36577"
            },
            {
              "drained": true,
              "id": "aero-usdt-weth",
              "label": "NOCK → WETH → USDT → USDC",
              "reason": "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give",
              "status": "ok",
              "usdc_out": "295.70778"
            }
          ],
          "status": "ok",
          "swap_url": "https://app.aero.xyz/swap",
          "swap_url_note": null,
          "usdc_out": "452.036896",
          "venue": "Aero",
          "vs_mid_pct": "-74.46"
        },
        {
          "drained": false,
          "effective_price_usd": "0.00903367",
          "reason": null,
          "route": {
            "hops": [
              {
                "fee_pct": "3",
                "kind": "Uniswap v4",
                "pool": "0x064a5df2ecfcb7c05779b147aa38e4b0e91c966267fbdbc8cf16addd83636b13"
              }
            ],
            "id": "uniswap-v4-direct",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": false,
              "id": "uniswap-v4-direct",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "1691.683056"
            },
            {
              "drained": false,
              "id": "uniswap-v3-weth",
              "label": "NOCK → WETH → USDC",
              "reason": "a pool on this route ran out of liquidity before the whole amount was swapped",
              "status": "unavailable",
              "usdc_out": null
            },
            {
              "drained": true,
              "id": "uniswap-v4-eth",
              "label": "NOCK → ETH → USDC",
              "reason": "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give",
              "status": "ok",
              "usdc_out": "211.40498"
            },
            {
              "drained": false,
              "id": "uniswap-v4-direct-150",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "1687.028455"
            }
          ],
          "status": "ok",
          "swap_url": "https://app.uniswap.org/swap",
          "swap_url_note": null,
          "usdc_out": "1691.683056",
          "venue": "Uniswap",
          "vs_mid_pct": "-4.41"
        },
        {
          "drained": false,
          "effective_price_usd": "0.00957936",
          "reason": null,
          "route": {
            "hops": [
              {
                "fee_pct": "0.3",
                "kind": "Aerodrome v2 volatile",
                "pool": "0x85f1aa3a70fedd1c52705c15baed143e675cd626"
              }
            ],
            "id": "aerodrome-v2-direct",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": false,
              "id": "aerodrome-v2-direct",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "1793.870971"
            }
          ],
          "status": "ok",
          "swap_url": null,
          "swap_url_note": "No swap page is linked for this pool: app.aero.xyz did not list it on 2026-11-14, the Aero app's quoter reverted for it on 2026-12-06, and which app trades it was not established. The figure is the pool's own getAmountOut answer.",
          "usdc_out": "1793.870971",
          "venue": "Aerodrome v2 pool",
          "vs_mid_pct": "1.36"
        }
      ]
    },
    {
      "comparison": "Aerodrome v2 pool returns more USDC by 4.22% ($37.12) for 95,449 NOCK at block 66880123: 916.846548 USDC against 879.723192 on Uniswap and 364.249885 on Aero.",
      "id": "above_floor",
      "more_usdc_by_pct": "4.22",
      "more_usdc_by_usd": "37.12",
      "more_usdc_venue": "Aerodrome v2 pool",
      "nock_in": "95449",
      "venues": [
        {
          "drained": true,
          "effective_price_usd": "0.00381617",
          "reason": "drained: the price for this amount is more than 50% under the mid",
          "route": {
            "hops": [
              {
                "fee_pct": "0.3",
                "kind": "Aero basic volatile",
                "pool": "0x770fe8fc9248c6382950a86e39a9391b41d59e0a"
              }
            ],
            "id": "aero-basic-direct",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": true,
              "id": "aero-basic-direct",
              "label": "NOCK → USDC",
              "reason": "drained: the price for this amount is more than 50% under the mid",
              "status": "ok",
              "usdc_out": "364.249885"
            },
            {
              "drained": true,
              "id": "aero-cl50-weth",
              "label": "NOCK → WETH → USDC",
              "reason": "drained: the price for this amount is more than 50% under the mid",
              "status": "ok",
              "usdc_out": "295.438223"
            },
            {
              "drained": true,
              "id": "aero-cl100-weth",
              "label": "NOCK → WETH → USDC",
              "reason": "drained: the price for this amount is more than 50% under the mid",
              "status": "ok",
              "usdc_out": "295.356704"
            },
            {
              "drained": true,
              "id": "aero-usdt-weth",
              "label": "NOCK → WETH → USDT → USDC",
              "reason": "drained: the price for this amount is more than 50% under the mid",
              "status": "ok",
              "usdc_out": "295.698705"
            }
          ],
          "status": "ok",
          "swap_url": "https://app.aero.xyz/swap",
          "swap_url_note": null,
          "usdc_out": "364.249885",
          "venue": "Aero",
          "vs_mid_pct": "-59.62"
        },
        {
          "drained": false,
          "effective_price_usd": "0.00921668",
          "reason": null,
          "route": {
            "hops": [
              {
                "fee_pct": "1.5",
                "kind": "Uniswap v4",
                "pool": "0x42e0452e7ce8557b889af78f0fefff309f193028824910ebbce863a06c240033"
              }
            ],
            "id": "uniswap-v4-direct-150",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": false,
              "id": "uniswap-v4-direct",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "868.041289"
            },
            {
              "drained": false,
              "id": "uniswap-v3-weth",
              "label": "NOCK → WETH → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "830.422761"
            },
            {
              "drained": true,
              "id": "uniswap-v4-eth",
              "label": "NOCK → ETH → USDC",
              "reason": "drained: the price for this amount is more than 50% under the mid",
              "status": "ok",
              "usdc_out": "211.404971"
            },
            {
              "drained": false,
              "id": "uniswap-v4-direct-150",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "879.723192"
            }
          ],
          "status": "ok",
          "swap_url": "https://app.uniswap.org/swap",
          "swap_url_note": null,
          "usdc_out": "879.723192",
          "venue": "Uniswap",
          "vs_mid_pct": "-2.48"
        },
        {
          "drained": false,
          "effective_price_usd": "0.00960562",
          "reason": null,
          "route": {
            "hops": [
              {
                "fee_pct": "0.3",
                "kind": "Aerodrome v2 volatile",
                "pool": "0x85f1aa3a70fedd1c52705c15baed143e675cd626"
              }
            ],
            "id": "aerodrome-v2-direct",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": false,
              "id": "aerodrome-v2-direct",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "916.846548"
            }
          ],
          "status": "ok",
          "swap_url": null,
          "swap_url_note": "No swap page is linked for this pool: app.aero.xyz did not list it on 2026-11-14, the Aero app's quoter reverted for it on 2026-12-06, and which app trades it was not established. The figure is the pool's own getAmountOut answer.",
          "usdc_out": "916.846548",
          "venue": "Aerodrome v2 pool",
          "vs_mid_pct": "1.64"
        }
      ]
    }
  ],
  "snapshot_generated_at": "2026-12-06T13:48:27.711350542+00:00",
  "status": "ok",
  "supply": {
    "total_nock": "1597440086.02886962890625",
    "wallet_share_pct": "0.01172"
  },
  "wallet_nock_at_block": "187264.2332922150918107"
};

/** The same read with a place unavailable, no mid, no supply, no reserves and a fee not read */
export const EXIT_QUOTES_PARTIAL_BLOCK_66880123: ExitQuotes = {
  "age_seconds": null,
  "block_number": 66880123,
  "caveat": "Quotes are contract reads at the stated block: estimates as of that time, not a promise. A pool is shallower once your own liquidity is withdrawn from it. The wallet app's own router may route differently. This compares routes; it is not advice to sell.",
  "cooldown": false,
  "depth": null,
  "detail": "Aerodrome v2 pool for 187,264.2333 NOCK: its one route could not be quoted: the RPC answered HTTP 429; Aerodrome v2 pool for 95,449 NOCK: its one route could not be quoted: the RPC answered HTTP 429; the mid of the reference pool was not read, so no figure is given against it; the NOCK total supply was not read; the reserves of the Aerodrome v2 pool were not read",
  "holder_rank": {
    "reason": "no keyless source of the NOCK holder list on Base answered on 2026-12-06; rank is not shown",
    "status": "not_read"
  },
  "quoted_at": "2026-12-06T14:13:20+00:00",
  "reference": null,
  "sizes": [
    {
      "comparison": "Uniswap returns more USDC by 274.24% ($1,239.65) for 187,264.2333 NOCK at block 66880123: 1,691.683056 USDC against 452.036896 on Aero.",
      "id": "wallet",
      "more_usdc_by_pct": "274.24",
      "more_usdc_by_usd": "1239.65",
      "more_usdc_venue": "Uniswap",
      "nock_in": "187264.2332922150918107",
      "venues": [
        {
          "drained": false,
          "effective_price_usd": "0.00241390",
          "reason": null,
          "route": {
            "hops": [
              {
                "fee_pct": null,
                "kind": "Aero basic volatile",
                "pool": "0x770fe8fc9248c6382950a86e39a9391b41d59e0a"
              }
            ],
            "id": "aero-basic-direct",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": false,
              "id": "aero-basic-direct",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "452.036896"
            },
            {
              "drained": true,
              "id": "aero-cl50-weth",
              "label": "NOCK → WETH → USDC",
              "reason": "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give",
              "status": "ok",
              "usdc_out": "295.447292"
            },
            {
              "drained": true,
              "id": "aero-cl100-weth",
              "label": "NOCK → WETH → USDC",
              "reason": "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give",
              "status": "ok",
              "usdc_out": "295.36577"
            },
            {
              "drained": true,
              "id": "aero-usdt-weth",
              "label": "NOCK → WETH → USDT → USDC",
              "reason": "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give",
              "status": "ok",
              "usdc_out": "295.70778"
            }
          ],
          "status": "ok",
          "swap_url": "https://app.aero.xyz/swap",
          "swap_url_note": null,
          "usdc_out": "452.036896",
          "venue": "Aero",
          "vs_mid_pct": null
        },
        {
          "drained": false,
          "effective_price_usd": "0.00903367",
          "reason": null,
          "route": {
            "hops": [
              {
                "fee_pct": "3",
                "kind": "Uniswap v4",
                "pool": "0x064a5df2ecfcb7c05779b147aa38e4b0e91c966267fbdbc8cf16addd83636b13"
              }
            ],
            "id": "uniswap-v4-direct",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": false,
              "id": "uniswap-v4-direct",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "1691.683056"
            },
            {
              "drained": false,
              "id": "uniswap-v3-weth",
              "label": "NOCK → WETH → USDC",
              "reason": "a pool on this route ran out of liquidity before the whole amount was swapped",
              "status": "unavailable",
              "usdc_out": null
            },
            {
              "drained": true,
              "id": "uniswap-v4-eth",
              "label": "NOCK → ETH → USDC",
              "reason": "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give",
              "status": "ok",
              "usdc_out": "211.40498"
            },
            {
              "drained": false,
              "id": "uniswap-v4-direct-150",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "1687.028455"
            }
          ],
          "status": "ok",
          "swap_url": "https://app.uniswap.org/swap",
          "swap_url_note": null,
          "usdc_out": "1691.683056",
          "venue": "Uniswap",
          "vs_mid_pct": null
        },
        {
          "drained": false,
          "effective_price_usd": null,
          "reason": "its one route could not be quoted: the RPC answered HTTP 429",
          "route": null,
          "routes_tried": [
            {
              "drained": false,
              "id": "aerodrome-v2-direct",
              "label": "NOCK → USDC",
              "reason": "the RPC answered HTTP 429",
              "status": "unavailable",
              "usdc_out": null
            }
          ],
          "status": "unavailable",
          "swap_url": null,
          "swap_url_note": null,
          "usdc_out": null,
          "venue": "Aerodrome v2 pool",
          "vs_mid_pct": null
        }
      ]
    },
    {
      "comparison": "Uniswap returns more USDC by 141.52% ($515.47) for 95,449 NOCK at block 66880123: 879.723192 USDC against 364.249885 on Aero.",
      "id": "above_floor",
      "more_usdc_by_pct": "141.52",
      "more_usdc_by_usd": "515.47",
      "more_usdc_venue": "Uniswap",
      "nock_in": "95449",
      "venues": [
        {
          "drained": false,
          "effective_price_usd": "0.00381617",
          "reason": null,
          "route": {
            "hops": [
              {
                "fee_pct": null,
                "kind": "Aero basic volatile",
                "pool": "0x770fe8fc9248c6382950a86e39a9391b41d59e0a"
              }
            ],
            "id": "aero-basic-direct",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": false,
              "id": "aero-basic-direct",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "364.249885"
            },
            {
              "drained": false,
              "id": "aero-cl50-weth",
              "label": "NOCK → WETH → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "295.438223"
            },
            {
              "drained": false,
              "id": "aero-cl100-weth",
              "label": "NOCK → WETH → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "295.356704"
            },
            {
              "drained": false,
              "id": "aero-usdt-weth",
              "label": "NOCK → WETH → USDT → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "295.698705"
            }
          ],
          "status": "ok",
          "swap_url": "https://app.aero.xyz/swap",
          "swap_url_note": null,
          "usdc_out": "364.249885",
          "venue": "Aero",
          "vs_mid_pct": null
        },
        {
          "drained": false,
          "effective_price_usd": "0.00921668",
          "reason": null,
          "route": {
            "hops": [
              {
                "fee_pct": "1.5",
                "kind": "Uniswap v4",
                "pool": "0x42e0452e7ce8557b889af78f0fefff309f193028824910ebbce863a06c240033"
              }
            ],
            "id": "uniswap-v4-direct-150",
            "label": "NOCK → USDC"
          },
          "routes_tried": [
            {
              "drained": false,
              "id": "uniswap-v4-direct",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "868.041289"
            },
            {
              "drained": false,
              "id": "uniswap-v3-weth",
              "label": "NOCK → WETH → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "830.422761"
            },
            {
              "drained": false,
              "id": "uniswap-v4-eth",
              "label": "NOCK → ETH → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "211.404971"
            },
            {
              "drained": false,
              "id": "uniswap-v4-direct-150",
              "label": "NOCK → USDC",
              "reason": null,
              "status": "ok",
              "usdc_out": "879.723192"
            }
          ],
          "status": "ok",
          "swap_url": "https://app.uniswap.org/swap",
          "swap_url_note": null,
          "usdc_out": "879.723192",
          "venue": "Uniswap",
          "vs_mid_pct": null
        },
        {
          "drained": false,
          "effective_price_usd": null,
          "reason": "its one route could not be quoted: the RPC answered HTTP 429",
          "route": null,
          "routes_tried": [
            {
              "drained": false,
              "id": "aerodrome-v2-direct",
              "label": "NOCK → USDC",
              "reason": "the RPC answered HTTP 429",
              "status": "unavailable",
              "usdc_out": null
            }
          ],
          "status": "unavailable",
          "swap_url": null,
          "swap_url_note": null,
          "usdc_out": null,
          "venue": "Aerodrome v2 pool",
          "vs_mid_pct": null
        }
      ]
    }
  ],
  "snapshot_generated_at": "2026-12-06T13:48:27.711350542+00:00",
  "status": "partial",
  "supply": null,
  "wallet_nock_at_block": "187264.2332922150918107"
};

/** GET /v1/exit/quotes/latest before any read */
export const EXIT_QUOTES_NOT_READ: ExitQuotes = {
  "age_seconds": null,
  "block_number": null,
  "caveat": "Quotes are contract reads at the stated block: estimates as of that time, not a promise. A pool is shallower once your own liquidity is withdrawn from it. The wallet app's own router may route differently. This compares routes; it is not advice to sell.",
  "cooldown": false,
  "depth": null,
  "detail": "No exit quotes were read since the worker started. A signed-in viewer reads them with one tap on the dashboard; nothing reads them on a schedule.",
  "holder_rank": {
    "reason": "no keyless source of the NOCK holder list on Base answered on 2026-12-06; rank is not shown",
    "status": "not_read"
  },
  "quoted_at": null,
  "reference": null,
  "sizes": [],
  "snapshot_generated_at": null,
  "status": "not_read",
  "supply": null,
  "wallet_nock_at_block": null
};
