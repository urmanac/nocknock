# An exit is allowed, and not planned

*Lore entry, 2026-12-06. A draft. It records a possibility the operator raised that day,
in their own words where possible; the measurements and the correction were written up by
Claude. It is not a decision and it is not a plan. It is one person's position about one
wallet. It is not tax advice and not a recommendation to sell, to hold or to buy: what is
owed, and how a sale is treated, is for the operator and their accountant.*

---

## What was said

> "I would like to incorporate a new possibility that I never considered before, you know
> this project has the whole "always be holding at least 100k nock" invariant - well, what
> if we sold it all? We would be able to clarify the current cost basis without any
> problem, if we sold the entire stack for a specific value and recorded the number."
> — the operator

> "That's allowed (by law, if not by our plan) but I want us to open the possibility into
> the record that we might do that [...] I don't really want to take a loss, but right now
> we are at the bottom, and it could go lower. So a re-entry would be possible."
> — the operator

> "I don't think I will sell, but it would solve our cost basis calculation if I did."
> — the operator

## What this note is

- **A possibility, on the record.** Selling the whole stack is something the operator may
  do. Nothing here says it will happen, and nothing here argues for it or against it.
- **Not a decision and not a plan.** The operator's words are "I don't think I will sell".
  No date, no price and no size is set.
- **Permitted.** The operator's words are "allowed (by law, if not by our plan)". The plan
  still says to hold at least 100,000 NOCK. The operator has not changed it.
- **The floor is a setting and an alarm, not a prohibition.** The 100,000 is the
  operator's own number (`operator_profile.treasury_floor_nock`). Below it NockNock raises
  its loudest directive and sends a push. It stops nothing: NockNock signs nothing and
  holds no key. Since v0.5.1 the software reads the floor as one operator's optional
  number: 0 means no floor rule. The example config called it a "hard floor invariant";
  it now says "the operator's floor (a setting)".
  [Four pillars, and no hurry](2026-11-14-four-pillars-no-hurry.md) called it "the line we
  defend". That stands as that day's position. The line is the operator's to keep or to
  move.
- **A re-entry would be possible.** The operator said so. It has happened before: "We came
  to NockNock already holding NOCK, liquidated, and came back in."
  ([Four pillars](2026-11-14-four-pillars-no-hurry.md))

## How each claim below is known

| Label | Means |
|---|---|
| **measured** | Read by the NockNock worker and stored in its snapshot, at the stated time. |
| **read** | A read-only contract call made during this session on a public Base node, at the stated block. Not a worker figure. |
| **operator-entered** | A number the operator typed into `config.yaml`. NockNock did not read or check it. |
| **reported** | Said by the operator. Not checked. |
| **not known** | Nobody has measured it. |

"We are at the bottom" and "it could go lower" are **reported**: the operator's view.
NockNock makes no forecast. Whether this is a bottom is **not known**.

## Where the stack stood on 2026-12-06

All **measured**, from the worker's snapshot generated 2026-12-06 13:18:26 UTC (snapshot
spec 2.12.0), unless the row says otherwise.

| | |
|---|---|
| Total NOCK | 196,183 |
| In the wallet | 187,264.2333 NOCK |
| In three staked WETH/NOCK bets | 8,918.82 NOCK (1,365.26 + 3,893.36 + 3,660.20) |
| The operator's floor | 100,000 NOCK, so 96,183 above it |
| USDC/NOCK ranges | Every one empty: the price-source range, the Aero basic pool and all four ladder NFTs hold no liquidity |
| Wallet USDC | $1,115.03 against the $950.00 reserve, $165.03 above it |
| Spot | $0.009432 per NOCK |
| All NOCK at spot | $1,850.49, before any fee or price impact |
| Cost on record | $1,525.05 for 90,086.79 NOCK as of 2026-11-21 02:30 UTC (**operator-entered**, wallet only, pools excluded) |

The bets are staked in a gauge. Their NOCK cannot be swapped until each bet is unstaked
and withdrawn in the Aero app. One swap can sell what is in the wallet.

## The correction

The operator's premise is that selling everything "would solve our cost basis
calculation". Part of that holds and part does not. The operator's own sentence already
carries the condition: "assuming we had fixed all of the latent "here's how cost basis
accrues over time when working with LPs and income!"".

**What a full sale gives.**

- Exact proceeds. The receipts say what came in.
- A clean basis going forward. With zero NOCK there is zero cost, and nothing left to
  allocate between sold units and held units. A re-entry would start from its own
  receipts.

**What a full sale does not give.**

- It does not recover what the stack cost. The recorded cost covers 90,086.79 of the
  196,183 NOCK held ($1,525.05, **operator-entered**). The other 106,096 NOCK has no cost
  on record: it came from LP ranges, ladder rungs and bets that NockNock does not book
  (the README lists these flaws).
- So "proceeds minus the recorded basis" is not a result. On the 2026-12-06 figures it
  would print $1,850.49 − $1,525.05, a gain of roughly $325. That gain is false. The
  covered part alone is under its cost: 90,086.79 NOCK were worth $849.74 at spot against
  the $1,525.05 entered for them, $675.31 less (**measured** value, **operator-entered**
  cost).
- The historical cost stays as unknown after a sale as it is today, unless the latent LP
  accounting is fixed first.

A sale answers "what did I get". It does not answer "what did it cost". Only fixing the
accounting answers that.

## What an exit would collide with in the software today

Open work. None of it is built. Read from the code on 2026-12-06; the combinations were
not run.

- **The floor alarm fires.** With the floor still set, selling more than 96,183 NOCK (the
  2026-12-06 margin) takes the total below 100,000. The directive becomes "DEFENSIVE LOCK
  (Floor Recovery)", at the top of the page, with a push and a red BREACHED tag. Its text
  speaks of a deficit and a recovery. It has no way to know an exit was deliberate.
- **Deleting the floor key does not remove the floor.** `config.yaml.example` is loaded
  as the base layer and carries the operator's 100,000. Only an explicit 0 means no floor
  rule.
- **A sale has no place to be written.** There is no ledger entry for a sale, no verifier
  and no realized figure. Both record endpoints refuse a sell transaction. Fill detection
  reads only NOCK coming in. The tax export reads fee harvests only.
- **"Sold everything, the basis restarts at zero" cannot be represented.** A
  `cost_basis.opening` of zero is a configuration error. The plan-buys layer has no
  cutoff: the five November buys ($100.00 for 7,717.65 NOCK) would stay in its average
  after a re-entry.
- **The whole-stack line would keep printing.** Left as it is, the opening basis would
  still show an average and an "unrealized" difference for NOCK no longer held.
- **The rebuild bias would keep asking.** Empty NOCK ranges still read as under target.
- **A re-entry needs a new plan.** Buys are recorded only against a configured plan, and
  a buy before the plan's start is refused.

## Where the wallet sits among holders

> "We are not even on the top 400 nock holders, I think I looked at the addresses holding
> nock and we were on something like the second to last page in terms of size - it's
> unlikely that anything we do will move the entire market. Though it is good to be aware
> of our instantaneous position on that list when considering the potential consequences
> and re-entry possibility of any movement."
> — the operator

- "Not in the top 400" and "the second to last page" are **reported**. They were not
  verified.
- The rank is **not known**. No holder-list source that works without a key answered on
  2026-12-06.
- The only bound established that day: the wallet's rank is between 51 and about 4,132 of
  about 10,718 holder addresses. It is a bound, not an estimate. The lower end comes from
  an unofficial and stale list of the 50 largest addresses (the 50th held about 6.51M
  NOCK). The upper end is arithmetic on the supply outside those 50. The address count is
  GeckoTerminal's, as of 2026-12-06 13:29 UTC.
- The bound counts wallet NOCK only. Pools and bridges are holders on such a list too,
  and NOCK inside a pool or a gauge is held by that contract, not by the wallet.
- Share of supply (**read**, block 66,869,172, 2026-12-06): the wallet's 187,264.2333 NOCK
  is 0.01172% of the 1,597,440,086.03 NOCK on Base.
- No rank is modelled here, and NockNock shows none.

## Market depth, as read that day

Session **reads**, not worker figures. Pool balances move with every block.

- The large Aerodrome USDC/NOCK volatile pool (`0x85f1aa3a…d626`) held about 33.40M NOCK
  and 320,758 USDC, read at one block (about 66,869,172) on 2026-12-06, an estimate as of
  then.
- About 187,000 NOCK quoted about 1,790.53 USDC from that pool against about 1,689.33
  USDC on the Uniswap v4 USDC/NOCK 3% pool, both read at one block (66,871,162) on
  2026-12-06, an estimate as of then.
- The small pools drain: the Aero basic USDC/NOCK pool answered about 451.88 USDC for
  187,000 NOCK and about 361.27 USDC for half that amount, read at the same block on
  2026-12-06, an estimate as of then.

How the large pool would be traded from an app is **not known**: the Aero app does not
list it, and the Aero app's own quoter reverts for it. The exit preview therefore reports
this pool as a place of its own ("Aerodrome v2 pool"), never under the name "Aero", and
links no swap page for it; the app.aero.xyz link sits only beside what the Aero app's
quoter answers. No conclusion about moving the market is drawn here.

## Tax

How a sale at a loss followed by a re-entry is treated for tax is for the operator's
accountant. This note does not cover it and nothing in NockNock does. The
earlier lore says only this much: "Every sale is a taxable event, and so is every
restart." ([The gas pump](2026-11-17-the-gas-pump.md))

## What happened to the ladder

The ladder did not vanish through a fault. Each NFT was emptied and is still in the
wallet. The times are **measured** as brackets between stored snapshots (UTC); the
withdrawal transactions themselves were not read.

| NFT | Rung | Deposited | Emptied between |
|---|---|---|---|
| #3244700 | near | 2026-11-21 15:30, $111.09 USDC | 2026-11-24 00:56 and 01:27 |
| #3249844 | tracked as a second cap | 2026-11-24 01:23, $111.09 USDC | 2026-11-25 17:56 and 20:56 |
| #3244699 | cap | 2026-11-21 15:29, $26.46 USDC + 86.77 NOCK | 2026-11-28 23:56 and 2026-11-29 02:56 |
| #3244701 | deep | 2026-11-21 15:30, $629.52 USDC | 2026-12-04 21:44 and 22:29 |

At 21:44 on 2026-12-04 the deep rung held $153.33 USDC and 44,910.95 NOCK. Whatever NOCK
it returned to the wallet has no cost on record.

The planner never offers a withdrawn rung again. Its text defers to ladder maintenance,
and ladder maintenance has no rule for an empty rung. On 2026-12-06 spot ($0.009432) was
also below the configured ladder bottom ($0.0100). That is a dead end. Whether to reopen
it is a separate decision, and it is not made here.

## What NockNock does and does not do about it

- It carries an **exit preview** (built on the branch `feat/exit-preview`, not released
  at the time of writing): a quiet card that says where the NOCK is, what remains against
  the floor and how much of the stack has a cost on record. On a signed-in viewer's tap
  it reads what the wallet's NOCK returns in USDC at each place, at one block, and states
  which place returns more as a fact.
- The operator asked for the card to "recommend one". NockNock's standing rule is a
  stated fact, never a recommendation. Pending the operator's word, the standing rule is
  kept ([`OPERATOR_GUIDANCE.md`](../../OPERATOR_GUIDANCE.md) section 7.6).
- It prints no gain or loss, no minimum-out, no fraction of the stack and no holder rank.
  It builds no transaction and signs nothing.
- It does not say whether to sell, when, or how much. It does not change the floor. It
  cannot record a sale yet.

## Not this

Not a decision, not a plan, not a forecast, and not an argument that anyone should sell
or hold. The operator said they might. That is all that is on the record.
