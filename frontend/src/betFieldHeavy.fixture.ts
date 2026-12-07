/**
 * The bet field's heavy-side levels (#196) on real data: a copy of
 * ingestion-worker/testdata/bets/golden_bet_field_heavy_side.json, which tests_bet_field.rs
 * writes from the deployed worker's snapshot of 2026-12-06 16:15 UTC and the stored
 * snapshots of 2026-11-29 to 2026-12-05 (the same rows as BET_FIELD_HISTORY). Each state is
 * the worker's `bet_suggestion.heavy_side` block and its event. betFieldHeavy.test.ts checks
 * the copy against the file when it is present.
 */
import type { SnapshotEvent } from './events';
import type { HeavySide } from './betField';

export interface HeavySideState {
  name: string;
  heavy_side: HeavySide;
  event: SnapshotEvent | null;
}

export const BET_FIELD_HEAVY_GOLDEN: { from: string; states: HeavySideState[] } = {
  "from": "tests_bet_field.rs on testdata/bets/live_bets_2026-12-06.json and testdata/bets/history_bet_field.json",
  "states": [
    {
      "event": {
        "bets": [],
        "card": "bet_field",
        "id": "bet_field:split",
        "kind": "bet_field",
        "links": [],
        "numbers": {
          "bets_counted": "4",
          "bets_left_out": "0",
          "block": "66916618",
          "direction": null,
          "level_pct": null,
          "levels_crossed": null,
          "nock_pct": "42.8",
          "nock_usd": "68.83",
          "side": null,
          "total_usd": "160.68",
          "was_pct": null,
          "weth_pct": "57.2",
          "weth_usd": "91.85"
        },
        "push": null,
        "source": "derived_metrics.bet_suggestion.heavy_side",
        "text": "Bet field: 42.8% NOCK, 57.2% WETH; no heavy-side levels are configured (operator_profile.nock_bets.heavy_side_levels_pct).",
        "tier": "quiet",
        "title": "BET FIELD",
        "what_changed": "The bet field's split between NOCK and WETH.",
        "would_sign": null
      },
      "heavy_side": {
        "anchor": "#bet-field",
        "bets_counted": 4,
        "bets_left_out": 0,
        "block": 66916618,
        "crossing": null,
        "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
        "heavy_bets": [],
        "invalid": null,
        "left_out": [],
        "levels_pct": null,
        "nock_pct": "42.8",
        "nock_usd": "68.83",
        "previous": {
          "block": 66405877,
          "nock_pct": "44.8",
          "reason": null,
          "status": "known",
          "weth_pct": "55.2"
        },
        "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
        "statement": "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
        "status": "no_setting",
        "text": "Bet field: 42.8% NOCK, 57.2% WETH; no heavy-side levels are configured (operator_profile.nock_bets.heavy_side_levels_pct).",
        "total_usd": "160.68",
        "weth_pct": "57.2",
        "weth_usd": "91.85"
      },
      "name": "live, no levels set"
    },
    {
      "event": {
        "bets": [],
        "card": "bet_field",
        "id": "bet_field:split",
        "kind": "bet_field",
        "links": [],
        "numbers": {
          "bets_counted": "4",
          "bets_left_out": "0",
          "block": "66916618",
          "direction": null,
          "level_pct": null,
          "levels_crossed": null,
          "nock_pct": "42.8",
          "nock_usd": "68.83",
          "side": null,
          "total_usd": "160.68",
          "was_pct": null,
          "weth_pct": "57.2",
          "weth_usd": "91.85"
        },
        "push": null,
        "source": "derived_metrics.bet_suggestion.heavy_side",
        "text": "Bet field: 42.8% NOCK, 57.2% WETH; next levels 60% WETH (up) and 60% NOCK (the other side).",
        "tier": "quiet",
        "title": "BET FIELD",
        "what_changed": "The bet field's split between NOCK and WETH.",
        "would_sign": null
      },
      "heavy_side": {
        "anchor": "#bet-field",
        "bets_counted": 4,
        "bets_left_out": 0,
        "block": 66916618,
        "crossing": null,
        "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
        "heavy_bets": [],
        "invalid": null,
        "left_out": [],
        "levels_pct": [
          "60",
          "65",
          "70",
          "75",
          "80"
        ],
        "nock_pct": "42.8",
        "nock_usd": "68.83",
        "previous": {
          "block": 66405877,
          "nock_pct": "44.8",
          "reason": null,
          "status": "known",
          "weth_pct": "55.2"
        },
        "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
        "statement": "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
        "status": "in_band",
        "text": "Bet field: 42.8% NOCK, 57.2% WETH; next levels 60% WETH (up) and 60% NOCK (the other side).",
        "total_usd": "160.68",
        "weth_pct": "57.2",
        "weth_usd": "91.85"
      },
      "name": "live after 2026-12-05 11:52, the operator's levels: in a band"
    },
    {
      "event": {
        "bets": [
          {
            "nft_id": "6543553",
            "nock_usd": "0.00",
            "position_id": "aerodrome-cl:base:6543553",
            "side_usd": "39.12",
            "status": "out_of_range",
            "total_usd": "39.12",
            "weth_usd": "39.12"
          },
          {
            "nft_id": "6556250",
            "nock_usd": "29.72",
            "position_id": "aerodrome-cl:base:6556250",
            "side_usd": "11.75",
            "status": "in_range",
            "total_usd": "41.47",
            "weth_usd": "11.75"
          },
          {
            "nft_id": "6727969",
            "nock_usd": "0.00",
            "position_id": "aerodrome-cl:base:6727969",
            "side_usd": "40.98",
            "status": "out_of_range",
            "total_usd": "40.98",
            "weth_usd": "40.98"
          }
        ],
        "card": "bet_field",
        "id": "bet_field:rose:WETH:56",
        "kind": "bet_field",
        "links": [
          {
            "label": "Bet field",
            "url": "#bet-field"
          }
        ],
        "numbers": {
          "bets_counted": "4",
          "bets_left_out": "0",
          "block": "66916618",
          "direction": "rose",
          "level_pct": "56",
          "levels_crossed": "1",
          "nock_pct": "42.8",
          "nock_usd": "68.83",
          "side": "WETH",
          "total_usd": "160.68",
          "was_pct": "55.2",
          "weth_pct": "57.2",
          "weth_usd": "91.85"
        },
        "push": "Bet field rose past 56% WETH: now 57.2% WETH ($91.85 WETH, $68.83 NOCK) at block 66916618; it was 55.2% at block 66405877.",
        "source": "derived_metrics.bet_suggestion.heavy_side",
        "text": "Bet field rose past 56% WETH: now 57.2% WETH ($91.85 WETH, $68.83 NOCK) at block 66916618; it was 55.2% at block 66405877. Bets holding WETH: #6543553 $39.12 WETH of $39.12; #6556250 $11.75 WETH of $41.47; #6727969 $40.98 WETH of $40.98.",
        "tier": "top",
        "title": "BET FIELD",
        "what_changed": "The bet field's WETH share rose past 56% since the previous snapshot.",
        "would_sign": null
      },
      "heavy_side": {
        "anchor": "#bet-field",
        "bets_counted": 4,
        "bets_left_out": 0,
        "block": 66916618,
        "crossing": {
          "count": 1,
          "direction": "rose",
          "level_pct": "56",
          "levels_crossed": [
            {
              "direction": "rose",
              "level_pct": "56",
              "side": "WETH"
            }
          ],
          "now_pct": "57.2",
          "push": "Bet field rose past 56% WETH: now 57.2% WETH ($91.85 WETH, $68.83 NOCK) at block 66916618; it was 55.2% at block 66405877.",
          "side": "WETH",
          "was_pct": "55.2"
        },
        "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
        "heavy_bets": [
          {
            "nft_id": "6543553",
            "nock_usd": "0.00",
            "position_id": "aerodrome-cl:base:6543553",
            "side_usd": "39.12",
            "status": "out_of_range",
            "total_usd": "39.12",
            "weth_usd": "39.12"
          },
          {
            "nft_id": "6556250",
            "nock_usd": "29.72",
            "position_id": "aerodrome-cl:base:6556250",
            "side_usd": "11.75",
            "status": "in_range",
            "total_usd": "41.47",
            "weth_usd": "11.75"
          },
          {
            "nft_id": "6727969",
            "nock_usd": "0.00",
            "position_id": "aerodrome-cl:base:6727969",
            "side_usd": "40.98",
            "status": "out_of_range",
            "total_usd": "40.98",
            "weth_usd": "40.98"
          }
        ],
        "invalid": null,
        "left_out": [],
        "levels_pct": [
          "56"
        ],
        "nock_pct": "42.8",
        "nock_usd": "68.83",
        "previous": {
          "block": 66405877,
          "nock_pct": "44.8",
          "reason": null,
          "status": "known",
          "weth_pct": "55.2"
        },
        "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
        "statement": "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
        "status": "crossed",
        "text": "Bet field rose past 56% WETH: now 57.2% WETH ($91.85 WETH, $68.83 NOCK) at block 66916618; it was 55.2% at block 66405877. Bets holding WETH: #6543553 $39.12 WETH of $39.12; #6556250 $11.75 WETH of $41.47; #6727969 $40.98 WETH of $40.98.",
        "total_usd": "160.68",
        "weth_pct": "57.2",
        "weth_usd": "91.85"
      },
      "name": "live after 2026-12-05 11:52, a level at 56: a rise"
    },
    {
      "event": {
        "bets": [
          {
            "nft_id": "5477100",
            "nock_usd": "32.46",
            "position_id": "aerodrome-cl:base:5477100",
            "side_usd": "32.46",
            "status": "in_range",
            "total_usd": "83.74",
            "weth_usd": "51.28"
          },
          {
            "nft_id": "5560041",
            "nock_usd": "63.27",
            "position_id": "aerodrome-cl:base:5560041",
            "side_usd": "63.27",
            "status": "in_range",
            "total_usd": "71.49",
            "weth_usd": "8.22"
          },
          {
            "nft_id": "5584842",
            "nock_usd": "23.06",
            "position_id": "aerodrome-cl:base:5584842",
            "side_usd": "23.06",
            "status": "out_of_range",
            "total_usd": "23.06",
            "weth_usd": "0.00"
          }
        ],
        "card": "bet_field",
        "id": "bet_field:rose:NOCK:65",
        "kind": "bet_field",
        "links": [
          {
            "label": "Bet field",
            "url": "#bet-field"
          }
        ],
        "numbers": {
          "bets_counted": "3",
          "bets_left_out": "0",
          "block": "65543889",
          "direction": "rose",
          "level_pct": "65",
          "levels_crossed": "2",
          "nock_pct": "66.6",
          "nock_usd": "118.79",
          "side": "NOCK",
          "total_usd": "178.29",
          "was_pct": "40.1",
          "weth_pct": "33.4",
          "weth_usd": "59.50"
        },
        "push": "Bet field rose past 65% NOCK: now 66.6% NOCK ($118.79 NOCK, $59.50 WETH) at block 65543889; it was 40.1% at block 65110994. 2 levels crossed: 60% and 65% NOCK.",
        "source": "derived_metrics.bet_suggestion.heavy_side",
        "text": "Bet field rose past 65% NOCK: now 66.6% NOCK ($118.79 NOCK, $59.50 WETH) at block 65543889; it was 40.1% at block 65110994. 2 levels crossed: 60% and 65% NOCK. Bets holding NOCK: #5477100 $32.46 NOCK of $83.74; #5560041 $63.27 NOCK of $71.49; #5584842 $23.06 NOCK of $23.06.",
        "tier": "top",
        "title": "BET FIELD",
        "what_changed": "The bet field's NOCK share rose past 65% since the previous snapshot.",
        "would_sign": null
      },
      "heavy_side": {
        "anchor": "#bet-field",
        "bets_counted": 3,
        "bets_left_out": 0,
        "block": 65543889,
        "crossing": {
          "count": 2,
          "direction": "rose",
          "level_pct": "65",
          "levels_crossed": [
            {
              "direction": "rose",
              "level_pct": "60",
              "side": "NOCK"
            },
            {
              "direction": "rose",
              "level_pct": "65",
              "side": "NOCK"
            }
          ],
          "now_pct": "66.6",
          "push": "Bet field rose past 65% NOCK: now 66.6% NOCK ($118.79 NOCK, $59.50 WETH) at block 65543889; it was 40.1% at block 65110994. 2 levels crossed: 60% and 65% NOCK.",
          "side": "NOCK",
          "was_pct": "40.1"
        },
        "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
        "heavy_bets": [
          {
            "nft_id": "5477100",
            "nock_usd": "32.46",
            "position_id": "aerodrome-cl:base:5477100",
            "side_usd": "32.46",
            "status": "in_range",
            "total_usd": "83.74",
            "weth_usd": "51.28"
          },
          {
            "nft_id": "5560041",
            "nock_usd": "63.27",
            "position_id": "aerodrome-cl:base:5560041",
            "side_usd": "63.27",
            "status": "in_range",
            "total_usd": "71.49",
            "weth_usd": "8.22"
          },
          {
            "nft_id": "5584842",
            "nock_usd": "23.06",
            "position_id": "aerodrome-cl:base:5584842",
            "side_usd": "23.06",
            "status": "out_of_range",
            "total_usd": "23.06",
            "weth_usd": "0.00"
          }
        ],
        "invalid": null,
        "left_out": [],
        "levels_pct": [
          "60",
          "65",
          "70",
          "75",
          "80"
        ],
        "nock_pct": "66.6",
        "nock_usd": "118.79",
        "previous": {
          "block": 65110994,
          "nock_pct": "40.1",
          "reason": null,
          "status": "known",
          "weth_pct": "59.9"
        },
        "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
        "statement": "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
        "status": "crossed",
        "text": "Bet field rose past 65% NOCK: now 66.6% NOCK ($118.79 NOCK, $59.50 WETH) at block 65543889; it was 40.1% at block 65110994. 2 levels crossed: 60% and 65% NOCK. Bets holding NOCK: #5477100 $32.46 NOCK of $83.74; #5560041 $63.27 NOCK of $71.49; #5584842 $23.06 NOCK of $23.06.",
        "total_usd": "178.29",
        "weth_pct": "33.4",
        "weth_usd": "59.50"
      },
      "name": "2026-12-02 to 2026-12-03, the operator's levels: two levels risen past"
    },
    {
      "event": {
        "bets": [
          {
            "nft_id": "6509593",
            "nock_usd": "27.46",
            "position_id": "aerodrome-cl:base:6509593",
            "side_usd": "27.46",
            "status": "in_range",
            "total_usd": "39.26",
            "weth_usd": "11.80"
          }
        ],
        "card": "bet_field",
        "id": "bet_field:fell:NOCK:70",
        "kind": "bet_field",
        "links": [
          {
            "label": "Bet field",
            "url": "#bet-field"
          }
        ],
        "numbers": {
          "bets_counted": "1",
          "bets_left_out": "0",
          "block": "66137888",
          "direction": "fell",
          "level_pct": "70",
          "levels_crossed": "3",
          "nock_pct": "69.9",
          "nock_usd": "27.46",
          "side": "NOCK",
          "total_usd": "39.26",
          "was_pct": "100.0",
          "weth_pct": "30.1",
          "weth_usd": "11.80"
        },
        "push": "Bet field fell back below 70% NOCK: now 69.9% NOCK ($27.46 NOCK, $11.80 WETH) at block 66137888; it was 100.0% at block 66104889. 3 levels crossed: 80%, 75% and 70% NOCK.",
        "source": "derived_metrics.bet_suggestion.heavy_side",
        "text": "Bet field fell back below 70% NOCK: now 69.9% NOCK ($27.46 NOCK, $11.80 WETH) at block 66137888; it was 100.0% at block 66104889. 3 levels crossed: 80%, 75% and 70% NOCK. Bets holding NOCK: #6509593 $27.46 NOCK of $39.26.",
        "tier": "top",
        "title": "BET FIELD",
        "what_changed": "The bet field's NOCK share fell back below 70% since the previous snapshot.",
        "would_sign": null
      },
      "heavy_side": {
        "anchor": "#bet-field",
        "bets_counted": 1,
        "bets_left_out": 0,
        "block": 66137888,
        "crossing": {
          "count": 3,
          "direction": "fell",
          "level_pct": "70",
          "levels_crossed": [
            {
              "direction": "fell",
              "level_pct": "70",
              "side": "NOCK"
            },
            {
              "direction": "fell",
              "level_pct": "75",
              "side": "NOCK"
            },
            {
              "direction": "fell",
              "level_pct": "80",
              "side": "NOCK"
            }
          ],
          "now_pct": "69.9",
          "push": "Bet field fell back below 70% NOCK: now 69.9% NOCK ($27.46 NOCK, $11.80 WETH) at block 66137888; it was 100.0% at block 66104889. 3 levels crossed: 80%, 75% and 70% NOCK.",
          "side": "NOCK",
          "was_pct": "100.0"
        },
        "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
        "heavy_bets": [
          {
            "nft_id": "6509593",
            "nock_usd": "27.46",
            "position_id": "aerodrome-cl:base:6509593",
            "side_usd": "27.46",
            "status": "in_range",
            "total_usd": "39.26",
            "weth_usd": "11.80"
          }
        ],
        "invalid": null,
        "left_out": [],
        "levels_pct": [
          "60",
          "65",
          "70",
          "75",
          "80"
        ],
        "nock_pct": "69.9",
        "nock_usd": "27.46",
        "previous": {
          "block": 66104889,
          "nock_pct": "100.0",
          "reason": null,
          "status": "known",
          "weth_pct": "0.0"
        },
        "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
        "statement": "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
        "status": "crossed",
        "text": "Bet field fell back below 70% NOCK: now 69.9% NOCK ($27.46 NOCK, $11.80 WETH) at block 66137888; it was 100.0% at block 66104889. 3 levels crossed: 80%, 75% and 70% NOCK. Bets holding NOCK: #6509593 $27.46 NOCK of $39.26.",
        "total_usd": "39.26",
        "weth_pct": "30.1",
        "weth_usd": "11.80"
      },
      "name": "2026-12-04 19:09 to 20:59, the operator's levels: three levels fallen below"
    },
    {
      "event": {
        "bets": [],
        "card": "bet_field",
        "id": "bet_field:split",
        "kind": "bet_field",
        "links": [],
        "numbers": {
          "bets_counted": "1",
          "bets_left_out": "0",
          "block": "66083889",
          "direction": null,
          "level_pct": null,
          "levels_crossed": null,
          "nock_pct": "52.8",
          "nock_usd": "21.08",
          "side": null,
          "total_usd": "39.95",
          "was_pct": null,
          "weth_pct": "47.2",
          "weth_usd": "18.87"
        },
        "push": null,
        "source": "derived_metrics.bet_suggestion.heavy_side",
        "text": "Bet field: 52.8% NOCK, 47.2% WETH; next levels 60% NOCK (up) and 60% WETH (the other side); no crossing is measured this cycle: the previous snapshot counted no bets.",
        "tier": "quiet",
        "title": "BET FIELD",
        "what_changed": "The bet field's split between NOCK and WETH.",
        "would_sign": null
      },
      "heavy_side": {
        "anchor": "#bet-field",
        "bets_counted": 1,
        "bets_left_out": 0,
        "block": 66083889,
        "crossing": null,
        "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
        "heavy_bets": [],
        "invalid": null,
        "left_out": [],
        "levels_pct": [
          "60",
          "65",
          "70",
          "75",
          "80"
        ],
        "nock_pct": "52.8",
        "nock_usd": "21.08",
        "previous": {
          "block": null,
          "nock_pct": null,
          "reason": "the previous snapshot counted no bets",
          "status": "unknown",
          "weth_pct": null
        },
        "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
        "statement": "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
        "status": "previous_unknown",
        "text": "Bet field: 52.8% NOCK, 47.2% WETH; next levels 60% NOCK (up) and 60% WETH (the other side); no crossing is measured this cycle: the previous snapshot counted no bets.",
        "total_usd": "39.95",
        "weth_pct": "47.2",
        "weth_usd": "18.87"
      },
      "name": "2026-12-04 11:59 to 17:59: the previous share unknown"
    },
    {
      "event": {
        "bets": [],
        "card": "bet_field",
        "id": "bet_field:split",
        "kind": "bet_field",
        "links": [],
        "numbers": {
          "bets_counted": "4",
          "bets_left_out": "0",
          "block": "66916618",
          "direction": null,
          "level_pct": null,
          "levels_crossed": null,
          "nock_pct": "42.8",
          "nock_usd": "68.83",
          "side": null,
          "total_usd": "160.68",
          "was_pct": null,
          "weth_pct": "57.2",
          "weth_usd": "91.85"
        },
        "push": null,
        "source": "derived_metrics.bet_suggestion.heavy_side",
        "text": "Bet field: 42.8% NOCK, 57.2% WETH; operator_profile.nock_bets.heavy_side_levels_pct must list levels above 50 and at most 100; got 50 in [50], so no heavy-side rule applies.",
        "tier": "quiet",
        "title": "BET FIELD",
        "what_changed": "The bet field's split between NOCK and WETH.",
        "would_sign": null
      },
      "heavy_side": {
        "anchor": "#bet-field",
        "bets_counted": 4,
        "bets_left_out": 0,
        "block": 66916618,
        "crossing": null,
        "field_only_note": "The levels are read on the whole field, never on one bet: a bet out of its range holds one token only by construction, so on its own it is always 100% one side.",
        "heavy_bets": [],
        "invalid": "operator_profile.nock_bets.heavy_side_levels_pct must list levels above 50 and at most 100; got 50 in [50]",
        "left_out": [],
        "levels_pct": [
          "50"
        ],
        "nock_pct": "42.8",
        "nock_usd": "68.83",
        "previous": {
          "block": 66405877,
          "nock_pct": "44.8",
          "reason": null,
          "status": "known",
          "weth_pct": "55.2"
        },
        "setting_key": "operator_profile.nock_bets.heavy_side_levels_pct",
        "statement": "A measurement of the bet field at the bet pool's price. NockNock states the split and, when it crosses one of your levels between two snapshots, the level and the direction, once. It builds no transaction and does not say what to do.",
        "status": "invalid",
        "text": "Bet field: 42.8% NOCK, 57.2% WETH; operator_profile.nock_bets.heavy_side_levels_pct must list levels above 50 and at most 100; got 50 in [50], so no heavy-side rule applies.",
        "total_usd": "160.68",
        "weth_pct": "57.2",
        "weth_usd": "91.85"
      },
      "name": "live, levels [50]: invalid"
    }
  ]
} as any;

/** A state by its name in the golden file. */
export function heavyState(prefix: string): HeavySideState {
  const s = BET_FIELD_HEAVY_GOLDEN.states.find((x) => x.name.startsWith(prefix));
  if (!s) throw new Error(`no heavy-side state ${prefix}`);
  return s;
}
