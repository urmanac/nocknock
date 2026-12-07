# Plan: v0.11

Drafted 2026-12-06 by Claude (Fable 5.2) from the day's research runs. A draft for the
operator to cut, reorder or reject. Nothing here is built unless it says so.

Tracked on milestone v0.11.0: #186 (Form 8949 cross-check), #187 (ladder dead end), #188
(position records), #189 (sale record), #190 (exit preview), #191 (deposit buttons), #192
(push), #193 (dashboard defects), #194 (selling over time), and #170, #146, #56, #53.

## What 0.11 inherits

- **From the v0.10.0 milestone, not shipped in 0.10.0 (released 2026-12-06):** AERO/ETH ladders (#170),
  wallet-signed deposit buttons, phone notifications, and the rest of #146.
- **New on 2026-12-06:** the exit preview (built on `feat/exit-preview`), the sale and
  withdrawal record, and the Koinly reconciliation (#56, #53). Koinly was never on the
  0.10 milestone. It is an addition, not a slip.

## Rules every item keeps

- The scheduled cycle makes no new chain read. Anything that reads receipts or logs runs
  on demand, for a signed-in viewer, on the operator's configured node.
- Statements of fact only. No text suggests selling, withdrawing, cycling or claiming.
- No lot selection, no realised gain or loss, no wash-sale or holding-period logic, and
  no writing to Koinly.
- Tests use real receipts at a named block.
- Migrations are forward-only and sort after `20261205000014`.

## A. Exit preview (built, not merged)

A read-only card: what the wallet's NOCK returns in USDC on each venue right now, the
difference between venues as a stated fact, what is locked in positions, and what a full
sale does to the floor setting. Quotes are fetched on a tap, never by the cycle. No
minimum-out, no signing, no fractions, no profit or loss.

Open points:

- The large Aerodrome pool is its own place, "Aerodrome v2 pool", with no link. The
  standard Aerodrome router quotes the same as the pool (2026-12-06), but how the Aero app
  routes was not observed.
- The quiet ladder line "all 0 rungs deployed" is reworded in the same branch.

## B. Sale and withdrawal record

1. **Ladder result at withdrawal.** A withdrawn ladder's net buy comes from its two
   receipts, in place of dropping the ladder when its liquidity changes
   (`ladder_track.rs:783-791`). Expected on today's data: 63,664.90 NOCK for 664.45 USDC
   with fees; 61,689.05 NOCK for 666.79 USDC principal only. Both are shown until the
   operator picks which the average uses.
2. **Bets stay in WETH.** Net NOCK for net WETH per closed bet, top-ups replayed. The USD
   column is blank with the reason named unless an ETH/USD price for that block is
   stored.
3. **Sale rows.** A receipt verifier for NOCK-to-USDC swaps, mirroring the buy verifier
   (`fill_verify.rs:91-124`). Both record endpoints refuse a sell hash today. A sale row
   prints proceeds and the coverage line only.
4. **Coverage beside every average**, in three named parts: bought at a price a receipt
   states, operator-entered opening figure, no cost recorded. Snapshot, MCP text and
   dashboard together.

## C. Transaction history and Koinly reconciliation (#56)

0. **Before any code:** the operator reads six things off their own Koinly account and
   records them in a KB note. They are the cost-basis method and tracking mode; whether
   "Realize gains on liquidity transactions" is on; how one ladder mint, one ladder
   withdrawal, one fee claim, one bet mint, one bet exit and one AERO claim appear today;
   whether NOCK has a price; any "missing purchase history" notice for NOCK; and the
   billable count. Koinly's help pages say untagged withdrawals are treated as disposals
   at market price, so Koinly may already show the old holdings as closed, or at $0 cost.
1. **Wording, no chain reads:** describe `GET /v1/tax/export` as the harvest ledger
   listing, state that it is not for import into a wallet Koinly already syncs, drop the
   words "(non-taxable)" at `ledger.rs:921-922`, add `?year=`. The CSV is not conformed
   to Koinly's template unless the operator reverses the 2026-10-13 decision (#55).
2. **One table**, `wallet_transactions`, keyed by transaction hash, with the legs as
   JSON, plus a small backfill cursor. Rebuildable from the chain.
3. **Backfill on demand:** `POST /v1/history/backfill` behind the sign-in gate, one
   bounded batch a call; `GET /v1/history/status` says how far it has read and where the
   node refused. Size: at most 331 wallet-sent transactions for the NOCK era, about
   20,000 Alchemy compute units worst case (inferred from nonce readings).
4. **A pure classifier over stored receipts.** Classes come from events, never from the
   counterparty. A transaction with several things in it is expressed as legs. Unknown
   carries a reason, never a guess.
5. **Position cycles derived from the table:** what went in and what came out per
   position, closed when the liquidity changes sum to zero. First golden test: ladder
   #3244701, 629.52 USDC in; 29.681791 USDC and 58,946.140462 NOCK out.
6. **Reconciliation report:** `GET /v1/tax/reconciliation`, one row per transaction
   hash, with one sentence saying what the receipt shows. It is a checklist to hold
   beside Koinly's list, not an import file. No Koinly tag column unless the operator
   writes the mapping in config.
7. **Unrecorded income list:** every fee or reward claim with no harvest row, each with a
   RECORD tap. The harvest ledger stops at 2026-11-25 and holds one AERO row, while six
   bets have been exited.

## D. Transaction budget and year end (#53)

Operator-reported on 2026-12-06 (read off Koinly, not checked here): 1,767 billable
transactions, so the 2026 plan is Trader (up to 3,000, $199). The aim for 2027 is Hodler
(up to 1,000, $99). That is 2.7 transactions a day across every wallet in the account.
The NockNock wallet alone sent about 6.7 a day from 2026-11-21 to 2026-12-06 and about
4.0 a day from 2026-10-24 (inferred from saved nonce readings).

Koinly's pricing article (read 2026-12-06) adds an account-wide rule: all plans combined
must cover all transactions, with a free margin of 1,000 for earlier years.

Koinly documents no public API. Its feature request for one has been open since
2021-12-21 with no staff answer (read 2026-12-06). Koinly sells automatic syncing as the
"Daily sync" add-on. NockNock therefore counts its own wallet's transactions and never
reads or drives Koinly.

- Expose the wallet's sent-transaction count that the quiet check already reads. Label it
  "transactions sent by this wallet on Base", not Koinly's billable count.
- Two operator-entered numbers with no defaults: the plan limit and Koinly's own billable
  figure.
- Every preview that implies signing states how many transactions it is.
- `operator_profile.min_harvest_usd` replaces the literal 5.00 at `advice.rs:520`.
- A year-end panel of measurements: days to 31 December, fees not yet claimed, unclaimed
  AERO, claims not yet recorded, coverage, and the fixed list of the accountant's
  questions. No directive.

## E. Selling over time and through ranges (previews only)

- **Distribution plan:** the mirror of the DCA-in plan. Scheduled sale sizes, each
  confirmed by a sale receipt. Measured context (2026-12-06): for the whole wallet in the
  large Aerodrome pool the fee is about $5.43 and the price impact about $10.06, so
  pacing can save at most the impact. What pacing changes is the price each part meets.
- **NOCK-only range above the price:** a preview beside `/v1/simulate/ladder` showing
  NOCK sold and average price at full and partial crossing, the fee, the transaction
  count, and how often cells of that width were crossed in the stored history. Ranges
  are possible only in the two Uniswap v4 pools. Model output is labelled as a model.
- **Pools disagree:** not planned. The 2026-12-06 measurement
  (`docs/kb/explainer-cross-pool-spreads.md`) found the main pair past its fee band in 0 of
  105 same-block reads over 30 days. Large gaps were closed inside one block by contracts,
  and replays with a human's delay turned positive readings negative.

## F. Defects found on 2026-12-06, not yet fixed

- The ladder is a dead end once every rung is withdrawn: the planner will not offer
  withdrawn rungs again, and three texts describe the state differently.
- Seven separate closed-position quiet events where one line would do.
- RECORD BUY takes typed input on a plan that is complete.
- The $0.00 Aerodrome basic card never folds.
- The phone plan panel lacks the bet rebuild line.

The last four are issue #193, fixed after 0.11.0 (CHANGELOG, Unreleased). The first is #187.

## Left out of 0.11 by name

Lot selection of any kind; realised gain or loss; wash-sale or holding-period logic;
writing to Koinly; importing any NockNock file into the synced wallet; any log scan
inside the cycle; Nockchain L1 reads; pricing tokens other than NOCK, USDC, WETH/ETH and
AERO; a holder-rank estimate; any agent that holds a signing key.

## Decisions that are the operator's

- Whether the Koinly work is 0.11.0 with the exit preview, or follows as 0.11.x, and
  where #170, deposit buttons and notifications sit in the order.
- Confirm or reverse the #55 decision that no NockNock CSV is imported into Koinly.
- Whether the backfill may use the Alchemy plan, and its scope (NOCK era or the wallet's
  whole life, 1,320 transactions).
- Fee NOCK inside a ladder withdrawal: counted in the average, or set apart.
- Bets: USD left blank, or one historical ETH/USD read per bet event on demand.
- The opening figure: keep the entered one, or replace it with a reconstruction.
- What an unset `min_harvest_usd` means.
- The floor setting after an exit, and whether the exit preview's venue line may say
  "returns more" as it does now.
