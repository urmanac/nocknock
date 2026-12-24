# NockNock Agent Orchestration Guide (`AGENTS.md`)

This guide captures the operational rules, environment quirks, toolchain configurations, and tribal knowledge required for autonomous agents to develop, test, and release **NockNock**.

---

## 1. Non-Negotiable Branch Protection & Git Protocol

- **`main` is protected**:
  - Direct pushes to `main` are rejected by GitHub remote rules.
  - Force pushes (`git push -f`) and deletions on `main` are strictly forbidden for everyone (including repository administrators).
- **All changes MUST land via Pull Requests**:
  - Always branch off `main`: `git checkout -b <branch-name>`
  - Push branch: `git push -u origin <branch-name>`
  - Create PR: `unset GITHUB_TOKEN && gh pr create --fill`
  - Merge PR: `unset GITHUB_TOKEN && gh pr merge <PR_NUMBER> --merge`
  - Pull merged `main`: `git checkout main && git pull origin main`
- **Release Tags**:
  - Tags are NOT protected by branch rules. They can be created, pushed, and deleted.
  - **Never tag or push a release until**:
    1. The feature/fix is merged to `main`.
    2. All CI checks on `main` have completed green.
    3. The version section in `CHANGELOG.md` is populated.
  - If a premature tag is pushed, immediately delete it:
    ```bash
    git tag -d vX.Y.Z
    git push --delete origin vX.Y.Z
    unset GITHUB_TOKEN && gh release delete vX.Y.Z --yes
    ```

---

## 2. GitHub CLI & Credential Management

- **The `GITHUB_TOKEN` Environment Quirk**:
  - Subshells and AI runner processes often inherit a restricted or scoped `GITHUB_TOKEN` that lacks write/PR permissions on `urmanac/nocknock`.
  - **Crucial Rule**: ALWAYS prepend `unset GITHUB_TOKEN` to all `gh` commands:
    ```bash
    unset GITHUB_TOKEN && gh pr create ...
    unset GITHUB_TOKEN && gh pr merge ...
    unset GITHUB_TOKEN && gh run watch <RUN_ID>
    unset GITHUB_TOKEN && gh release view ...
    ```
  - Unsetting the variable forces `gh` to fall back to the host keychain credentials which hold repository admin rights.

---

## 3. WASM Brain Toolchain & WASIP1 Linker

- **Target**: `wasm32-wasip1` using stable Rust.
- **Linker Flag Requirement**:
  - Extism / WIT bindings import host runtime symbols (e.g. `logger:log-debug`).
  - Without the `--allow-undefined` linker flag, `rust-lld` fails with undefined external symbol errors.
  - **Always ensure**:
    - `brain/.cargo/config.toml` contains:
      ```toml
      [target.wasm32-wasip1]
      rustflags = ["-C", "link-arg=--allow-undefined"]
      ```
    - When invoking `cargo build` in CI or makefiles:
      ```bash
      RUSTFLAGS="-C link-arg=--allow-undefined" cargo build --target wasm32-wasip1 --release
      ```
- **Invariant**: The Brain is pure deterministic mathematical logic (LP ratios, tick conversions, floor checks). It has zero dependencies on network, databases, or system clocks.

---

## 4. Ingestion Worker & SQLX Offline Mode

- **SQLX Offline Compilation**:
  - The worker uses compile-time checked queries via `sqlx`.
  - In CI or developer environments without a live PostgreSQL database, cargo builds will fail unless `SQLX_OFFLINE=true` is set.
  - The repo includes the query cache in `ingestion-worker/.sqlx/`.
  - **Always build with**:
    ```bash
    cd ingestion-worker && SQLX_OFFLINE=true cargo build --release
    ```
- **Module layout (since #97)**: `src/main.rs` holds the config schema, every shared type and
  startup. Functions live in modules: `adapters/` (one file per protocol; `adapters/mod.rs`
  holds every function that branches on the protocol string), `onchain` (one cycle's reads),
  `valuation`, `advice`, `lp_rebuild`, `plan`, `plan_rules` (#228, snapshot 2.18.0: `accumulation_plan.target_nock` and `dip_rule`, no default for any number, an empty or impossible one makes the plan `invalid`, and so does any unknown key of `accumulation_plan` (`unknown_settings`); a key written twice already stops the load, because `load_app_config` reads YAML with the `config` crate (yaml-rust2) and not serde_yaml, so test a config through it; `next_buy` states a buy that is not due yet and is never larger than what is left can make it; the dip rule is the only thing that asks for more than the nominal tranche, the budget and every guardrail apply after it, and an unreadable price never enlarges a buy; whether a plan is over (`plan_end`) reads the ledger totals alone: never make it read the price, or a plan would end and reopen as the price moves; a step crossed changes the amount and never the directive title, so it pushes nothing: never put the amount in the title; tests in `tests_plan_rules.rs`, golden `testdata/plan_rules/golden_plan_rules.json`, rewritten with `NOCKNOCK_BLESS_GOLDEN=1 cargo test test_golden_plan_rules` and read by the stdio MCP test and by the dashboard's `planRules.render.test.tsx`), `plan_rules_text` (its words, shared with the stdio MCP), `ledger`, `claims`, `market`, `ingest`, `api`,
  `aero_rewards`, `aero_text`, `harvest_principal`, `gauge_reward` (#222: AERO in a transaction record-harvest refuses is booked alone when a known gauge's own claim event equals the AERO minted to the wallet; `RECORDED_GAUGES` keeps a claim provable after its position is gone: add a gauge there only after checking it against its pool on-chain, never from a receipt; tests in `tests_gauge_reward.rs` on the real receipts in `testdata/harvest/gauge_rewards_2026-12.json`), `v4_withdrawal` (#222: record-harvest books the fees inside a Uniswap v4 USDC/NOCK withdrawal; the principal is `records_range::withdrawn_principal` at the pool's last `Swap` before it, read in at most four 45,000-block windows; a withdrawal that is not alone in its transaction, a node that refuses or whose answer lacks the withdrawal's own event, no swap, or principal above what was received is refused: never loosen that; tests in `tests_v4_withdrawal.rs` on the fifteen real withdrawals in `testdata/harvest/v4_withdrawals_2026-12.json`, checked against the pool's own fee growth), `v4_deposit` (#229: record-harvest books the fees a pool nets into a deposit to an open Uniswap v4 USDC/NOCK range, income by the operator's decision unless their CPA says otherwise: what the added liquidity costs at the same `Swap`, rounded up, less what the wallet paid, and only when the pool's fee growth inside the ticks at the block before gives the same to the raw unit: never drop that second proof, because on both real deposits a missing `Swap` gives plausible wrong fees without it; every event in the receipt must be the deposit, its payment or an approval; such a row never arrived in the wallet, so its `from_address` is `netted-into-deposit:` and the position's id, which the export's description, the JSON `note` and the answer's `deposit` read (`netted_into`): a new reader of `harvest_events` that lists rows must say it too, and a build older than v0.13.0 exports such a row as an ordinary fee harvest; tests in `tests_v4_deposit.rs` on the two real deposits in `testdata/harvest/v4_topups_2026-12.json`), `rewards`, `reward_text`, `closed`, `closed_text`, `fill_verify`, `fill_detection`, `fill_text`, `route_quotes`, `quote_text`, `cost_basis`, `cost_basis_text`, `rpc`, `evm`, `calldata`, `contracts`, `notify`, `mcp_text`, `reserve_text` (shared with the stdio MCP), `floor_breach` (the floor-crossing price, #165; `floor_breach_with` adds hypothetical ranges), `floor_breach_text` (shared with the stdio MCP), `ladder` (the read-only ladder simulator, #166: `GET /v1/simulate/ladder` and the `simulate_ladder` tool, from the stored snapshot only), `ladder_text` (its text, tool schema and arguments, shared with the stdio MCP), `ladder_track` (a deployed ladder tracked as `role: ladder`, #167: config checks, the deposit-receipt baseline and `data.ladders[]`; `contracts::is_nock_lp` is NOCK LP without ladders), `ladder_track_text` (its MCP lines, shared with the stdio MCP), `ladder_suggest` (the ladder suggestion, #168: `derived_metrics.ladder_suggestion` from the assembled snapshot through the simulator, a top-of-page event that never changes the directive; with `operator_profile.ladder_rungs` set, `shape_suggestion` builds it from `derived_metrics.ladder_shape` instead, one numbered deposit per rung still to deposit, and a tracked ladder no longer hides it; a ladder laid and then emptied whole is offered again (#187: `emptied_ladder` in `ladder`, `reoffer`, quiet and carried from the previous snapshot by `carry_reoffer` until deposited in full; the cycle sets the emptied database rows aside with `position_detect::set_aside_emptied_rungs`, each checked empty in that snapshot, never a config.yaml entry; tests in `tests_ladder_reoffer.rs`); each rung is measured by liquidity and the plan is frozen by the first near or deep rung deposited (`simulate_shape` in `ladder`); tests in `tests_ladder_suggest.rs`, `tests_ladder_bottle.rs` and `tests_ladder_liquidity.rs` (deposit by deposit while the price moves), goldens `testdata/ladder_suggest/golden_ladder_suggest.json` for one rung and `golden_ladder_bottle.json` for a shape), `ladder_suggest_text` (its get_shot_advice section, shared with the stdio MCP), `ladder_maintenance` (#169: `derived_metrics.ladder_maintenance`, per tracked rung its role's rule against `operator_profile.ladder_maintenance`, whose six settings have no defaults and leave a rule off until all are set: the near move keeps the rung's width, the deep pull follows a fill and a recovery, a deep rung at its bottom is reported and never re-laddered lower, the deep pull "cannot fire" only when its recovery is at least the rung's width and the price has not yet made the low under the bottom that would let it (#207: never measured from a dip that is not deep enough yet, which is a "not yet" line in the rung's text, `deep_depth_note`), a cap that sold is stated; its clocks are carried from the previous snapshot with a gap rule, no table; tests and the live bottle fixture in `tests_ladder_maintenance.rs` and `testdata/ladder_maintenance/`), `events` (#169: `derived_metrics.events[]`, every call to action as a push-ready event with a tier, top | quiet, and `directive_tier`; it never changes the directive or a push, and notify.rs does not read it; the closed positions are one quiet event, id `closed_positions`, however many are closed (#193, snapshot 2.16.1; tests in `tests_closed_events.rs` on the stored snapshot `testdata/events/live_2026-12-06.json`); `ladder_maintenance` and `events` are left out of the state hash), `events_text` (the `• Top of page`, `• Quiet`, `• Ladder maintenance` and `• Ladder shape` lines of get_shot_advice, shared with the stdio MCP; golden `testdata/ladder_maintenance/golden_events_text.json`), `ladder_profile` (#169: `derived_metrics.ladder_profile`, every deployed USDC/NOCK range as a bar whose area on a log price axis is its capital, stacked, clipped to the ladder zone; out of the state hash; tests in `tests_ladder_profile.rs`), `fee_yield` (fees per unit of liquidity measured on our own tracked ranges from stored snapshots, 2.10.0: at most one bounded query an hour, carried forward; `derived_metrics.fee_yield` and `pool_mechanics[].active_liquidity_raw` are left out of the state hash; the ladder simulator's rungs, `shape=configured` and `derived_metrics.ladder_shape` are in `ladder`; tests in `tests_fee_yield.rs` and `tests_ladder_rungs.rs`), `mint_math` (exact integer mint amounts: TickMath, LiquidityAmounts and SqrtPriceMath on a small big integer, no crate), `tracked` (positions tracked from the database, v0.9.0: the store and its SQL, the merge after `config.yaml`'s positions, the owner check; `PositionStore::Mem` is the same rules in memory for tests), `position_detect` (finding the wallet's Uniswap v4 position NFTs on-chain before the position reads: the transfer scan, the decision to track or offer, `derived_metrics.position_detection` and the `/v1/positions/*` routes; `/v1/positions/untrack-many` (#202) untracks a list by UNTRACK's rules with one cycle after the last write and none when nothing changed, tests in `tests_untrack_many.rs`), `position_detect_text` (its MCP lines, shared with the stdio MCP), `bet_suggest` (WETH/NOCK bets, #181: `role: bet`, `operator_profile.nock_bets` with no defaults, and `derived_metrics.bet_suggestion` from the assembled snapshot: the range is the pool tick plus and minus the width rounded to the spacing, exact amounts from `mint_math::exact_mint`, gates settings, gas floor, total NOCK at the floor, no bet in range; `contracts::is_nock_lp` leaves bets out), `bet_suggest_text` (its get_shot_advice section, shared with the stdio MCP), `bet_detect` (bets found through the bet pool's gauge before the position reads: `stakedValues(wallet)`, then `depositBlock`, the gauge's Deposit log in that one block and the receipt; tracked by itself only when the wallet sent the deposit, the NFT was minted to the Aero router and moved to the bet gauge in that transaction and the bet pool minted the range: never loosen that; bet rows are `tracked_positions` rows with protocol `aerodrome-cl` and the v4 scan reads only its own rows; tests in `tests_bets.rs` with real answers in `testdata/bets/chain_fixture.json`, golden `testdata/bets/golden_bet_suggestion.json`; the bet field, snapshot 2.16.0, #196: each bet's `nock_per_weth_low`/`_high` from its ticks and its `nock_usd`/`weth_usd` at the bet pool's price, no RPC; tested on `testdata/bets/live_bets_2026-12-06.json`, golden `testdata/bets/golden_bet_field.json`, which `frontend/src/betField.fixture.ts` copies; the heavy-side levels are `bet_field` (`derived_metrics.bet_suggestion.heavy_side`, `operator_profile.nock_bets.heavy_side_levels_pct` with no default: a crossing of a level, either way, against the previous snapshot is a top event for one cycle and one pushed line through `closed_notes` in ingest.rs, field level only; tests in `tests_bet_field.rs` on the live recording and `testdata/bets/history_bet_field.json`, golden `testdata/bets/golden_bet_field_heavy_side.json`, which `frontend/src/betFieldHeavy.fixture.ts` copies); a Uniswap v3 WETH/NOCK range is a bet only as a `role: bet` config.yaml entry (#211): never suggested or detected, its legs valued at its own pool's tick from `pool_mechanics` (`price_from: own_pool`) and never at the bet pool's, `earns: swap_fees`; tests in `tests_v3_bet.rs` on the live recording `testdata/bets/live_v3_bet_2026-12-19.json`, which `frontend/src/betFieldV3.fixture.ts` copies), `exit_quotes` (the exit preview, snapshot 2.16.0: `derived_metrics.exit_preview` built from the assembled snapshot by `attach_exit_preview`, which takes no HTTP client and is left out of the state hash; and the on-demand exit quotes, NOCK in and USDC out at one block, read only by `POST /v1/exit/quotes/refresh` for a signed-in viewer on its own 60 s cooldown, held in `AppState.exit` in memory only and served by `GET /v1/exit/quotes/latest`; its routes are `route_table()` reversed by `reversed`, plus the Aerodrome v2 volatile pool asked with its own `getAmountOut` and the second Uniswap v4 pool, nine in all; three places, `EXIT_PLACES`: Aero is what the Aero app's quoter answers, and the v2 pool is its own place with no swap link: never file its figure under "Aero" or beside the app.aero.xyz link, because that quoter does not price it; the read runs in its own task so a client that goes away does not cancel it, and `ExitState::hold` never lets an attempt with no block replace a read that has one; a call is asked again only on a node's RPC error that is not a revert (`is_node_error_answer`), never on HTTP 429 or a timeout, and the quotes go out `EXIT_QUOTES_AT_ONCE` at a time; an unparsable wallet NOCK row is "not known" (`wallet_nock_unknown`, 409 `WALLET_NOCK_NOT_REPORTED`), never zero; read-only: no swap, approval or withdrawal calldata exists in it; tests in `tests_exit.rs`, which replay one recorded read of 26 requests, `testdata/exit/sell_quotes_block_66880123.json`, through a local JSON-RPC server; the files the worker pins and the dashboard's `exit.fixture.ts` copies byte for byte are `exit_preview_block.json`, `exit_preview_event.json`, `exit_quotes_payload_block_66880123.json`, `exit_quotes_partial_block_66880123.json` and `exit_quotes_not_read.json`), `exit_text` (its wording, the `get_exit_preview` tool and its text, shared with the stdio MCP; golden `testdata/exit/golden_exit_preview_text.json`), `below_bottom` (#198: `derived_metrics.below_bottom` while NOCK is under `ladder_bottom_usd`; every setting in `operator_profile.below_bottom` has no default and a rule stays off until all it needs are set: the alert is pushed once per episode, its clocks carried from the previous stored snapshot so a restart neither repeats nor swallows it, and re-arms only after `rearm_hours_above` at or above the bottom; the LP tranche suggestion is `lp_multiplier` times the usual while NOCK LP holds nothing, NOCK only from strictly above the floor, the reserve only with `reserve_funds_below_bottom: true`, what limits it said; each concentrated USDC/NOCK range of the double states its room below spot (1 − bottom/spot) and USDC share at spot, and with `min_room_below_pct` set (no default; the `reanchor` rule) a range with less room, or out of range below its bottom, has its doubled deposit re-anchored to a new position at its own ratio to the ladder bottom times spot, snapped outward to the tick spacing, with `mint_math`'s exact amounts, the same funding limits and the v4 new-position link (`LpSuggestion.new_position`, snapshot 2.16.0); the buy with the USDC saved is the same deposits' USDC at the bottom less at spot (`mint_math`, on the re-anchored range when it is the one suggested), capped by the USDC left; the signals are descriptive, on hourly closes of stored snapshots read at most once per UTC hour, and never change an amount or the directive; below the bottom every quiet tick is a full read; the block is out of the state hash; tests in `tests_below_bottom.rs` with every stored price of 2026-12-02..06 in `testdata/below_bottom/price_rows.json`, golden `testdata/below_bottom/golden_below_bottom_text.json`), `below_bottom_text` (its get_shot_advice section, shared with the stdio MCP), `reserve_path` (#204, snapshot 2.17.0: the `note` and `below_bottom_path` of the top-of-page reserve event while NOCK is above `ladder_bottom_usd`: whether the reserve holds at the bottom, the shortfall at 90/75/50% of it (display constants) and at each concentrated range's all-NOCK price under it, on the reserve gate's model (`ladder::existing_at_ratio`), its limit the reserve less wallet USDC, and a tracked cap's USDC above its top; it never changes the event's tier or text; printed as `Note:` under the top-of-page line by `events_text`; tests in `tests_reserve_path.rs` on the live snapshot `testdata/reserve_path/live_2026-12-15.json`, checked against the simulator's grid), `structural_channels` (#200, snapshot 2.17.0: `derived_metrics.structural_channels`, the channels on NOCK's hourly closes, pure, closes in and channels out; the closes come from `below_bottom::price_history_for_cycle`, one bounded query per UTC hour shared with the below-bottom signals and carried forward; a channel is the mean of its last 20 closes with 1 and 2 sigma bands, no regression; the break rule is `operator_profile.structural_channels` {`band_sigma`, `closes_outside`} with no defaults, off until both are set (`break_rule.state` on | off | invalid): that many closes in a row outside the band of the 20 closes ending at each, same side, an hour apart, end the channel at the first, and the next is not tested until it holds 20; a close on the band line is inside, and the side is counted in whole numbers (`band_side`: the closes in units of 0.00000001 USD, `band_sigma` as the decimal written): never turn it back into a float comparison, because 16 closes at one price then 4 at another are exactly 2 sigma and rounding called such a close outside; 336 h loaded and 168 h published, and `window.settled` is the reason a published break does not move when the window slides: a settled block's channels are the ones counted from the first stored close, either after 19 closes in a row that start no run (`settle_index`) or in a young history, which is `PriceHistory.stored_before == Some(false)` from the hourly read's own query and never the absence of a reading in the hour before the window (the recording's 18-hour gap is not a young history); never drop `settle_index` or publish the first channel's warm-up points, because both would make a break depend on where the loaded window starts; the whole block is out of the state hash and no event, push or directive reads it: never wire it into notify.rs or events.rs without a new operator decision; a stored row keeps the times without the points (`slim_stored_channels`); tests in `tests_structural_channels.rs` on every stored price of 2026-12-02..23 in `testdata/structural_channels/price_rows_2026-12-02_2026-12-23.json`, recorded from `GET /v1/snapshot/historical`, golden `testdata/structural_channels/golden_channels.json` (six blocks: the rule on at 2 and 2, off, what a stored row keeps, 19 closes, an unreadable history, and the week with the recording's one gap), rewritten with `NOCKNOCK_BLESS_CHANNELS=1 cargo test tests_structural_channels` and then copied into `frontend/src/structuralChannels.fixture.ts`, whose test compares the copy with the file; the dashboard draws it in `frontend/src/components/StructuralChannelsChart.tsx` on its own USD-per-NOCK axis (`structuralChannels.ts` builds the rows, `channelWording.ts` holds the words): never draw it on a portfolio-value axis, and a block whose `series` is not `nock_usd_hourly_close` is not drawn at all), `records` (#188, pure; only its receipt helpers and one withdrawal's split are called yet, by `v4_withdrawal` and `v4_deposit`: one class per wallet transaction and `build`, from receipts alone) and `records_range` (the Uniswap v4 USDC/NOCK range record with its two readings, with fees and principal only; a burn rounds down, `mint_math::amounts_for_burn`; tests in `tests_records_range.rs` on the real receipts of `testdata/records/`, golden `golden_range_records.json`), `history` (#56, the transaction inventory, pure: the transfer index's request and strict parser, what makes a transaction storable, its fee, and `history_status`; a year has no "complete" flag, because sent transactions are proved by nonces, ETH by the balance, and tokens others sent by nothing: never add one), `history_store` (its tables, `Pg` and `Mem`, runtime SQL), `history_read` (one bounded read on `POST /v1/history/backfill`, never in a cycle: ten index queries a UTC year, each cursor held below the first hash not stored and keeping the hashes it waits for (`unstored`), its page limit counted from the furthest block listed (`listed_to`), then the nonce walk, which runs even when a hash is unstored and goes on past a nonce the node refuses; whatever ends a listing early (`Listed.error` for a page refused, unanswered or unreadable, which ends that query only; a `Stop` for HTTP 429 or the clock), what it brought goes through `move_cursors` first: never return from a listing without its entries, because the index can leave a hash out the next time; a hash a listing leaves out is asked for directly and let go only when two reads found no receipt and its block, read whole, without it (`block_lacks`, `absent`, `not_on_chain`), and its receipt is still asked for in every later read: never drop one because a listing omits it; the count and the balance are read and kept apart (`checked_block`, `balance_block`); what failed in an earlier read (`failed_before`) is asked for last and does not count toward the three failures in a row that end a read: never let it, or three refused hashes end every later read; a closed year is listed whole again until a listing a day or more after its end brings nothing new (`settled`); HTTP 429 stops it; `left_to_read` puts what is open into `read.stopped`: never let a read end with null while something is left; `none_missing` is null unless the account was read to the year's end; a nonce is given up as used by no transaction only on an EIP-7702 authorization the wallet signed (`authorized_in_block`): never loosen that, though delegated code that runs CREATE raises the count too and such a nonce then stays missing; the RPC URL is taken out of a node's words by `without_endpoint` before they are cut; tests in `tests_history.rs` on 16 real consecutive transactions and one real EIP-7702 transaction, `testdata/history/`; its status is the dashboard's WALLET TRANSACTIONS card (#232, `frontend/src/inventory.ts` and `components/InventoryCard.tsx`): only what the worker proves up to a year's known last block reads as fine, a null or a missing field never does, there is no overall "complete", and an open year proves nothing while `pinned_block` is null, though the body says `swept` and `none_missing` true then; `last_read_at` stays with `pinned_block` when a try does not reach the chain (`save_scan`): never state one read's date beside another's block, and `last_try_reached_the_chain` is read back from how `last_error` begins (`NOT_REACHED`), because v0.13.0 has one migration; `reading` is false only with the figures the last read left; `tests_history_card.rs` pins the bodies `testdata/history/card_*.json`, which `frontend/src/inventory.fixture.ts` reads in place (`NOCKNOCK_BLESS_HISTORY=1 cargo test tests_history::card` rewrites them)), `mcp_http`, and `tests` (each feature since #91 adds its own `tests_<topic>.rs`; the v0.8.1 burn-down's are in `tests_burndown.rs`).
  The HTTP router is `api::api_router`, with the cross-site write guard (#133); every
  ingestion cycle runs through `ingest::CycleGate`, one at a time (#134).
  `closed` (#144) decides when a configured position's NFT provably does not exist; the
  allow-list of contract answers is in `adapters/mod.rs`. The proof is read at one current
  block (`closed::fetch_proof_block`, `ProofClock`): never loosen that into reads at
  `latest`, because an id that is not minted yet answers like a burned one.
  `testdata/closed/cycle_fixture.json` is one whole cycle's real RPC answers, re-recorded with
  `NOCKNOCK_LIVE_RPC_URL=https://base-rpc.publicnode.com cargo test test_record_closed_cycle_fixture -- --ignored`
  (add `NOCKNOCK_RECORD_BLOCK=58646285` to add reads at the block it already holds; that
  keeps its gas price, so the golden file does not move).
  The exit read is re-recorded the same way, by the worker's own read path through a local
  proxy: `NOCKNOCK_LIVE_RPC_URL=https://base-rpc.publicnode.com cargo test test_record_exit_quotes_fixture -- --ignored`
  (the recorder refuses any other endpoint; add `NOCKNOCK_RECORD_BLOCK=66880123` to record
  again at the block the file already holds, which is what a change in what a read asks
  needs). A new block is a new file name and a new `EXIT_BLOCK` in `tests_exit.rs`. The
  pinned exit payloads and the MCP golden are then rewritten with
  `NOCKNOCK_BLESS_EXIT=1 cargo test tests_exit -- --test-threads=1` (one test at a time:
  the golden text is built from the payload file), the diff is reviewed, and the pinned
  files are copied into `frontend/src/exit.fixture.ts`, whose test compares each copy with
  its file.
  Moved items are `pub(crate)`. `testdata/golden_snapshot.json` pins the snapshot bytes: a
  refactor must leave it untouched; an intended behaviour change regenerates it with
  `NOCKNOCK_BLESS_GOLDEN=1 cargo test test_golden_snapshot` and the diff is reviewed.
  `tracked` and `position_detect` (v0.9.0) use runtime `sqlx::query`, so the `.sqlx` cache
  does not change with them. Their SQL, and the fill, route-quote and below-bottom price (with the hourly read the structural channels share) and harvest-ledger SQL, is run for real
  by eleven ignored tests against a scratch PostgreSQL whose name ends in `_scratch` (the
  migrations are applied to it). They share that database, so run them one at a time:
  `NOCKNOCK_SCRATCH_DATABASE_URL=postgres://…/nocknock_scratch cargo test scratch_database -- --ignored --test-threads=1`.
  A plain `postgres:16` container is enough (no TimescaleDB extension is needed).
  CI has no PostgreSQL: run it before a release that touches a query or a migration.
  `testdata/position_detect/chain_fixture.json` holds recorded chain answers for the scan
  (ONCHAIN_INTEGRATION.md §15); a position is tracked by itself only when the wallet itself
  minted it and its pool and ticks exactly match a suggested rung, or, for a near or deep
  rung whose top follows the price, it has that rung's bottom tick and a top within one
  band: never loosen that further, and never count a position that reached the wallet by
  transfer or was minted by another address, or a stranger's dust on a rung's public
  ticks marks it deployed. Untracked NFTs are re-read at most 40 a cycle, inside a 40 s
  budget.
- **Binaries Produced**:
  - `nocknock-ingestion-worker`: Background ingestion daemon and Axum REST API (port 8080).
  - `nocknock-mcp`: Stdio Model Context Protocol (MCP) server for Claude Desktop, Gemini Antigravity, and AI agents.

---

## 5. Frontend & Contract Testing

- **Contract Tests (`frontend/src/api/freshness.contract.test.ts`)**:
  - Vitest runs both unit staleness tests and live API schema validation.
  - In CI containers without the backend daemon running, tests MUST NOT hang.
  - Uses an `AbortController` (500ms timeout) in `beforeAll` to detect whether `localhost:8080` is reachable. If unreachable, live network tests are gracefully skipped while contract assertions and timestamp math tests run.
- **Node Toolchain**:
  - Configured for Node 22+ (local runtime is Node 26).
  - Build command: `cd frontend && npm run build` (tsc + vite).

---

## 6. GitHub Actions Workflows (Mecris / Moon Phase Alignment)

- **Node 20 Deprecation Notice**:
  - Runner images warn on Node 20 actions. Eliminate notices with the top-level env:
    ```yaml
    env:
      FORCE_JAVASCRIPT_ACTIONS_TO_NODE24: 'true'
    ```
- **Pinned Action Versions & Runners**:
  - Runners: Pin `runs-on: ubuntu-24.04` to eliminate `ubuntu-latest` migration notice annotations.
  - Every `uses:` is pinned to a **full commit SHA**, with the version it was tagged as in a
    trailing comment (since 2026-11-17, #146). Never add or bump an action by tag or branch:
    resolve the tag to its commit (`git ls-remote https://github.com/<owner>/<repo> 'refs/tags/<tag>^{}'`)
    and pin that. Versions in use:
    - Checkout: `actions/checkout` v7
    - Upload Artifacts: `actions/upload-artifact` v7
    - Download Artifacts: `actions/download-artifact` v8
    - Setup Node: `actions/setup-node` v7 (with `node-version: 22`)
    - Rust toolchain: `dtolnay/rust-toolchain` (pinned commit of its `stable` branch, `toolchain: stable`)
    - Rust cache: `Swatinem/rust-cache` v2
    - GitHub Release: `softprops/action-gh-release` v3
  - `ci.yml` declares `permissions: contents: read` at the top; only `create-release` asks for more.
- **Release Automation**:
  - The `create-release` job runs automatically on tag pushes (`v*`). The tag must be a plain
    version (`vX.Y.Z`); any other tag name stops the job.
  - Parses `CHANGELOG.md` via `awk` to extract version-specific release notes.
  - Attaches 4 artifacts:
    1. `nocknock_brain.wasm`
    2. `nocknock-ingestion-worker` (Linux x86_64)
    3. `nocknock-mcp` (Linux x86_64)
    4. `nocknock-frontend.tar.gz`

---

## 7. Local Tmux Background Orchestration

- The project uses persistent tmux sessions for local running:
  - `make tmux` starts session `nocknock`:
    - Window 0: `ingestion-worker` daemon on `:8080`
    - Window 1: `frontend` Vite dev server on `:3000`
  - `make tmux-status`: Verify session is alive.
  - `make tmux-attach`: Attach to interactive session (detach with `Ctrl-b d`).
  - `make tmux-stop`: Gracefully terminate both processes.

---

## 8. Android Toolchain Rule

- When working with Android subprojects (e.g. `moon-phase-clock` edge integration):
  - Always use the Android Studio bundled JDK:
    ```bash
    export PATH="/Applications/Android Studio.app/Contents/jbr/Contents/Home/bin:$PATH"
    ```

---

## 9. Pre-Flight Verification Checklist

Before pushing any PR or tag:
```bash
make test-brain       # 3 tests (WASM invariants)
make test-worker      # 1194 tests with the pinned bodies of the inventory card of #232, the plan's NOCK target and dip rule of #228, the wallet transaction inventory of #56, the range records of #188, the v4 withdrawal fees of #222, the fees netted into deposits of #229, the exit preview, the bet field and its heavy-side levels, the Hermes channel, below the ladder bottom with re-anchoring, the one closed-positions event of #193, the reserve note of #204, the deep pull's cannot-fire of #207 and the emptied ladder offered again of #187, the batch untrack of #202, the Uniswap v3 bet of #211, the structural channels on hourly closes with their break rule of #200 and the gauge-proven AERO of #222 (812 as of v0.10.0): 1135 worker + 59 MCP (decoding, advice, plan, LP sizing, Aero pools, surfaces, harvest ledger, collectible rewards, closed positions, burn-down #130-#137, gas-side ranges #151-#153, harvest principal #156-#157, standing reserve #162, floor crossing #165, ladders #166-#169, position detection, WETH/NOCK bets #181, wallet sign-in, presence and the quiet check, the exit preview, the bet field and its heavy-side levels #196, the Hermes channel #192, below the ladder bottom #198, the reserve note #204)
make test-frontend    # 924 tests with the wallet transactions card of #232, the plan's NOCK target and dip rule of #228, the exit preview, the bet field and its heavy-side levels, the Hermes channel, below the ladder bottom the dashboard defects of #193, the reserve note and the ladder offered again, the batch untrack and bet labels of #202, the Uniswap v3 bet of #211, the structural channels chart on NOCK's hourly closes with its ghosts and break marks of #200 (552 as of v0.10.0) (staleness, contract, display helpers, charts, surfaces, ledger, collectible rewards, closed positions, burn-down, NOCK-leg brackets, ETH/USDC brackets, reserve, ladders, events, ladder shape, bets, viewer sign-in, the exit preview, the bet field, below the ladder bottom)
make test-koinly      # 96 tests: tools/koinly, the merge plan and its check for #186 (synthetic data only; its results hold real rows and never go in the repo)
make dist             # Verifies packaging of dist/ binaries and tarballs
NOCKNOCK_API_URL=http://chudmax:8081 make test-mcp   # both MCP transports against the deployment
```
Counts only go up; a lower number means tests were lost. Run the suite and let it finish
before committing: never chain test, commit and push so that a failure cannot stop the push.

---

## 10. Long-Term Architectural Vision & Roadmaps

- For the philosophy behind the numbers (four pillars, gas is not cash, the wallet is the
  record, building in public), read the dated lore in [`docs/lore/`](docs/lore/), starting
  with [`2026-11-14-four-pillars-no-hurry.md`](docs/lore/2026-11-14-four-pillars-no-hurry.md).
  The enforceable rules are in [`OPERATOR_GUIDANCE.md`](OPERATOR_GUIDANCE.md) §7.
- [`HANDOFF.md`](HANDOFF.md) is a historical dossier (v0.2.1, 2026-10-12). Use it only for
  the long-range ideas it records:
  - Multi-tenant parameterization (custom operator profiles, flexible floors, dynamic tranches).
  - Urbit native architecture (`%nocknock` desk, `sur/nocknock.hoon`, `app/nocknock.hoon`).
  - Ames P2P sovereign syndicates and collective liquidity defense protocols.

---

## 11. Issue Triage, Label Taxonomy & Patch Cadence

- **SemVer Cadence Rule**:
  - **Features wait for minor versions (`v0.2.0`)**: Do not bundle new protocol features into patch releases.
  - **Patches (`v0.1.1`, `v0.1.2`, ...) ship continuously**: Release patches indefinitely until all confirmed defects and data-integrity gaps are closed.
- **The "Mock Data is a Bug" Invariant**:
  - In a sovereign state room, synthetic numbers, silent mock fallbacks, or static percentages in UI are **high-severity data-integrity bugs**, not cosmetic issues.
  - Never present mock data as live on-chain truth. If an RPC query fails, fail explicitly or set `degraded: true`.
- **Pre-Branching Triage Rule**:
  - Before writing fix code, every defect must be reported on GitHub with:
    - Root cause analysis with `file:line` references.
    - Reproduction steps and on-chain evidence (contract addresses, selectors, transaction hashes).
    - Labeling: `bug`, component (`frontend` or `backend`), severity (`data-integrity`), and target milestone (`patch-0.1.x`).
  - Refer to [`TRIAGE.md`](TRIAGE.md) for the active bug registry and triage taxonomy.

---

## 12. Operator Guidance & Standing Orders Reference

- Comprehensive operator guidance is compiled in [`OPERATOR_GUIDANCE.md`](OPERATOR_GUIDANCE.md).
- Agents must review `OPERATOR_GUIDANCE.md` for standing orders regarding:
  - Branch protection and explicit operator authorization before tagging releases.
  - The `unset GITHUB_TOKEN` elevated credential protocol.
  - Zero mock data invariants and configuration externalization.
  - On-chain reality: single sovereign wallet, 60/40 virtual sub-ledger, no custom wallet development.
  - Model Context Protocol (MCP) installation, activation, and playtesting requirements.

---

## 13. On-Prem Deployment: `chudmax` Is Infrastructure

Since 2026-11-13 NockNock runs continuously on the internal host `chudmax` (x86_64,
Ubuntu, LAN only). It is infrastructure, not production: the operator reads it to decide
what to do, so keep it running and honest, but its database is disposable. The wallet
and the chain are the record. If the database is lost, the recovery is a fresh start
(empty database, latest release, the wallet and `config.yaml`). Plan progress can be
restored by setting `accumulation_plan.starts_at` to the plan's real start and re-recording
each buy's transaction hash (receipts are re-verified on-chain); the high-water mark and
charts restart. See
[`docs/lore/2026-11-14-four-pillars-no-hurry.md`](docs/lore/2026-11-14-four-pillars-no-hurry.md).

- **Shape**: rootless Podman quadlets as systemd user units (`nocknock-db`,
  `nocknock-worker`, `nocknock-frontend`), lingering enabled. Dashboard
  `http://chudmax:3000`, API and HTTP MCP `http://chudmax:8081`. PostgreSQL is not
  published. Host port 8080 belongs to Strata: never take it.
- **Deploy**: `deploy/podman/deploy.sh chudmax` from a clean checkout of the commit you
  mean to run. It ships the working tree (minus gitignored files), builds on the host,
  and restarts. After a release, deploy the tagged commit so the host matches the tag.
- **Deploys are forward-only**: sqlx refuses to start a build that does not embed a
  migration the database already has (`Failed to run migrations: VersionMissing(<version>)`,
  then a restart every 5 seconds). So do not playtest a branch that carries a newer
  migration on chudmax and then redeploy an older commit or tag. To go back anyway: redeploy
  the newer build, or delete the newer rows from `_sqlx_migrations` in the `nocknock-db`
  container (the migrations are additive, so older code runs on the newer schema), or start
  from an empty database. `deploy.sh` does not ship nested git worktrees (#128).
  The newest is `20261224000015_wallet_transactions` (v0.13.0: the transaction inventory of
  #56, and the tables later steps of v0.13.0 fill; add no second migration to that release).
  Before it, `20261205000014_viewer_sessions` (v0.10.0: signed-in viewers), and
  `20261121000013_tracked_positions` (v0.9.0: `tracked_positions`,
  `position_candidates`, `position_detection_state`). It adds a second reason not to go
  back: a build older than v0.9.0 does not read `tracked_positions`, so once a position is
  tracked from the chain an older build publishes a total WITHOUT it and says nothing.
  Before running one, copy each row's `config_entry` from `GET /v1/positions/found` into
  `positions:` in `config.yaml` (DEPLOYMENT.md section 5).
- **Config and secrets**: the operator's `ingestion-worker/config.yaml` on the
  workstation is the source of truth (gitignored; it holds the Alchemy key, the
  accumulation plan and the operator's limits). `deploy.sh` stores it as the Podman
  secret `nocknock-config`. Back it up before editing; never commit it.
- **No backups**: the nightly `pg_dump` timer was removed on 2026-11-14 (operator
  decision, issue #96 closed as not planned). The one dump it left in
  `~/nocknock/backups` on chudmax is untouched. Do not reinstall backup tooling.
- **Privileges**: `sudo` on chudmax needs the operator's password. Ask them to run it.
- **Verify after every deploy**: `/health` is `ok` with `last_error: null`; the snapshot
  version and spot look right; `NOCKNOCK_API_URL=http://chudmax:8081 make test-mcp`.
- **Playtests on this host** may use throwaway accumulation plans, but label them
  plainly, remove their ledger rows afterwards, and restore the operator's config.
- **Do not** leave it running an unmerged branch at the end of a session without saying
  so in the session log.
- **Opt-in TLS proxy (#89)**: `NOCKNOCK_TLS=1 deploy/podman/deploy.sh chudmax` adds the
  `nocknock-tls` quadlet (Caddy, private CA, `https://chudmax:3443`). A deploy without
  that variable never installs, restarts or removes it. Its `nocknock-tls-data` volume
  holds the CA's root key: do not delete it casually (every phone would need the new
  root) and never copy the key off the host. See `DEPLOYMENT.md` §7.
- Other hosts (`netmoom`, `metnoom`) reject the workstation's SSH key; nothing runs there.

---

## 14. Outside Contributions

The first pull request from outside arrived on 2026-11-17 (#141). The audit it prompted is
[`docs/kb/ci-security-audit-2026-11-17.md`](docs/kb/ci-security-audit-2026-11-17.md); read
it before touching an outside pull request.

- **Every outside pull request waits for approval before CI runs, every time** (repository
  setting `all_external_contributors`). Approving the run, commenting on the pull request
  and merging it are the operator's decisions: an agent does none of them without the
  operator's word for that pull request, and an agent's read does not count as a review.
- **Read before running.** Read the whole diff before the CI run is approved and again
  before merging. Never run a fork's code on the workstation or on chudmax before reading
  it. Read every changed line of `Makefile`, `deploy/`, `.github/`, lockfiles, `build.rs`
  and scripts; a lockfile change needs a stated reason.
- **Verify, do not trust.** A pull request's description is a claim. Reproduce the defect
  and test the fix.
- **Be kind and curious.** The project is AI-forward and does not reject a contribution for
  being automated. Say what the evidence shows about who sent it, and ask how they found
  the project.
