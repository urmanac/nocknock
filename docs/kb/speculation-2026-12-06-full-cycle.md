# Speculation 2026-12-06: what "fully cycle" would take

Agent: Claude (Fable 5.2), with research and checking agents. Operator present.

This note answers a question the operator asked: how many times the stack would have to
enter and leave liquidity ranges, and through how much volatility, before the cost basis
is clear and no doubt is left about earlier holdings.

The model in this note is **speculation**. The figures it starts from are measured, and
each says how. Nothing here is advice, and nothing here is tax advice. The questions the
law decides are listed at the end for the accountant.

## The short answer

The number of cycles is not a property of volatility. It depends on what "fully cycle"
means, and on a treatment that the accountant and Koinly's settings decide.

"Fully cycle" has four possible meanings:

1. **The balance touches zero.** Every NOCK is sold once. This needs no price move.
2. **Cumulative disposals reach the old lots.** Enough NOCK has been disposed of that,
   under some lot order, every unit held before a given date is gone.
3. **Every old NOCK has been deposited into a position once.** This matters only if a
   deposit counts as a disposal.
4. **Ranges have economically sold the stack.** The price has crossed NOCK-only ranges
   and the pool has converted the NOCK to USDC. Only this meaning depends on volatility.

NockNock can show the arithmetic for each. It cannot choose between them.

## What was measured

### The four ladder withdrawals (receipts read on a public Base node, 2026-12-06)

Each ladder NFT was withdrawn in one transaction. Each withdrawal's `ModifyLiquidity` log
carries the NFT id as its salt and a liquidity change exactly opposite to the deposit. A
second agent reproduced every figure below from the raw logs.

| Ladder NFT | Went in | Came out | Net |
|---|---|---|---|
| #3244700 (near) | 111.09 USDC | 111.089999 USDC, 0 NOCK | never in play |
| #3249844 (near, moved) | 111.09 USDC | 63.949106 USDC + 3,112.3584 NOCK, and a separate fee claim of 1.58805 USDC + 98.1707 NOCK | $0.014189 per NOCK with fees |
| #3244699 (cap) | 26.46 USDC + 86.7731 NOCK | 7.405067 USDC + 1,595.0084 NOCK | $0.012634 per NOCK with fees |
| #3244701 (deep) | 629.52 USDC | 29.681791 USDC + 58,946.1405 NOCK | $0.010176 per NOCK with fees |

Together the four ladders turned 664.45 USDC into 63,664.90 NOCK, which is $0.010437 per
NOCK with fees counted as NOCK received. Counting principal only, it is 61,689.05 NOCK for
666.79 USDC, $0.010809 per NOCK. The principal figure depends on the pool price at the
withdrawal block. The receipt totals do not.

NockNock counts none of this NOCK in its cost basis today. A ladder drops out of the
basis when its liquidity changes (README, "Known flaws in the cost basis").

### Where the 196,183 NOCK came from (arithmetic on the readings; the attribution is inferred)

| Part | NOCK | Share |
|---|---|---|
| Bought by ladders at a price the receipts state | 63,665 | 32.5% |
| Bought by fully read bets, paid in WETH | 4,160 | 2.1% |
| Operator-entered opening figure (2026-11-21) | 90,086.79 | 45.9% |
| In pools on 2026-11-21, outside the opening figure | 18,693 | 9.5% |
| No price in this read | 19,579 | 10.0% |

NockNock holds a cost for 90,087 of 196,183 NOCK today. Booking the four ladder receipts
would leave 42,431 NOCK (21.6%) with no recorded cost.

### Volatility and range crossings (GeckoTerminal candles for the legacy Aerodrome pool)

- Daily close-to-close volatility: 9.09% (30 days), 9.36% (60 days), 11.09% (90 days).
- The price fell 25.5% in 30 days, 61.1% in 60 days and 72.3% in 90 days.
- Full crossings of a price cell on hourly closes, 60 days, counted down / up:
  5% cells 79 / 60; 10% cells 26 / 17; 25% cells 5 / 2; 50% cells 1 / 0.
- A single rung left in one place saw far fewer. The busiest 10% cell was crossed 11
  times and the busiest 25% cell 5 times.
- The wallet's own rungs were each crossed once or not at all.

### What the wallet already did (snapshots and receipts)

- The wallet sent 100 transactions between the first ladder mint (2026-11-21 15:29 UTC)
  and 2026-12-06, about 6.7 a day. (Inferred from saved nonce readings; not re-read.)
- About 79,523 NOCK of the pre-ladder holding was moved into positions after 2026-11-21.
  The ranges sold about 2,773 NOCK of it. (Two of the four amounts come from snapshots,
  not receipts, so this is "about".)

## What the receipts already settle

Two receipts per closed position state what went in and what came out. No further
deposit and withdrawal is needed to learn those figures. Reading them costs zero wallet
transactions.

Whether a receipt figure is the cost for tax depends on the treatment the accountant
accepts.

What the receipts read so far do not settle:

- the three bets that are still staked;
- the NOCK that sat in pools when the opening figure was taken;
- the opening figure itself, and whether the first stack was bought on Base or bridged
  from Nockchain. Nothing read shows a bridge inflow, and nothing before 2026-10-24 was
  read.

## What a ladder cycle does and does not retire

The receipts show USDC leaving at a ladder mint, and NOCK plus USDC arriving at the
withdrawal. No NOCK held before left the wallet. As run so far, the USDC-only ladders
created new NOCK holdings and removed none of the old ones, however many times they are
repeated.

A range that falls and recovers while left in place leaves no NOCK in the wallet's
history at all: USDC goes out, USDC plus fees comes back. Only a withdrawal made while
the range holds NOCK shows a conversion.

Cycling fixes a known price for new holdings. It does not discover what the old holdings
cost.

## How Koinly's software treats these movements (help pages read 2026-12-06)

This describes the software, not the law.

- Koinly lists Uniswap V2, V3 and V4 as protocols it tags automatically. Aerodrome is
  not named.
- A liquidity tag is applied only when two or more assets go against a recognised LP
  token. It cannot be applied by hand.
- One-sided liquidity gets no liquidity tag and appears as an ordinary Exchange trade.
- An unrecognised protocol's movements appear as plain withdrawals and deposits. Koinly's
  tags article says of these: "Without any tags, withdrawals are considered disposals".
- The setting "Realize gains on liquidity transactions" governs only rows that carry a
  liquidity tag. On, they are calculated as trades. Off, the cost carries over to what
  comes out.
- Missing purchase history is costed at $0.

So Koinly may already record a NOCK deposit into a position as a disposal, on three
different paths. What it recorded for this wallet is unknown until the operator looks.

## The model (speculation)

Assumptions: the price follows a random walk at the measured 60-day daily volatility of
9.36%, with no drift. The no-drift assumption flatters every upward figure. The measured
60-day drift was -1.47% a day.

### Round trip of one ladder

| Ladder span | Fall needed | Recovery needed | Median time one way | Chance the fall is reached by 31 December |
|---|---|---|---|---|
| 5% | 4.8% | +5.3% | 0.7 days | 91% |
| 10% | 9.1% | +11.1% | 2.8 days | 82% |
| 25% | 20.0% | +33.3% | 20.8 days | 54% |
| 50% | 33.3% | +100% | 120.5 days | 14% |

For the 25% span, the middle half of outcomes takes 7 to 93 days one way.

### Chance of an upward touch by 31 December (25 days)

| Rise | No drift | With the drift a fair price implies (-0.44% a day) | With the measured 60-day drift |
|---|---|---|---|
| +5% | 92% | | |
| +10% | 84% | | |
| +12.8% | 80% | 75% | 62% |
| +25% | 63% | 56% | 40% |
| +50% | 39% | | |
| +100% | 14% | | |

Blank cells were not computed.

### Transactions per cycle

For a ladder of k rungs:

- 2k transactions if each rung is minted, left in place, and withdrawn once;
- 4k if each converted rung is withdrawn and placed again on the other side;
- 6k with a separate fee claim on each leg.

Measured shapes: a Uniswap v4 rung is one transaction in and one out. A staked Aerodrome
bet is one in (mint and stake) and one out (unstake, AERO claim, decrease, collect, burn).

### Cycles in a year

Taking "a range makes sense a quarter of the time" to mean a quarter of days are spent
inside the ladder's span:

| Case | Full cycles a year | Transactions a year |
|---|---|---|
| 25% span, 3 rungs, measured volatility | 14.5 | 174 |
| The same at half the volatility | 3.6 | |
| The same at 1.5 times the volatility | 32.6 | |
| One 25% rung | 4.8 | 19 |
| One 10% rung | 36 | 144 |

### Selling part of the way

In a NOCK-only range that reaches 25% above the price, the pool has sold:

- 25% of the range at +5.5%;
- 50% at +11.5%;
- 55.4% at +12.8%;
- 67.5% at +16.0%.

55.4% is the share of today's stack held before the first ladder deposit (108,693 of
196,183 NOCK). 67.5% is everything except what the ladders bought. If lots were consumed
oldest first across the wallet and the positions together, disposals of 55.4% would reach
the first ladder deposit. The lot method, and whether NOCK inside a position shares the
wallet's lots, are the accountant's.

### Fees through a range

One full crossing of a range in one direction earns the fee rate over one minus the fee
rate of what the range converted, whatever other liquidity is there: 3.093% in the v4 3%
pool. The two USDC-only rungs that converted measured 3.15% and 3.17%.

On the wallet's 187,264.23 NOCK at the 2026-12-06 spot of $0.009432 ($1,766.28), that is
$54.63 one way and $109.25 there and back. It is conditional on the price crossing the
whole range.

### Wallet transactions to each meaning

| Path | Wallet transactions |
|---|---|
| Reading the receipts of closed positions | 0 |
| One swap, plus exits of the three staked bets | 4 to 5 |
| A NOCK-only ladder of 3 rungs crossed on the way up, plus the bet exits | 15 |
| The same with 5 rungs | 23 |

These are small beside the wallet's own rate of about 6.7 transactions a day.

## What is not known

- What Koinly has recorded for this wallet. Only the operator can read it.
- The cost of NOCK held before 2026-11-21 beyond the operator-entered figure.
- The USD cost of the bets. NockNock stores no ETH/USD history.
- Whether either drift figure persists.
- The 2026 count of Koinly's "billable" transactions. The nonce count is a different
  number: Koinly excludes spam and dust and merges groups.

## Decisions that are the operator's

- Which of the four meanings of "fully cycle" is meant.
- Whether to sell, realise a loss, or re-enter, and when. NockNock states measurements
  and nothing else.
- Whether fee NOCK inside a ladder withdrawal counts in NockNock's average as NOCK
  received at no cost ($0.010437) or is set apart ($0.010809 principal only).
- Whether to keep the operator-entered opening figure or replace it with a
  reconstruction from receipts.

## Questions for the accountant

1. Is depositing NOCK, USDC or WETH into a concentrated-liquidity position a disposal of
   what was deposited, and the withdrawal an acquisition, or does the cost carry through?
   Does the answer differ for a single-sided deposit, for a position that is an NFT with
   no fungible LP token (Uniswap v4), or for a position minted to a router and staked in
   a gauge (Aerodrome)?
2. For a USDC-only range the pool converted to NOCK (ladder #3244701: 629.52 USDC in;
   29.68 USDC and 58,946.14 NOCK out), what are the acquisition date and cost of that
   NOCK?
3. If NOCK is sold at a loss before 31 December 2026 and NOCK is acquired again within 30
   days (by a swap, a plan buy, a range that buys it, or a withdrawal of a position that
   now holds NOCK), is the loss allowed? 26 U.S.C. 1091(a) names stock or securities.
   H.R. 10357 section 301 would add traded digital assets for dispositions after
   2026-09-14; its last recorded action is 2026-09-16 (ordered reported) and it is not
   law per the govinfo status file read 2026-12-06.
4. Does the economic substance doctrine bear on selling and promptly re-acquiring the
   same token?
5. Which lot-identification method governs this wallet's NOCK for 2026, and are units
   inside a position in the same wallet or account as the wallet's own units? The IRS
   FAQ's oldest-first default is stated for transactions before 2025; Rev. Proc. 2024-28
   describes the later rule as per wallet or account.
6. What cost and holding period are acceptable for NOCK held before 2026-11-21, and what
   records substantiate them? If part was bridged from Nockchain, does its original cost
   carry over?
7. How are swap fees treated when they arrive inside the same transfer as withdrawn
   principal, and is an estimate acceptable where the chain event carries no amounts? The
   same for AERO rewards paid in a withdrawal transaction.
8. Are fees accrued but unclaimed at 31 December income of 2026 or of the year claimed?
9. The bets convert WETH and NOCK into each other inside the range. Is the disposal at
   deposit, at each conversion, or at withdrawal, and at what value?
10. Is staking a position in a gauge, and unstaking it, a non-event?
11. Does selling through a range, gradually and at many prices, need different records
    from a single swap?
12. Is a per-transaction listing from NockNock (transaction hash, what the receipt shows,
    value at the block) acceptable support for corrections to Koinly's imported rows?

## Sources

- Receipts and pool state: `https://base-rpc.publicnode.com`, read 2026-12-06.
- Candles: GeckoTerminal OHLCV for the legacy Aerodrome USDC/NOCK pool and the v4 3% pool.
- Koinly help centre articles 9489976, 9789363, 9489978, 9490054, 9489986, 9490023,
  9856841, 9489958, 9490043, read in a browser 2026-12-06.
- 26 U.S.C. 1091 (Cornell LII); H.R. 10357 introduced text and bill status (govinfo);
  JCX-50-26; IRS digital asset FAQ; Rev. Proc. 2024-28.
