# Session 2026-12-06: an exit is put on the record as a possibility; the exit preview; a review of the calls to action

Agent: Claude (Fable 5.2), several agents in one workflow: read-only scouts first, then one
agent each for the worker, the dashboard and this record. The operator set the task. This
note was written while the code was still being written, so it records what was asked,
what was found and what was agreed between the agents. It does not record a verified
build.

## What was asked

The operator, 2026-12-06:

> "what if we sold it all? We would be able to clarify the current cost basis without any
> problem, if we sold the entire stack for a specific value and recorded the number.
> That's allowed (by law, if not by our plan) but I want us to open the possibility into
> the record that we might do that"

> "there should be an "exit" button that helps us arrange to sell all of our nock, and
> previews the slippage, and decides between at least two places where we might sell to
> recommend one - showing the price difference. I don't think I will sell, but it would
> solve our cost basis calculation if I did."

Two things, then: a record of the possibility, and a read-only preview. The record is
[`docs/lore/2026-12-06-an-exit-is-allowed-not-planned.md`](../lore/2026-12-06-an-exit-is-allowed-not-planned.md).

## What was found

Each line says how it is known.

- **The stack** (the worker's snapshot on chudmax, generated 2026-12-06 13:18:26 UTC,
  spec 2.12.0, read by GET): 196,183 NOCK in total. 187,264.2333 in the wallet. 8,918.82
  in three WETH/NOCK bets staked in a gauge. Floor 100,000, so 96,183 above it. Spot
  $0.009432. The task text said about 186,000; the snapshot is the figure used.
- **Every USDC/NOCK range was empty** (same snapshot): the price-source range, the Aero
  basic pool and all four ladder NFTs held no liquidity. The directive was REBUILD LP
  TRANCHES.
- **The reserve was not breached** (same snapshot): wallet USDC $1,115.03 against the
  $950.00 reserve, $165.03 above it. No red banner existed that day.
- **The cost on record covers under half the stack** (same snapshot; the cost itself is
  the operator's entry in `config.yaml`): $1,525.05 for 90,086.79 NOCK as of 2026-11-21
  02:30 UTC. 0 buys counted since. 0 of 4 ladders counted. The plan-buys layer: 5 buys,
  $100.00, 7,717.65 NOCK.
- **The floor is a setting in the code** (read from the code at `31cb8e0`):
  `operator_profile.treasury_floor_nock`, default 0, which means no floor rule.
  `config.yaml.example` is the base layer and carries 100,000, so leaving the key out of
  `config.yaml` keeps 100,000. Below a set floor the directive is "DEFENSIVE LOCK (Floor
  Recovery)", top tier, with a push.
- **Nothing represents a sale** (read from the code): no ledger table, no verifier, no
  realized figure. Both record endpoints refuse a sell transaction. A
  `cost_basis.opening` of zero is a configuration error. The plan-buys layer has no
  cutoff.
- **The quoters answer in the sell direction** (read-only `eth_call` on a public Base
  node, block 66,871,162, 2026-12-06): the Uniswap v4 USDC/NOCK 3% pool returned
  1,689.328469 USDC for 187,000 NOCK. The large Aerodrome USDC/NOCK volatile pool
  `0x85f1aa3a…d626` returned 1,790.534671 USDC for the same amount through its own
  `getAmountOut`. The Aero Metaquoter reverts for that pool. The Aero basic pool returned
  451.876920 USDC for 187,000 NOCK and 361.267079 for 93,500: it drains.
- **The large pool's depth** (read-only `eth_call`, about block 66,869,172, 2026-12-06):
  33,397,734.22 NOCK and 320,758.03 USDC, volatile, 0.30% fee.
- **Supply** (read-only `eth_call`, block 66,869,172): 1,597,440,086.03 NOCK on Base. The
  wallet's NOCK is 0.01172% of it.
- **Holder rank: not read.** No holder-list source that works without a key answered on
  2026-12-06 (Blockscout, Etherscan v2, Routescan, Ankr and the Basescan page all
  refused). GeckoTerminal gave a count, 10,718 addresses, and no list. The one bound:
  rank between 51 and about 4,132, wallet NOCK only. The operator's "not even on the top
  400" is the operator's report and was not verified.
- **The ladder was emptied, NFT by NFT** (stored snapshots on chudmax, read by GET; the
  times are brackets between samples, UTC): near #3244700 between 2026-11-24 00:56 and
  01:27; #3249844 between 2026-11-25 17:56 and 20:56; cap #3244699 between 2026-11-28
  23:56 and 2026-11-29 02:56; deep #3244701 between 2026-12-04 21:44 and 22:29. The NFTs
  are still in the wallet. The withdrawal transactions were not read.
- **The tests before any change** (run by a scout at `31cb8e0`): 812 worker tests (765
  worker + 47 MCP, 8 ignored) and 579 frontend tests in 53 files. The docs said 552
  frontend tests; that was stale.

## What is inferred, not measured

- **The false gain.** All NOCK at spot was $1,850.49. Less the $1,525.05 on record, that
  reads as roughly +$325. It is arithmetic on a basis that covers 90,086.79 of 196,183
  NOCK. The covered part alone was $675.31 under its cost.
- **What the page would say after a full sale** with the floor left at 100,000: DEFENSIVE
  LOCK, and text about a recovery. Read from the code path. Not run.
- **Who emptied the ladder.** The liquidity went to zero while the NFTs stayed in the
  wallet, and #3249844 was minted about three minutes before #3244700 read empty, with the same
  $111.09. That fits the operator moving and then pulling rungs by hand.

## The calls-to-action review

Every call to action in the snapshot of 2026-12-06 13:18 UTC. There were 15 events and
none was at the top of the page.

| Call to action, as it read | Tier | Judgement |
|---|---|---|
| Directive: "REBUILD LP TRANCHES (No Net Cash Change)" | quiet | In order on the dashboard. **Missing** on the phone: its plan panel is not given the rebuild steps, so the deposit links are dashboard-only. |
| Found on-chain: "13 positions tracked from the chain" | quiet | **Redundant**: nothing to decide. The 13 are 4 emptied ladder NFTs, 6 burned bets and 3 live bets, and the 4 rungs are listed again here. |
| Ladder: "Ladder: all 0 rungs deployed" | quiet | **Stale** wording: three rungs were withdrawn, none deployed. Behind it, **missing**: nothing ever offers a ladder again. |
| Bets: "a bet is in range. No new one is suggested." | quiet | In order. |
| Bet #6543553: in range, $38.02 | quiet | In order. |
| Bet #6556250: cashed out, $36.72 | quiet | In order. |
| Bet #6565296: cashed out, $34.52 | quiet | In order. |
| AERO rewards: "$2.03 … can be collected in the Aero app. Optional." | quiet | In order. |
| Position closed, seven times (one event each) | quiet | **Redundant**: seven events for one fact. Six are bets that one tap would untrack; one is a `config.yaml` entry. |

Not live that day, so not judged: a reserve breach, a plan buy to confirm, a ladder
maintenance event, a harvest, a floor-crossing price.

Standing surfaces that are not events:

| Surface | Judgement |
|---|---|
| RECORD A BUY BY TRANSACTION HASH, on a plan that is complete | **Stale**: the one typed input on the page, shown when no buy is expected. |
| The Aero basic USDC/NOCK position card, holding $0.00 | **Stale**: a full-range position never counts as empty, so it never folds. |
| The four emptied rungs | **Redundant**: shown in five places (the empty-positions fold, the Ladders card fold, the ladder suggestion fold, the found-on-chain fold, the shape chart at $0.00). |
| A sell-side surface | **Missing**. The exit preview is this session's answer. |
| The wallet's place among holders | **Missing**, and it stays so: no source. |

## Follow-up defects, not built here

1. **The ladder is a dead end, and three texts disagree about it.** The dashboard says
   the empty rungs are "ready to refill". Position detection says "It is not a deployed
   rung". The planner says a withdrawn rung is "not offered again" and defers to ladder
   maintenance, which has no rule for an empty rung. Spot was also below the configured
   ladder bottom. Whether a withdrawn shape may be offered again is the operator's
   decision.
2. **Seven separate `closed_position` quiet events** where one line with a count would do.
3. **The RECORD BUY typed input is still rendered on a complete plan.**
4. **The $0.00 Aero basic card never folds.**
5. **The phone's plan panel is not given `lpRebuild`**, so a REBUILD directive has no
   links there.

## What was decided, and by whom

The operator:

- A full sale is a possibility to put on the record. "I don't think I will sell."
- There is to be an exit preview that shows the price difference between at least two
  places.

The agents, in the design, each one open to the operator's correction:

- **A stated fact, not a recommendation.** The operator asked for the card to "recommend
  one". The standing rule is kept until the operator says otherwise, and
  `OPERATOR_GUIDANCE.md` section 7.6 says so in its amendment.
- **Quotes only on a signed-in viewer's tap.** Never in a cycle: v0.10.0 exists to cut
  RPC use.
- **Two amounts at most, both measurements**: the wallet's NOCK, and the NOCK above the
  floor. No fractions, no typed amount.
- **Proceeds and coverage, never a gain or loss.**
- **No minimum-out and no slippage tolerance.** "Previews the slippage" is met by the
  percent under or above a named pool's mid at the same block.
- **No holder rank.** "Not read", with the reason.
- **No swap, approval, unstake or withdrawal is built**, and none is simulated for
  sending.
- **A quiet card, always.** Never a directive, never a push.
- **Minor release 0.11.0**, snapshot spec 2.13.0, on branch `feat/exit-preview`.

After four reviews of the first build, the agents changed these points of their own
design (the operator's request is unchanged, and each is open to the operator's
correction like the rest):

- **Three places, not two.** The Aerodrome v2 pool was first reported under "Aero" with
  the app.aero.xyz link and a note. A reviewer showed that this stated a figure the Aero
  app's own quoter does not give (at block 66880123: 1,793.87 USDC for the pool against at
  most 452.04 on any route that quoter answers). The pool is now its own place with no
  swap link, and the reason is printed beside its figure.
- **The comparison prints each place's exact amount**, so the difference it states
  follows from the amounts it states.
- **One balance, one figure.** NOCK is worded rounded half up to four decimals, as the
  snapshot rounds it; the exact amount stays in "Amount to enter".
- **The NOCK above the floor is rounded down**, worked out from the wallet's NOCK and the
  positions' NOCK, so selling exactly that amount cannot leave the total a fraction under
  the floor.
- **A read that was paid for is kept.** It runs in its own task; a failed attempt does
  not replace a held read; after a failed attempt the wait is 10 seconds, not 60.
- **The age of a read is the worker's statement**, not the device clock's.
- **A wallet amount the snapshot does not state is "not known"**, never zero.
- **A staked Aero position is not linked to a page.** The only page known for one is the
  pool's deposit page.
- **Fewer requests when an endpoint fails.** Only a node's RPC error is asked again; a
  429 and a timeout are not. Quotes go out six at a time.

## What was built

On `feat/exit-preview` from `31cb8e0`, in the working tree: `derived_metrics.exit_preview`,
`POST /v1/exit/quotes/refresh`, `GET /v1/exit/quotes/latest`, the `get_exit_preview` MCP
tool, one quiet event, the dashboard and phone card, and the corrected ladder line.
CHANGELOG, Unreleased, has the detail. Nothing was committed or pushed by the agents that
wrote and then corrected it.

## Verified after this note was first written

- **The second Uniswap v4 USDC/NOCK pool** (fee 15000, tick spacing 150, no hooks; id
  `0x42e0452e…0033`): read live at blocks 66874651 and 66880123, its id recomputed from
  its key by a test, and quoted as route `uniswap-v4-direct-150`. It answered 1,684.757379
  USDC for 187,000 NOCK at block 66874651 and is Uniswap's reported route for the NOCK
  above the floor in the recorded read (`ONCHAIN_INTEGRATION.md` §17).
- **The test suites**, run after the corrections: the counts are in `AGENTS.md` §9.

## Not verified at the time of writing

- The wording on a real screen: the card was checked as markup, not in a browser.
- How the large Aerodrome pool is traded from an app. The Aero app does not list it and
  its quoter reverts for it; no front end was opened. The card links no swap page for it.
- Whether the Uniswap app would split a sale across its pools. Not observed.
- Whether the operator's own RPC provider answers the sell-direction quotes as the public
  node did.
- What the small pools answer once the operator's own in-range bet is withdrawn.
- Which commit chudmax was running. `/health` and the snapshot version match 0.10.0; no
  build id is served.
- Whether the deployed container ships `config.yaml.example` beside `config.yaml`.
- The holder rank, and the operator's "second to last page".
- Tax treatment of a sale at a loss and a re-entry. It is for the operator's accountant.
- That this record belongs in the public repository. It was written to the working tree;
  publishing it is the operator's step.

## Left for later

- A ledger entry for a sale, a realized figure, and a basis that can restart at zero.
- A floor alarm that can tell a deliberate exit from a breach.
- The five follow-up defects above.
- A holder-rank source, if the operator wants one. Each candidate needs a key.
- A SESSION_LOG.md row for this session.
