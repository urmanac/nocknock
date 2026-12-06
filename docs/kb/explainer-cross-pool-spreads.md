# When NOCK pools disagree: how price gaps form and who closes them

*Knowledge-base note, 2026-12-06. A draft. The operator asked the question; Claude read the
chain and the documentation and wrote this up. It explains measurements: one block in
detail, 30 days of same-block reads, and 83 days of last-trade prices. It is not advice to
trade, and nothing in it is a result. No trade was made for it.*

---

## What was asked

> "We probably will not get anyone to take our bait, at 3% fees on Uniswap, when the fees
> on Aerodrome are much lower [...] this suggests there also could be arbitrage
> opportunities we're measuring but not observing."
> — the operator, 2026-12-06

> "these opportunities are probably rare and not worth very much, right? But once in a
> while they could be bigger than the income from LP fees"
> — the operator

> "Let's lay it out and show with docs how such opportunities could form, with concrete
> examples."
> — the operator

## The short version

- The NOCK pools showed different prices on 2026-12-06. The largest difference between two
  USDC pools was 2.87% at block 66,889,668 (14:45:09 UTC).
- That difference was the difference between the two pools' fees. A buyer got the same
  price in the three USDC pools quoted at that block, to within 0.02%.
- A round trip between two pools pays both fees. The best one measured at that block
  returned $0.9938 for each $1.00, before gas.
- A gap has to be wider than both fees together before closing it pays. For the 3% pool
  and the large Aero pool that width was 3.51%.
- One large trade in one pool can open a wider gap. Arithmetic on that block's pools: a
  single $2,000 buy in the large Aero pool would have left about $0.81 for a closing
  round trip to gross, and a single $5,000 buy about $13. That is before gas, and only
  for whoever got there first.
- When a gap is wider than that, the documentation says who is placed to close it:
  programs that react to a block within about 80 milliseconds, with both trades in one
  transaction. A person with a wallet app needs two transactions and a few minutes.
- Those programs do trade the NOCK pools. Around seven large trades, contracts made 41
  round trips between two NOCK pools. The first one landed in the same block as the large
  trade in five of the seven cases.
- The gap also states, at a block, which pool returned more for a given trade. Section 6.

## The answer to the question, from the measurements

Three things were asked. Each answer below is a count or a quote at a stated block. All
**verified** unless marked [S4][S5][S6][S7].

**How often did a gap exceed the band?**

- **Uniswap v4 3% against the large Aero pool, both read at one block:** never. 0 of 60
  blocks spaced 12 hours apart over 30 days. 0 of 105 same-block reads in all, 37 of them
  taken around two fast-moving days. The widest was 3.12%, against a band of 3.51%.
- **The same pair in hourly last-trade prices,** 2,001 hours from 2026-09-14: 5 hours
  (0.25%) past the band, each one hour long. Only one of the five is recent enough to read
  at a block. At the block that ended that hour the gap was 3.50%: inside.
- **The same pair in one-minute last-trade prices,** 3,335 minutes from 2026-12-04 to
  12-06: 5 minutes past the band, in three episodes of 1, 1 and 3 minutes. Read at a
  block, two of the three were inside the band. The third was 3.52%: past it by 0.01 of a
  percentage point.
- **The three larger pools priced in ETH** (Uniswap v3 1%, CL200, v4 2%): past their
  bands in 0 of 60 uniform reads. During a fast ETH move on 2026-12-04 they were past
  their bands in 9, 13 and 12 of 22 reads, with the direction flipping from one minute to
  the next.
- **The two smallest pools** (Aero small, $613 to $1,960 of USDC; Hydrex, about $224 in
  all): past their 0.60% and 0.40% bands in 4 and 22 of the 60 uniform reads.
- **Inside a single block, right behind a large trade:** in all seven large trades
  examined.

**What did it net at a size a person can trade?**

- **Calm blocks:** every one of 1,248 quoted round trips lost. The best at $50 lost $0.32
  to $0.83. Between the v4 3% pool and the large Aero pool, $200 lost $1.51 to $7.22.
- **The best reading at any block boundary** in 37 sampled blocks: +$4.76 on $200 before
  gas of $0.18, at block 66,171,821 (2026-12-04 22:52:19 UTC). 10 of 3,792 quoted round
  trips were above zero, all at $50 or $200, from +$0.02 to +$4.76, all in four blocks at
  or beside a large trade. None was above zero at $1,000 or $5,000.
- **At $10 and $25,** quoted at five such blocks only: 41 of 360 above zero, the largest
  +$1.23 on $25.
- **The candle episodes past the band for the main pair,** quoted at their blocks: −$0.02
  to −$0.16 on $50 and −$0.28 to −$0.98 on $200.
- **The large ones:** +$802.67, +$147.17, +$724.10 and +$119.24 gross, all on 2026-11-19,
  on sizes of $2,806 to $10,204. Each was made by a contract inside the same block as the
  trade that opened the gap.

**Could a person signing by hand have had it?**

Not as a taking of the gap that was read, in any case measured here.

- The gaps worth hundreds of dollars opened and closed inside one 200 ms block. At the end
  of that block the best $50 round trip was −$0.04.
- The gaps that showed at a block boundary were traded by a contract 0 to 2 blocks later
  (0 to 0.4 seconds). The longest-lived one seen lasted 7 blocks (1.4 seconds), for about
  $0.20.
- Five readings above zero were quoted again with the first leg 30 seconds after the
  reading and the second leg 60 seconds after the first. Three ended below zero: +$4.76
  became −$10.66, +$1.23 became −$1.17, +$0.57 became −$0.82.
- The fourth, read at +$1.37 on $50, became −$0.92 with both legs 30 seconds later and
  +$0.33 with the second leg 60 seconds after that. Its sign followed ETH's price between
  the two legs, not the gap that was read.
- The fifth is the one gap seen past its band for minutes: four reads across six minutes
  in the Uniswap v4 ETH 2% pool, which held about $644 in all. Quoted at three blocks it
  was +$0.01, −$0.002 and +$0.08 on $10, and below zero at $25. Re-quoted with the legs
  apart it was +$0.03 to +$0.05 on $10. Gas for two swaps in that hour was $0.18 to
  $0.21.

The 30 and 60 seconds are assumptions. Nobody timed a person. The re-quotes are quoter
answers at later blocks, not trades. Nothing in this note was traded.

**Against LP fee income.** The operator's own fee income over the period was not measured
here, so that half of the comparison is missing. What was measured runs the other way:
the two largest round trips on 2026-11-19 each paid about $295 and $306 in fee to
whoever had liquidity in range in the v4 3% pool. Section 4.

## How each claim below is known

| Label | Means |
|---|---|
| **verified** | A read-only contract call made in this session on a public Base node, at the stated block; or a sentence read on the cited page on 2026-12-06. The command or the page is in "Sources" at the end. |
| **inferred** | Arithmetic or reasoning from verified figures. Nobody measured the thing itself. |
| **not known** | Nobody has measured it. |

Every price below is a reading at one block. The pools have moved since.

---

## 1. Why two pools show different prices, and stay that way

### Each pool charges its own fee

A pool has no order book. It has a formula and a fee. The fee comes off what the trader
pays in, before the formula runs. So the price a trader gets is never the pool's own
"mid" price. A buyer pays more than the mid. A seller gets less.

The NOCK pools on Base, as read at blocks 66,889,473 and 66,889,668 (2026-12-06, 14:44 to
14:45 UTC). All **verified** [S1][S2].

| Pool | Pair | Pool's fee | What the trader pays | A $1 buy cost over the mid |
|---|---|---|---|---|
| Aero volatile, large (`0x85f1…d626`) | USDC/NOCK | 0.30% | 0.30% | 0.301% |
| Aero basic volatile, small (`0x770f…9e0a`) | USDC/NOCK | 0.30% | 0.30% | not quoted |
| Uniswap v4, 1.5% (`0x42e0…0033`) | USDC/NOCK | 1.50% | 1.60% | 1.627% |
| Uniswap v4, 3% (`0x064a…6b13`) | USDC/NOCK | 3.00% | 3.10% | 3.197% |
| Aero concentrated CL200 (`0x9572…0874`) | WETH/NOCK | 0.97% at this block | 0.97% | not quoted |
| Uniswap v3, 1% (`0x71a4…ad9a`) | WETH/NOCK | 1.00% | 1.00% | not quoted |
| Uniswap v4, 2% (`0xd316…71a8`) | ETH/NOCK | 2.00% | 2.10% | not quoted |

Three things in that table are easy to miss.

- **The Uniswap v4 pools charge 0.10% more than their name.** Each v4 NOCK pool carried a
  protocol fee of 1,000 millionths in each direction at block 66,889,668. Uniswap's
  documentation says that in v4 the protocol fee is added on top of what the trader pays,
  where in v2 and v3 it comes out of the pool's fee [D5]. The quotes agree: a $1 buy in
  the "3%" pool cost 3.197% over the pool's mid. **Verified.**
- **A fee of 3.10% costs a buyer 3.20%.** The fee comes off the input, so the price paid
  is the mid divided by (1 − fee). **Verified** by the same quotes.
- **The CL200 pool's fee can change.** NockNock's own code reads it with each quote for
  that reason (`route_quotes.rs`, `HopFee::AeroConcentrated`). 0.97% is that block's
  reading.

### The prices at one block

Mid prices at block 66,889,668, 2026-12-06 14:45:09 UTC. ETH was $1,433.55 in the Uniswap
v3 WETH/USDC 0.05% pool at that block. All **verified** [S2].

| Pool | Mid, USD per NOCK | Against the large Aero pool |
|---|---|---|
| Aero volatile, large | 0.01019677 | — |
| Aero CL200 (WETH) | 0.01014678 | 0.49% lower |
| Uniswap v3 1% (WETH) | 0.01012679 | 0.69% lower |
| Uniswap v4 1.5% | 0.01006515 | 1.29% lower |
| Uniswap v4 2% (ETH) | 0.00995647 | 2.36% lower |
| Uniswap v4 3% | 0.00991245 | 2.79% lower |

Read the other way, the large Aero pool's mid was 2.87% above the v4 3% pool's mid.

Now the prices a trader actually got, same block. **Verified** [S2].

| Pool | Buy: USD per NOCK, $1 in | Sell: USD per NOCK, about 98 NOCK in |
|---|---|---|
| Aero volatile, large | 0.0102275 | 0.0101661 |
| Uniswap v4 1.5% | 0.0102289 | 0.0099040 |
| Uniswap v4 3% | 0.0102293 | 0.0096054 |

The three buy prices agree to within 0.02%. The mids differ by up to 2.87%. Both are true
at once. The dearer the pool's fee, the lower its mid sat, by just enough that a buyer
paid the same everywhere.

The sell prices do not agree. A seller got 5.8% more per NOCK in the large Aero pool than
in the v4 3% pool, and about 2.6% more than in the v4 1.5% pool.

### Two edges, not one

There are two different widths, and the gap sat exactly on the first.

**The one-trade edge.** Somebody who is buying anyway uses whichever pool gives more NOCK.
A high-fee pool gets that buyer only when its mid is lower than the cheap pool's mid by
about the difference of the two fees. At that point the buyer is indifferent, and the
high-fee pool's price stops being pulled.

- Exactly: gap = (1 − small fee) ÷ (1 − large fee) − 1.
- v4 3% against Aero large: (1 − 0.0030) ÷ (1 − 0.03097) − 1 = **2.886%**. Measured gap:
  2.868%.
- v4 1.5% against Aero large: **1.320%**. Measured gap: 1.308%.
- v4 3% against v4 1.5%: **1.546%**. Measured gap: 1.541%.

All three measured gaps were within 0.02 percentage points of their one-trade edge. The
arithmetic is **inferred**; the gaps and fees it uses are **verified**. NOCK had risen
about 5% in the 70 minutes before (the v4 3% mid was $0.00945088 at block 66,868,840,
13:35:43 UTC, read by an earlier scout; $0.00991245 at 14:45:09). After a run of buying,
high-fee pools end up at the bottom of their band. After a run of selling they would end
up at the top, with sell prices agreeing and buy prices apart. The second half of that
sentence is **inferred**; it was not observed.

**The round-trip edge.** Somebody who is *not* buying anyway, and wants to buy in one pool
and sell in the other, pays both fees. That only pays when the gap is wider than both
fees together.

- Exactly: gap must exceed 1 ÷ ((1 − fee A) × (1 − fee B)) − 1, plus the price impact of
  both trades.
- Roughly: the sum of the two fees.

| Pair | Round-trip band | Gap at block 66,889,668 | Inside the band? |
|---|---|---|---|
| Uniswap v4 3% and Aero large | 3.51% | 2.87% | yes |
| Uniswap v4 1.5% and Aero large | 1.93% | 1.31% | yes |
| Uniswap v4 3% and Uniswap v4 1.5% | 4.87% | 1.54% | yes |
| Aero large and Aero small | 0.60% | not read at that block (0.14% at block 66,889,473) | yes |
| Aero large and Aero CL200, through WETH/USDC 0.05% | 1.33% | 0.49% | yes |
| Aero large and Uniswap v3 1%, through WETH/USDC 0.05% | 1.37% | 0.69% | yes |
| Aero large and Uniswap v4 2%, through ETH/USDC | 2.51% | 2.41% | yes, by 0.10 |

Bands are **inferred** from the **verified** fees. Gaps are **verified**.

The one-trade edge is always inside the round-trip edge, because a difference of two fees
is smaller than their sum. So ordinary buying and selling leaves the pools apart by up to
the fee difference, and that is never enough for a round trip. This is the main reason
the pools "disagree" all day with no round trip across them returning more than went in.

### Which pool the others follow

The large Aero pool had the lowest fee, the most depth (section 2) and a trade in nearly
every hour (section 3). The others sat below it by their fee difference. So at this block
the large Aero pool was where the price was made, and the high-fee pools followed it at a
distance set by their fees. **Inferred** from the readings above.

### The worked example, in dollars

Block 66,889,668. Buy NOCK in the cheapest pool by mid (v4 3%), sell it in the dearest
(Aero large). Both legs quoted at the same block. **Verified** [S2].

| USDC in | NOCK from v4 3% | USDC back from Aero large | Result |
|---|---|---|---|
| $1.00 | 97.7582 | $0.993823 | −0.62% |
| $10.00 | 977.5146 | $9.937287 | −0.63% |
| $100.00 | 9,768.4608 | $99.278070 | −0.72% |
| $1,000.00 | 97,021.0660 | $983.398550 | −1.66% |

The arithmetic matches the quote. A gap of 2.868%, less 3.097%, less 0.30%:
1.02868 × 0.96903 × 0.997 = 0.99383, a loss of 0.617%. The quote said 0.618%.

The loss grows with size because each trade also moves its own pool. $1,000 moved the
average fill by 0.30% in the large Aero pool, 0.78% in the v4 3% pool and 2.66% in the v4
1.5% pool. **Verified** [S2].

Every other round trip at that block lost more. The other direction (buy Aero, sell v4
3%) returned $0.939 per $1.00. Through the v4 1.5% pool: $0.9939 one way, $0.968 the
other.

**Measured example 1: the same round trip at 14 calm blocks over 30 days.** Both legs
quoted at one block, in whichever direction lost less. Gap is the v4 mid against the large
Aero mid; minus means the v4 pool was lower. **Verified** [S4]; three rows were quoted
again for this note and matched to the last digit [S7].

| Block time (UTC) | Block | v4 3% gap | $50 | $200 | $1,000 | v4 1.5% gap | $50 |
|---|---|---|---|---|---|---|---|
| 2026-11-06 14:42 | 53,928,924 | −2.82% | −$0.33 | −$1.69 | −$16.44 | −1.32% | −$0.33 |
| 2026-11-09 02:42 | 55,008,924 | +2.89% | −$0.32 | −$1.51 | −$13.89 | +1.32% | −$0.34 |
| 2026-11-11 14:42 | 56,088,924 | −1.43% | −$1.02 | −$4.48 | −$32.37 | −0.92% | −$0.54 |
| 2026-11-14 02:42 | 57,168,924 | +0.04% | −$1.71 | −$7.22 | −$46.38 | +0.95% | −$0.52 |
| 2026-11-16 14:42 | 58,248,924 | +0.77% | −$1.35 | −$5.68 | −$36.57 | −0.76% | −$0.69 |
| 2026-11-19 02:42 | 59,328,924 | +2.28% | −$0.61 | −$2.60 | −$17.72 | +0.72% | −$0.63 |
| 2026-11-21 14:42 | 60,408,924 | −2.75% | −$0.34 | −$1.58 | −$13.37 | −1.26% | −$0.37 |
| 2026-11-24 02:42 | 61,488,924 | +2.09% | −$0.70 | −$3.00 | −$19.98 | +0.55% | −$0.72 |
| 2026-11-26 14:42 | 62,568,924 | −1.02% | −$1.21 | −$5.04 | −$30.23 | −1.17% | −$0.41 |
| 2026-11-29 02:42 | 63,648,924 | −1.41% | −$1.02 | −$4.28 | −$26.75 | −0.33% | −$0.83 |
| 2026-12-01 14:42 | 64,728,924 | +1.88% | −$0.80 | −$3.41 | −$22.35 | +0.36% | −$0.81 |
| 2026-12-04 02:42 | 65,808,924 | +1.15% | −$1.16 | −$4.92 | −$32.06 | +0.66% | −$0.69 |
| 2026-12-06 14:46 | 66,890,085 | −2.79% | −$0.33 | −$1.65 | −$16.60 | −1.29% | −$0.38 |
| 2026-12-06 14:50 | 66,891,142 | −2.79% | −$0.34 | −$1.66 | −$16.62 | −1.29% | −$0.38 |

- The gap sat near +2.9% or −2.8% in five of the fourteen. Those are the two edges of the
  one-trade width. The round trip lost least there, about $0.33 on $50, and most when the
  gap was near zero.
- None of the 1,248 round trips quoted at these fourteen blocks, across four USDC pools
  and three ETH routes, came back above its starting amount.
- The row for 14:46 in dollars: $200.00 in. Fee 3.097%, $6.19. Price impact $0.29.
  19,522.09 NOCK out. Worth $199.06 at the large Aero pool's mid. Fee 0.30%, $0.60.
  Impact $0.12. $198.35 back. −$1.65, and gas of $0.004 on top.
- A wider set of reads: 60 blocks 12 hours apart from 2026-11-07 to 12-06, all pools at
  one block each. The v4 3% gap had a median size of 1.05% and a maximum of 3.04%. No
  read was past the band for the v4 3%, v4 1.5%, Uniswap v3 1%, CL200 or v4 ETH 2% pools
  [S6].
- The 0.10% protocol fee on the v4 3% pool read the same at every block checked from
  2026-11-06 to 12-06 [S7]. Before that it could not be read: the public node keeps
  30 days.

---

## 2. How a gap wider than the band forms

Something has to move one pool and not the other. Five ways.

### One large trade in one pool

A trade moves only the pool it goes through. The large Aero pool held 330,505.37 USDC and
32,412,760 NOCK at block 66,889,668 (**verified** [S2]). In a pool of that kind, a buy
worth 1% of the USDC side moves the mid by about 2%.

Arithmetic on those reserves, starting from that block's prices (**inferred**; nothing
here was observed, and the v4 pool's liquidity is assumed not to change across the move):

| One buy in the large Aero pool | Aero mid moves | Gap over the v4 3% mid | Past the 3.51% band? | Most a closing round trip could gross |
|---|---|---|---|---|
| $500 | +0.30% | 3.18% | no | $0 |
| $1,000 | +0.60% | 3.49% | no | $0 |
| $2,000 | +1.21% | 4.11% | yes | about $0.81 |
| $5,000 | +3.04% | 5.99% | yes | about $13 |
| $10,000 | +6.12% | 9.17% | yes | about $68 |
| $20,000 | +12.43% | 15.66% | yes | about $300 |

These are upper bounds. A buyer's own router usually splits a large order across pools,
which closes part of the gap inside the buyer's own transaction. The other pools (v4 1.5%,
the WETH pools) are exits for the same gap. And "gross" is before gas and before anyone
else gets there first.

In the other direction it took far more at that block, because the v4 3% pool was sitting
at the low edge. A sale of 1,000,000 NOCK (about $9,900) into the large Aero pool would
have left the v4 3% mid 3.28% above the Aero mid, still inside the band. A sale of
2,000,000 NOCK would have left it 9.54% above. **Inferred.**

**Measured example 2: a $35,328.81 buy through one pool.** Block 59,294,350, 2026-11-19
00:47:25 UTC. **Verified** from Swap and Sync logs [S5]; the two receipts were read again
for this note [S7].

| Step | What happened |
|---|---|
| Block before | v4 3% mid $0.016288, large Aero mid $0.016508. Gap 1.4%, inside the band. |
| Transaction 20 in the block | One buy of $35,328.81 in the large Aero pool only, for 1,968,712.9 NOCK. Its mid went to $0.019391: 19.05% over the v4 3% mid. |
| Transaction 23, same block | A contract bought 563,610.8 NOCK for $9,838.93 in the v4 3% pool and sold it for $10,641.60 in the large Aero pool. Gross +$802.67. |
| What it paid | 253,357 gas at 70.0151 gwei, 0.01773882 ETH, about $31.61. That gas price is 14,003 times the base fee of the block. |
| Transaction 25, same block | Another contract, through the v4 1.5% pool: $3,056.25 in, $3,203.42 back. Gross +$147.17, fee about $27.09. |
| Same block, further down | At least six smaller round trips through the WETH pools and the small Aero pool, +$0.49 to +$18.11 gross each. |
| End of the block | Gap 3.46%. Best $50 round trip: −$0.04. |

- The v4 Swap log of transaction 23 carries a fee of 30,970 millionths, which is the
  3.097% of section 1. Of the $304.71 that swap paid in fee, about $295 went to liquidity
  in range in the v4 3% pool.
- Read at block boundaries only, this event is a 1.4% gap before and a 3.46% gap after.
  Everything between happened inside 200 milliseconds.
- Four minutes forty seconds later, at block 59,295,748, a $36,485.64 buy did the same.
  The next transaction grossed +$724.10 and paid $203.85, at 400.142 gwei: 80,028 times
  the base fee.
- Both of these buys went through the large Aero pool alone. Four of the other five large
  trades examined were split across five or six NOCK pools in one transaction. A split
  trade moves the pools together and leaves less behind: the first round trip after those
  grossed $0.11 to $0.34.
- The table above this example put a single $20,000 buy at "about $300". The measured
  $35,328.81 buy left $802.67 for the first contract and $147.17 for the second.

### ETH moves while a WETH/NOCK pool sits still

Three of the pools price NOCK in ETH, not in dollars. If nobody trades in them, their
NOCK-per-ETH price stays where it is. If ETH's dollar price moves meanwhile, their
dollar price of NOCK moves with it, with no NOCK trade at all.

The band between the large Aero pool and the CL200 pool, through a 0.05% WETH/USDC pool,
was 1.33%. At block 66,889,668 the CL200 pool sat 0.49% below. So, with no NOCK trade
anywhere, ETH rising about 1.8% or falling about 0.8% would have put that pair outside
its band. **Inferred.**

**Measured example 3: ETH fell 19% in six minutes.** 2026-12-04, 22:44 to 23:00 UTC. All
pools read at one block per row; ETH is the Uniswap v3 WETH/USDC 0.05% pool at that
block. Gaps are against the large Aero pool. **Verified** [S6]; the rows for 22:44, 22:50
and 22:52:00 were read again for this note and matched [S7].

| Time (UTC) | Block | ETH | v4 3% | Uniswap v3 1% (WETH) | CL200 (WETH) | v4 2% (ETH) |
|---|---|---|---|---|---|---|
| 22:44:00 | 66,169,325 | $1,478.01 | +0.19% | −1.20% | −1.14% | −2.03% |
| 22:49:00 | 66,170,825 | $1,314.13 | +0.71% | −2.98% | −3.45% | −4.53% |
| 22:50:00 | 66,171,125 | $1,202.31 | +1.31% | +2.06% | −2.77% | −0.47% |
| 22:52:00 | 66,171,725 | $1,362.87 | +0.82% | +4.78% | +5.56% | +8.11% |
| 22:52:19 | 66,171,820 | $1,304.00 | +0.64% | −2.94% | −2.65% | −1.53% |
| 22:53:00 | 66,172,025 | $1,338.55 | −1.56% | +2.22% | +1.71% | −1.13% |
| 22:56:00 | 66,172,925 | $1,393.04 | −1.32% | +0.37% | +0.83% | +3.14% |
| 23:00:00 | 66,174,125 | $1,404.91 | −1.34% | +1.20% | +1.66% | +4.00% |

- The v4 3% pool stayed within 1.56% of the large Aero pool across all 22 reads of that
  evening. The pools priced in ETH swung from 5.2% under to 8.1% over. No large NOCK trade
  was needed. Their bands are 1.37%, 1.33% and 2.51%.
- The direction reversed between 22:52:00 and 22:52:19, and again by 22:53:00.
- Quoted at 22:52:00, both legs at that block: $50 into the large Aero pool, the NOCK sold
  through the Uniswap v3 WETH pools, returned $51.37. $200 returned $201.74. Through
  CL200, $50 returned $50.67 [S7].
- Quoted 19 seconds later, at block 66,171,820, the same trip on $50 returned $47.58, and
  the opposite trip returned $50.50 [S4].
- That ETH's wider market moved the same way in those minutes is **inferred**. Only this
  one WETH/USDC pool was read. The base fee was about 55 times its usual level at the
  time.
- These three pools held about $5.5k, $1.9k and $644 in total on 2026-12-06 (another
  scout's reading of GeckoTerminal; not re-read).

On the 60 uniform reads, with ETH calm, none of the three was past its band.

### Liquidity is withdrawn from a pool

A thin pool moves further for each dollar traded. The in-range liquidity at block
66,889,668 behaved like a pool holding about $330,500 of USDC (Aero large), $127,400 (v4
3%) and $37,600 (v4 1.5%). **Verified** readings of liquidity [S1]; the dollar
equivalents are **inferred** and matched the quoted price impact to 0.01 percentage
points.

When somebody withdraws a position, the pool gets thinner and the same trade opens a wider
gap. The small Aero pool is the extreme case: it held 619.13 USDC and 60,805 NOCK at
block 66,889,473 (**verified** [S1]). A $10 trade moves it by about 3%.

NockNock's own positions are part of this. On 2026-12-06 13:18 UTC one of the operator's
positions was 15.9% of the CL200 pool's in-range liquidity (an earlier scout's reading of
the worker snapshot; **inferred** here, not re-read).

**Measured example 4: how deep the small Aero pool was, at three blocks.** No withdrawal
or deposit was decoded for this note, so this is depth read at blocks, not a before and
after. Across the 37 sampled blocks the small Aero pool held $613 to $1,960 of USDC and
the large one $310,140 to $456,278. **Verified** [S4].

| Block (UTC) | Small pool's USDC | Small pool's mid against the large pool's | Size that grossed the most | Gross at that size |
|---|---|---|---|---|
| 2026-11-29 17:20:29, 63,912,268 | $924 | 5.82% above | $22.50 | +$0.58 |
| 2026-12-03 14:53:42, 65,596,236 | $667 | 8.69% below | $29.00 | +$1.26 |
| 2026-12-05 17:46:06, 66,511,953 | $754 | 4.17% above | $13.00 | +$0.22 |

- The last two columns are a scan of the pool formula on that block's reserves:
  **inferred**. The quotes agree: $25 at the first block returned $25.57 and at the second
  $26.23, both legs quoted on chain at that block [S7].
- $50 at the first block returned $49.76. The pool could not absorb it.
- A gap of 8.69% between two 0.30% pools grossed $1.26 at most, because one of them held
  $667.
- A withdrawal or deposit, with liquidity and the impact of a fixed $100 trade before and
  after, was **not measured**.

### Bridge inflows sold into one pool

NOCK reaches Base over a bridge. The bridge page states a 100,000 NOCK minimum, a 0.30%
fee and a wait of 400 confirmations before the mint on Base. It describes one direction
only, from Nockchain to Base [D9]. **Verified** as what the page says; the bridge itself
was not exercised.

So new NOCK arrives on Base in lots of at least 100,000 (about $1,000 at this block's
prices). If the holder sells the lot through one pool, that is a large one-sided trade of
the kind in the first table. Whether arrivals are in fact sold, and where, is **not
known**.

**Measured example 5: none.** Mints of NOCK on Base and what the receiving addresses did
next were **not measured** for this note.

### Incentives pull liquidity from one pool to another

On Aero, a staked position earns AERO emissions and gives up its claim on the pool's swap
fees, which go to the gauge [D8]. NockNock already reports this for its own staked position ("not
LP-claimable", `OPERATOR_GUIDANCE.md` 7.8). Emissions follow votes, and the votes can
change. When a pool's emissions fall, its liquidity providers have a reason to leave,
and the pool gets thinner. **Inferred**; no change in the NOCK pools' emissions was
measured for this note.

---

## 3. Who closes a gap, and how fast, on Base

### The clock

- Base makes a block every 200 milliseconds. It changed on 2026-11-05 at 18:00 UTC, with
  the upgrade named Denim, which replaced Flashblocks with a full block every 200 ms
  [D2]. **Verified** on the page, and on the chain: 3,000 blocks before block 66,889,344
  was 600 seconds earlier, and 432,000 blocks before was exactly 86,400 seconds earlier
  [S3].
- Flashblocks no longer exist. Base stopped producing them when Denim activated [D2].
  Older write-ups that describe 2-second blocks cut into 200 ms sub-blocks describe Base
  before 2026-11-05.
- NockNock's own comment in `route_quotes.rs` already says "Base produces a block every
  200 ms". It is right as of that date.

### The order inside a block

All from Base's documentation [D1], **verified** as what the page says on 2026-12-06:

- Inside a block, transactions are ordered by priority fee.
- The builder takes a snapshot of the waiting transactions when a block starts. A
  transaction that arrives after that waits for the next block, whatever fee it pays.
- A block typically reaches a well-connected node about 120 ms after it starts building.
  That leaves about 80 ms to react and land a transaction in the very next block.
- The page says who that window is for: market makers and searchers reacting to what
  changed in the previous block.
- "Base has no public peer-to-peer mempool." Only the path a transaction is submitted
  through (the wallet, its RPC provider, the sequencer) sees it before it is in a block.

Put together: a large trade lands in block B. Nobody could see it coming. Programs that
watch the chain see block B about 120 ms later and can have a closing trade in block B+1,
200 ms after B. Among those that try, the higher priority fee goes first. **Inferred**
from the quoted rules.

### Who they are

- Programs called searchers. Each closing trade is one transaction through the searcher's
  own contract: buy in one pool, sell in the other, and undo everything if the result is
  not a profit. A transaction is applied completely or not at all [D7]. Uniswap v4 is
  built for it: only the net balances at the end of the transaction have to be paid
  [D6].
- Some do not look first. They send transactions that check prices on-chain and trade only
  if there is something to take. A study of Base from June 2025 to February 2026, posted
  on the Flashbots forum, counted arbitrage programs of three kinds: 1,634 that find the
  route off-chain, 2,049 that search on-chain, and 798 in between. The page says one
  program can be counted under more than one kind, so the three do not add up. Successful
  arbitrages used 1.31% of Base's gas. Attempts that found nothing used another 20.92%
  [D3]. One example program made about 350 failed attempts for each success [D4].
  **Verified** as what those pages say; the first was read again for this note. Both
  describe Base before Denim.
- What it costs them: the base fee was 5,004,800 wei per gas at block 66,889,344
  (**verified** [S3]; the documented minimum base fee is 5,000,000 wei [D10]). A 200,000-gas trade
  then costs about 0.000001 ETH, $0.0014 at that block's ETH price, before the data fee
  and the priority fee. In the study above, the median priority fee on a successful
  arbitrage by the programs that find the route off-chain was 8.66 × 10⁻⁷ ETH, about
  $0.0012 at $1,434 per ETH [D3].

So a gap needs to be only a cent or two past the band, at any size, to be worth a
program's transaction. **Inferred.**

### How fast, for NOCK

Measured, for seven large trades: example 6 below. NOCK is a small market: the v4 3%
pool had at least one trade in 509 of the 1,361 hours from
2026-10-10 22:00 to 2026-12-06 14:00 UTC, and the large Aero pool in 1,000 of 1,002 hours
from 2026-10-25 21:00 (GeckoTerminal hourly bars fetched by another scout at 14:45 UTC;
counted here; a missing bar is taken to mean no trade, which is **inferred**).

The floor is one block, 200 ms. An older study of rollups, when their blocks were slower,
found gaps between a rollup and other markets lasting 10 to 20 blocks on average [D11].
That was a different kind of gap, across venues that cannot be traded in one
transaction, and it says nothing direct about two pools on Base today.

**Measured example 6: who traded behind seven large trades.** Seven of the largest trades
in the large Aero pool between 2026-11-16 and 12-05. For each, every swap in every NOCK
pool from 15 blocks before to 300 blocks after (63 seconds), decoded from logs in
transaction order. **Verified** [S5].

| Large trade | Round trips by contracts in the window | The first one | Its size and gross |
|---|---|---|---|
| 2026-11-16, $8.2k buy, split over five pools | 5 | same block, 5 positions later | $18, +$0.34 |
| 2026-11-19 00:47, $35.3k buy, one pool | 13 | same block, 3 positions later | $9,839, +$802.67 |
| 2026-11-19 00:52, $36.5k buy, one pool | 9 | same block, the next position | $10,204, +$724.10 |
| 2026-11-29, $11.2k sell, split over five pools | 1 | the next block | $14, +$0.11 |
| 2026-12-03, $16.7k buy, split over six pools | 7 | same block | $28, +$0.16 |
| 2026-12-04, $4.1k buy, two pools | 2 | two blocks later | $197, about +$5.00 |
| 2026-12-05, $6.8k sell, split over five pools | 4 | same block | $16, +$0.27 |

- 41 round trips in all, each inside one transaction. Median gross $0.28. 30 of them
  under $2. Four over $100, all on 2026-11-19.
- The first came in the same block as the large trade in five of seven, in the next block
  in one, two blocks later in one.
- 13 of the transactions' receipts were read. Every one was sent to a contract. 11
  different contracts and 13 different senders: several programs, not one.
- What they paid for their place: gas prices from 0.0146 gwei up to 40.9, 70.0, 100.0 and
  400.1 gwei for the four large ones, against a base fee of 0.005 gwei.
- That none of the 11 contracts is a public router is **inferred**: they were compared
  with a short list written from memory, not with a block explorer's labels.
- The longest any gap above zero lasted in these windows: 7 blocks, 1.4 seconds. Large
  Aero to small Aero, $12.77 in, $12.96 back, on 2026-12-05.
- Eight blocks were quoted 1 to 300 blocks after a large trade. None had a round trip
  above zero at $50 or more among the four USDC pools [S4].
- The 2026-12-04 row is the best reading in the whole sample. At block 66,171,821 the
  quoters gave +$4.76 on $200 (re-quoted for this note, same answer [S7]). Two blocks
  later a contract put 0.152 WETH, about $197, through the same two pools and received
  $201.68. It paid about $0.67.

What this does not cover: the seven were picked from the hours with the largest moves.
No scan of every block was made, so how many smaller gaps open and close unseen is
**not known**.

---

## 4. What a person with a wallet app can and cannot do

**Can do:**

- Read both prices and both fees. They are public.
- Trade in either pool, at the price that pool gives when the transaction lands.

**Cannot do:**

- **Keep up.** Opening the app, entering an amount, reading the quote and confirming takes
  minutes. One minute is 300 blocks. A program placed for it reacts in one.
- **Make both trades one transaction.** A wallet app sends the buy, waits, then sends the
  sell. They are separate. The first can land and the second can fail, or land at a worse
  price because the pool moved in between. That is called leg risk. After the first leg
  the person holds NOCK they did not plan to hold, bought in the dearer-to-leave pool.
- **Avoid either fee.** Each leg pays its pool's fee. Section 1's table is the result
  even with no delay at all: −0.62% at the best pair, at the block measured.
- **Trust the quote.** The quote shown is for a past block. By the time the transaction
  is signed it is hundreds of blocks old. The app's slippage setting only decides whether
  a moved price makes the trade fail or fill worse.
- **See a gap that is not at a block.** A price chart shows each pool's last trade. See
  section 5.

Also true, and smaller: a first trade in an app may need a token approval first, which is
another transaction (**inferred**; not checked for this wallet). Each leg is a
transaction for the tax records (`OPERATOR_GUIDANCE.md` 7.4).

What this adds up to (**inferred**): a person's two transactions can only meet a gap that
is past the band *and* stays there for minutes. A gap stays there for minutes only if no
program is closing it. In what was measured that was seen once, in a pool holding about
$644, for a few cents on $10 before gas. Example 7.

**Measured example 7: the gaps past the band that lasted, and what they quoted.**

*The pair asked about, v4 3% against the large Aero pool.* No gap past the band lasting
five minutes was found. These are all the episodes past the band in the last-trade prices
that are recent enough to read at a block. **Verified** [S6][S7].

| Episode in last-trade prices | Gap in those prices | Did both pools trade in it? | Gap read at a block | $50 round trip at that block | $200 |
|---|---|---|---|---|---|
| 2026-11-24 19:00, one hourly candle | +3.81% | yes: v4 $62, Aero $10.9k | +3.50% at 20:00:00 (61,800,124) | −$0.02 | −$0.28 |
| 2026-12-05 21:09, one minute | −3.58% | no: v4 silent for 4 minutes | −3.35% at 21:10:00 (66,573,124) | −$0.05 | −$0.53 |
| 2026-12-05 21:26, one minute | −3.41% | yes | −3.12% at 21:27:00 (66,578,224) | −$0.16 | −$0.98 |
| 2026-12-06 07:25 to 07:27, three minutes | +3.68% | no: v4 silent for 41 minutes, Aero traded at 07:25 only | +3.52% at 07:26:00 and at 07:28:00 (66,757,924 and 66,758,524) | −$0.02 | −$0.43 |

- The band is +3.51% when the v4 pool is the dearer one and −3.39% when it is the
  cheaper one.
- Counts. Hourly, 2,001 hours from 2026-09-14: 5 past the band, each one candle. Both
  pools traded in 4 of them; in one (2026-10-06 23:00) the v4 pool did not. Four of the
  five are from 2026-09-24 to 10-14, older than the public node's 30 days, and could
  not be read at a block. One-minute, 3,335 minutes from 2026-12-04 07:06: 5 past the
  band, in the three episodes above.
- The same series counted against a 3.30% band, the plain sum of 3% and 0.30%, gives 8
  hours and 19 minutes. That band leaves out the v4 protocol fee and the compounding.
- A last-trade price in the large Aero pool is the price a trade got, up to 0.30% from
  the pool's mid. That is why each candle gap is wider than the gap at the block. The v4
  3% pool's last-trade price equalled its mid at both blocks re-read here and in 63 of 63
  earlier checks [S6].
- Only the last episode was past the band at a block, by 0.01 of a percentage point:
  1.0352 × 0.997 × 0.96903 = 1.00014 before price impact. $50 returned $49.98.
- An earlier estimate in this work, about $0.34 and $0.60 gross for two of these
  episodes, came from candle prices and the 3.30% band. The quotes at the blocks do not
  bear it out.

*The one gap that did stay for minutes.* Uniswap v4 ETH 2% pool, 2026-12-04. It stood
3.66%, 3.54%, 3.14% and 4.00% over the large Aero pool at 22:54, 22:55, 22:56 and 23:00
UTC [S6]. Its band is 2.51%. The pool held about $644 in all. USDC into the large Aero
pool, the NOCK sold through the v4 ETH pools, both legs at one block [S7]:

| Block (UTC) | $10 | $25 | $50 | $200 |
|---|---|---|---|---|
| 22:54:00, 66,172,325 | +$0.010 | −$0.25 | not quoted | not quoted |
| 22:56:00, 66,172,925 | −$0.002 | −$0.28 | not quoted | not quoted |
| 23:00:00, 66,174,125 | +$0.076 | −$0.09 | −$1.06 | −$23.48 |

- The $50 and $200 figures are from block 66,174,123, two blocks earlier [S4]. $100 and
  $1,000 were not quoted there.
- Gas for two swaps was about $0.21 at 23:00:00 and $0.18 at 22:52:19, taking 500,000
  gas at the block's base fee. The base fee was about 55 times its usual level. The gas
  figure is an assumption about a hand-made swap; the base fees are **verified**.

*The same round trips with the legs apart.* Each row starts from a reading that was above
zero at one block. The legs were then quoted again at later blocks: the first leg 30
seconds after the reading, the second leg either in that same block or 60 seconds later.
**Verified** as quoter answers [S7]. The 30 and 60 seconds are assumptions; nobody timed
a person.

| Reading | At the reading's block | Both legs 30 s later | Leg 1 at 30 s, leg 2 at 90 s |
|---|---|---|---|
| 2026-12-04 22:52:19 (66,171,821), $200, Uniswap v3 WETH route to Aero large | +$4.76 | −$9.80 | −$10.66 |
| 2026-12-03 14:53:42 (65,596,236), $25, Aero small to Aero large | +$1.23 | −$1.16 | −$1.17 |
| 2026-11-29 17:20:29 (63,912,268), $25, Aero large to Aero small | +$0.57 | −$0.82 | −$0.82 |
| 2026-12-04 22:52:00 (66,171,725), $50, Aero large to Uniswap v3 WETH route | +$1.37 | −$0.92 | +$0.33 |
| 2026-12-04 22:54:00 (66,172,325), $10, Aero large to v4 ETH route | +$0.01 | +$0.05 | +$0.03 |

- The first row with both legs 15 seconds after the reading: −$8.75.
- The fourth row ended below zero or above it depending on the block of the second leg.
  ETH moved between the legs. That is the leg risk of the list above, in dollars.
- The fifth row stayed above zero, by three to five cents on $10, under the gas of that
  hour.
- These are answers from the quoters at later blocks. They leave out what the first leg
  itself would have done to the pool, and nothing was traded.

**Measured example 8: beside LP fee income. Half of it is measured.**

- **The operator's own fee income over the period: not measured.** The worker snapshot
  of 13:18 UTC listed fees accrued at $0.00 and collectible rewards at $2.03 (another
  scout's copy; not re-read). That is a balance at one moment, not income over a period.
- **Pool-wide, measured.** GeckoTerminal's hourly candles for the v4 3% pool sum to
  $524,504 of volume over the 30 days to 2026-12-06 14:00 UTC. 3% of that is about
  $15,700, shared by all liquidity in range. For the large Aero pool: $5,190,391, and
  0.30% of it is about $15,600. Re-summed for this note from the saved candles [S7].
- **What share of that reached one position: not measured.** It depends on the
  position's share of the liquidity in range at each trade.
- **The round-trip side, at a hand size.** The best reading at a block was +$4.76 on
  $200. Re-quoted 30 seconds later it was −$9.80.
- **Where the round trips' money went.** In the seven windows of example 6 the v4 3%
  pool took $35,576 of volume, about $1,067 at 3% [S5]. The two largest round trips of
  2026-11-19 alone paid about $295 and $306 to that pool's liquidity in range.

So the comparison asked for cannot be made yet as two measurements. What the
measurements do show is which side of these trades a position in the 3% pool was on: the
contracts closing the gap paid that pool's fee.

---

## 5. Three things that look like arbitrage and are not

### A stale last-trade price

A chart shows the price of the last trade in each pool. A pool nobody has traded in for
three hours shows a three-hour-old price. Beside a pool that traded a minute ago it looks
like a gap. It is two readings at two times.

The v4 3% pool had no trade in 63% of hours over the eight weeks to 2026-12-06 (see
section 3). NockNock's own spot price is read from that pool, and was the same in 92% of
consecutive 5-minute snapshots over 7 days (`docs/kb/session-2026-12-05-presence-gated-refresh.md`).

The pool's state at a block is not stale: it is what a trade would get now. A gap only
counts when both pools are read at one block. Every gap in this note is read that way,
or is marked as a last-trade price.

**Measured example 9: three charts that showed a gap the blocks did not.** **Verified**
[S6]; the first two block reads were made again for this note [S7].

| What the chart showed | What the pools read at one block |
|---|---|
| GeckoTerminal's dollar candles, 2026-12-04 22:50 UTC: v4 3% at $0.0105645, large Aero at $0.0094042. 12.3% apart. | 1.31% apart at 22:50:00, block 66,171,125. |
| Hourly last-trade prices in USDC, 2026-11-24 19:00: 3.81% apart. | 3.50% apart at 20:00:00, block 61,800,124. Inside the band. |
| The v4 ETH 2% pool's dollar price carried forward through 8 hours with no trade, 2026-11-23 17:00 to 24:00: 3.6% rising to 7.7% over the large Aero pool. | 1.79% over at 22:59:58, block 61,422,115 (not re-read). Inside the band. |

Three different causes.

- **The chart's dollar conversion.** In that minute GeckoTerminal converted the v4
  pool's USDC price at 1.053 dollars per USDC and the large pool's at 0.949. The same
  minute in USDC was 1.2% apart. Over the 83 days the dollar series showed 52 hours past
  a 3.30% band where the USDC series showed 8.
- **A last-trade price is what a trade got, not the mid.** It sits up to the pool's fee
  from the mid: 0.30% for the large Aero pool, up to 1.6% for v4 1.5%, up to 2.1% for v4
  ETH 2%. The v4 1.5% pool showed 247 hours past its 1.93% band in last-trade prices and
  0 of 60 at a block.
- **A pool priced in ETH.** Its dollar print stays at the ETH price of its last trade.

One correction to the paragraph above this example. A pool nobody has traded in still
quotes the price its last swap left. For a USDC pool that price is live, not old. In 4 of
the 5 one-minute candles past the band the v4 pool had not traded, and the gap at the
block was nearly as wide as the chart said: 3.35% and 3.52%. It was real. It was not
wide enough to pay both fees.

### A gap inside the fee band

This is the 2.87% of section 1. It is real, it is at one block, and a round trip across
it returns less than went in. It is the fee difference. It was there, on one side or the
other, at 5 of the 14 calm blocks of example 1.

### A quote at a small size that vanishes at a tradable size

Price impact is the third cost. A round trip that is nearly even at $1 can be far under
at $1,000. At block 66,889,668 (**verified** [S2]):

| Path | $1 | $100 | $1,000 |
|---|---|---|---|
| Buy v4 3%, sell Aero large | −0.62% | −0.72% | −1.66% |
| Buy v4 1.5%, sell Aero large | −0.61% | −0.90% | −3.43% |
| Buy v4 3%, sell through Aero CL200 and WETH | −1.86% | −3.60% | −59.11% |

The last line is a pool running out. The CL200 pool did not hold enough WETH in range to
buy 97,021 NOCK, and paid almost nothing for the rest. The quote did not fail. It looked
like any other answer.

A gap is a size as well as a percentage. The useful question is "how many dollars does
it pay at the size I could trade", and the answer comes from quoting both legs at that
size.

---

## 6. What the gap states about a trade already decided

### Which pool returned more at that block

For a buy or a sell of a given amount, the mids are not the price. The quote for that
amount in each pool is. At block 66,889,668 (**verified** [S2]):

- **Buying.** $1 to $10 returned the same NOCK in the three USDC pools quoted, to within
  0.04%.
  $100 returned 0.06% more in the large Aero pool than in v4 3%. $1,000 returned 0.48%
  more than in v4 3% and 2.32% more than in v4 1.5%.
- **Selling.** About 98 NOCK returned 5.8% more USDC in the large Aero pool than in the
  v4 3% pool.

That asymmetry is the band again. The high-fee pools were at the low edge, so buying was
even and selling was not. On another day it could be the other way round.

NockNock already does this comparison for two cases: a due tranche (`OPERATOR_GUIDANCE.md`
7.6, v0.7.0) and the exit preview (the 2026-12-06 amendment). Its route table does not
include the large Aero pool, because "app.aero.xyz does not list it, so its link could not
trade it" (`route_quotes.rs`). That is the pool with the most depth and the lowest fee in
this note. Whether the Aero app can trade it now was not checked.

### Which pool's price a range is placed against

A liquidity range sits in one pool and trades at that pool's price, not at "the" price.

- A range in the v4 3% pool was, at block 66,889,668, being placed against $0.0099125.
  The large Aero pool said $0.0101968 at the same block.
- NockNock's spot price is the v4 3% pool's mid. It was the lowest of the six mids at that
  block, 2.8% under the large Aero pool's. A range sized or placed "at spot" is placed at
  that pool's price, which is correct for a range in that pool and 2.4% off for a range in
  the CL200 pool. **Verified** prices; the consequence is **inferred**.
- A 3% pool's price is pulled only when the other pools are more than about 2.9% away
  from it (the one-trade edge against a 0.30% pool). Inside that width, nobody is routed
  to it. That is what "nobody takes the bait at 3%" looks like in numbers. A range in the
  3% pool trades in bursts when the wider market crosses the edge, and sits still
  otherwise. **Inferred** from the edge arithmetic, and consistent with the hours-traded
  count in section 3.
- The bursts were not small. Over the 30 days to 2026-12-06 the 3% pool's volume was
  $524,504 against the large Aero pool's $5,190,391. At 3% and at 0.30% those are nearly
  the same fee total, about $15,700 and $15,600, pool-wide (example 8). **Verified** from
  candles; what share reached any one position was not measured.

---

## 7. Triangular paths through WETH

A path can go round three pools: USDC to NOCK, NOCK to WETH, WETH back to USDC. It pays
three fees, so its band is wider than a two-pool round trip between USDC pools with the
same NOCK legs. ETH's own price is now part of the gap (section 2).

Measured at block 66,889,668 (**verified** [S2]):

| Path | $1 | $10 | $100 | $1,000 |
|---|---|---|---|---|
| USDC → NOCK (Aero large 0.30%) → WETH (Uniswap v3 1%) → USDC (Uniswap v3 0.05%) | −2.03% | −2.13% | −3.09% | −11.79% |
| USDC → NOCK (v4 3%) → WETH (Uniswap v3 1%) → USDC (Uniswap v3 0.05%) | −2.05% | −2.15% | −3.15% | −12.16% |
| USDC → NOCK (v4 3%) → WETH (Aero CL200 0.97%) → USDC (Aero CL100) | −1.86% | −2.02% | −3.60% | −59.11% |

The first line is the three fees (0.30% + 1.00% + 0.05%) plus the 0.69% by which the v3
pool's mid sat under the Aero pool's.

The WETH pools are shallow. They are where a path "that works at $10" stops working.

For a person, a triangular path is three transactions, three chances for the price to
move, and ETH held in the middle.

**Measured example 10: a path through WETH at six calm blocks over 25 days.** USDC to
WETH to NOCK in the Uniswap v3 pools (0.05% and 1%), the NOCK back to USDC in the large
Aero pool, and the reverse. Three pools, both ends quoted at one block. **Verified** [S4].

| Block time (UTC) | Block | ETH | v3 WETH pool's NOCK mid against Aero's | In through WETH, out through Aero: $50 | $200 | In through Aero, out through WETH: $50 | $200 |
|---|---|---|---|---|---|---|---|
| 2026-11-11 14:42 | 56,088,924 | $2,053.98 | −0.33% | −$0.58 | −$3.11 | −$0.90 | −$4.39 |
| 2026-11-19 02:42 | 59,328,924 | $1,770.36 | −0.21% | −$0.80 | −$6.00 | −$1.01 | −$6.81 |
| 2026-11-26 14:42 | 62,568,924 | $1,696.74 | −0.75% | −$0.51 | −$4.48 | −$1.24 | −$7.36 |
| 2026-12-04 02:42 | 65,808,924 | $1,588.32 | −0.60% | −$0.63 | −$5.47 | −$1.21 | −$7.76 |
| 2026-12-06 14:46 | 66,890,085 | $1,429.43 | −0.97% | −$0.47 | −$5.11 | −$1.42 | −$8.83 |
| 2026-12-06 14:50 | 66,891,142 | $1,427.90 | −1.08% | −$0.41 | −$4.91 | −$1.47 | −$9.03 |

- ETH went from $2,054 to $1,428 across these blocks. The path stayed below zero at every
  one. A slow move in ETH did not open it.
- The fast move of 2026-12-04 did, for seconds at a time. Example 3 and example 7.
- $10 and $100 were not quoted at these blocks.

---

## What NockNock could show

Options, not a plan. Each is listed with what it would cost in RPC calls. The project
adds no RPC calls to a cycle (v0.10.0 exists to cut RPC use,
`docs/kb/session-2026-12-06-exit-preview.md`), so there are two cost classes:

- **None added**: worked out from what a cycle already reads.
- **On a tap**: read only when a signed-in viewer asks, all at one block, with a cooldown,
  as the exit preview does (60 seconds, `OPERATOR_GUIDANCE.md` 7.6).

| Option | What it would state | RPC cost class |
|---|---|---|
| **A. "Pools disagree" line, from the snapshot** | For the pools a cycle already reads (on 2026-12-06 13:18 UTC: the v4 3% pool, the small Aero pool and CL200): each mid, the gap, the round-trip band for that pair, "inside the band" or "past it by X", and the age of the reading. | None added. The cycle already holds each pool's price. The v4 protocol fee is in the answer the worker already reads (`getSlot0`). |
| **B. The same line, all pools at one block** | As A, with the large Aero pool, the v4 1.5% pool and the other WETH pools, read together. | On a tap: 1 block header and about 9 `eth_call`s. This note's read of six mids used 8. |
| **C. Round-trip quote** | For one pair and one size: NOCK out of the first leg, USDC back from the second, the result in dollars and percent, both fees, the block. Sizes from the wallet, never typed: for example wallet USDC above the standing reserve. | On a tap: 1 block header and 2 quoter `eth_call`s per pair, direction and size, sent one after the other at the same block. The three USDC pools in both directions at one size: 12. |
| **D. One sentence on the surfaces that already quote** | Where the tranche quotes or the exit preview show two venues' prices: that the difference between pools' mids is mostly the fee difference, with the band for the pair. | None added. |
| **E. "Placed against" line on a range suggestion** | Which pool's price the range is placed against, and that pool's distance from the other pools' mids in the same snapshot. | None added. |

What each option must say, whichever is built (these follow from sections 1 to 5):

- The block and the time of every figure, and the age when it is not fresh. The snapshot
  can be up to 24 hours old with no viewer (`sync_window_seconds: 86400`, read by an
  earlier scout). A gap from an old mid is section 5's first mistake.
- The fee the trader pays, not the pool's name. Today the snapshot lists the v4 3% pool
  at `fee_tier_bps: 300`; the trader paid 3.10% at block 66,889,668.
- "Inside the band" as the normal state. For the v4 3% pool against the large Aero pool
  it was the state at every one of 105 same-block reads over 30 days.
- How long a "past the band" state lasted when one was seen: 0 to 7 blocks behind a
  large trade, and minutes only in a pool holding about $644. A snapshot taken every 300
  seconds or less often reads one block in 1,500 or fewer. **Inferred** from the
  measured lifetimes and the worker's cycle as an earlier scout described it.
- Never a gap worked out from a chart, a last-trade price or a dollar-converted series.
  Example 9 is three ways that goes wrong.
- A size. A percentage with no size is section 5's third mistake.
- A pool that ran out, said in words. Section 5's −59% answer looked like a normal quote.

What none of them is:

- Never a prefilled trade. The swap links NockNock shows today prefill nothing
  (`venue_swap_url`).
- Never a key.
- Never "confirmed" and never "take-home". A round-trip quote is a reading of two pools at
  one block. Nothing is a result until both legs have settled.

## The standing rules a "spread call to action" would touch

From `OPERATOR_GUIDANCE.md` section 7. Stated as facts about the rules, not as a view on
changing them. Each is the operator's to amend.

- **Zero custody (7.3, 7.8).** "NockNock does NOT build its own wallet." "NockNock never
  signs or sends." Options A to E read only. Any option that built the two swaps would be
  new: today the only payload NockNock builds is the fee-collect payload.
- **Quotes only for the plan's tranche (7.6).** "NockNock quotes no other amount, builds
  no transaction." The one amendment is the exit preview (2026-12-06): a sell quote of the
  wallet's own NOCK. Option C quotes a new amount in both directions. It would need the
  operator's amendment in the same way, and its own type and endpoint: an earlier scout
  found the tranche-only rule pinned by two tests.
- **No advice (7.6, 7.14).** "It states which venue returns more NOCK as a fact" and is
  "not a recommendation". A "call to action" to take a spread is a suggestion to trade.
  Under the rule as written, the most a spread line can be is a measurement.
- **No chosen numbers (7.14).** "Unset means no rule, never someone else's number filled
  in." The width at which a gap "differs measurably" would be an operator setting with no
  default. The band itself is not a chosen number; it is arithmetic on the pools' fees.
- **Protect the cash position (7.7).** A round trip starts by spending USDC. The plan
  carries "a `cash_reserve_usdc` floor the engine never advises spending below". A size
  taken from the wallet would have to stop at that floor. Starting from NOCK instead
  meets the NOCK floor.
- **Gas is not cash (7.12).** "NockNock never advises spending gas on NOCK." A triangular
  path holds WETH in the middle. The one amendment is for WETH/NOCK bets (2026-11-21).
- **Call-to-action tiers (7.8).** The top of the page holds "maintenance the operator
  signed up for and floor and reserve breaches". Everything else is quiet. The operator's
  own example of what does not belong at the top is "it costs $0.01 or less to pick up
  that $2". A spread line is quiet tier by that rule. "The pushes are unchanged": a push
  on a spread would be a new push.
- **Mock data is a bug (section 4).** A gap must never be shown from two readings at
  different times as if it were one.
- **Releases (section 3).** A new feature waits for a minor release.

## An agent with a key

The operator raised two shapes: an agent that holds a signing key, and an agent that
suggests a transaction for the operator to sign.

- **A key held by an agent would be the first key held anywhere in the project.** The
  project's own documents say it holds none: "Zero custody. NockNock never holds keys"
  (`docs/kb/design-note-dca-accumulation-plan.md`); "NockNock signs nothing and holds no
  key" (`docs/lore/2026-12-06-an-exit-is-allowed-not-planned.md`). The code agrees: the
  worker contains no signing or sending call, a test bans the words `eth_sendTransaction`,
  `eth_sendRawTransaction` and `private_key` from the position-tracking code, and the one
  send in the frontend hands a fee-collect payload to the paired wallet to sign
  (`frontend/src/walletconnect.ts`). **Verified** by reading the repository on
  2026-12-06.
- **What a key would be competing with** is section 3: programs that react in one block,
  in one transaction that undoes itself if it is not a profit. An agent that signs two
  separate swaps through public routers has the person's leg risk at a program's speed. To
  have neither it would need its own contract. That is a different project. **Inferred.**
- **What a suggestion would be competing with** is section 4: the minutes between the
  suggestion and the signature.

## Not measured

- **The operator's own LP fee income** over the same period, and each position's share of
  the liquidity in range when the large round trips went through. Without it "bigger than
  the income from LP fees" is not a comparison of two measurements.
- **How long a person takes.** The 30 and 60 seconds in example 7 are assumptions. No
  trade was made and none was timed.
- **Every block.** Round trips were quoted at 37 blocks and around 7 large trades. All
  pools were read together at 105 more blocks. There was no block-by-block scan, so the
  number of short gaps that opened and closed unseen is not known, nor how long the
  gaps read at a block boundary had been open before the block they were read at.
- **Anything at a block older than 30 days.** The public node refuses older state. Four
  of the five hourly candles past the band (2026-09-24 to 10-14) could not be read at a
  block. Whether the v4 pools charged the 0.10% protocol fee before 2026-11-06 could not
  be read either.
- **Minute-level history beyond 2.3 days,** and for any pool but the two v4 USDC pools.
- **Sizes under $50 at calm blocks,** and under $10 anywhere.
- **The Hydrex WETH/NOCK pool** (`0x467a…ff0e`): its mid was read, no round trip through
  it was quoted, and its fee is uncertain (0.05% read; its prints sit up to 0.45% from
  its mid). **Round trips from one WETH route to another** were left out.
- **What a wallet app's router would do.** The quotes are for a named pool. An app may
  route differently. Token approvals and the gas of a hand-made swap were not measured;
  500,000 gas for two swaps is an assumption.
- **Who the 11 contracts are.** They were not looked up on a block explorer.
- **Liquidity withdrawals and bridge arrivals** (examples 4 and 5).
- Whether the Aero app can trade the large Aero pool (`0x85f1…d626`).
- Whether there are NOCK pools this note did not read. Another scout's list has one more,
  a WETH/NOCK pool on Hydrex (`0x467a…ff0e`). It was not read here.
- Whether the v4 protocol fee on these pools will stay at 0.10%. It is set by Uniswap
  governance per pool [D5].

## Not this

Not a strategy, not a forecast and not a recommendation to trade, to hold or to build
anything. A spread is a measurement at a block.

---

## Sources

Chain reads, all read-only (`eth_call`, `eth_getBlockByNumber`, `eth_getLogs`,
`eth_getTransactionReceipt`, `eth_getCode`) on `https://base-rpc.publicnode.com`,
2026-12-06. No wallet address was sent, no transaction was built and nothing was signed.
[S1] to [S3] are 84 calls in 8 requests; scripts and raw answers are in
`/tmp/nn-exit-scout/spreads/mech/`.

- **[S1]** `pools.py`, block 66,889,473 (14:44:30 UTC). Fees: `getFee(pool,false)` on the
  large Aero pool's factory `0x420d…40da` = 30; `customFee` = 0 and `defaultFee` = 30 for
  the small Aero pool; `fee()` = 9700 on CL200 and 10000 on the v3 pool; StateView
  `getSlot0` for the three v4 pools: `lpFee` 30000, 15000, 20000 and `protocolFee`
  4097000 (1,000 millionths each way). Reserves, ticks and liquidity. Output in
  `pools.json`, `pools_raw.json`.
- **[S2]** `roundtrip.py`, block 66,889,668 (14:45:09 UTC). Six mids; buy quotes at $1,
  $10, $100, $1,000 in the three USDC pools (V4Quoter `quoteExactInputSingle`, Aero pool
  `getAmountOut`); second legs at the same block (V4Quoter, QuoterV2 `quoteExactInput`,
  Aero Metaquoter). Output in `roundtrip_66889668.json`. The arithmetic of section 2 is
  `sim.py`, which makes no call.
- **[S3]** `blocktime.py`, block 66,889,344 (14:44:04 UTC). Headers at −1, −5, −3,000 and
  −432,000 blocks; `timestampMs` 200 apart on consecutive blocks; `baseFeePerGas`
  5,004,800; `gasLimit` 40,000,000.

- **[S4]** Round-trip sampling, `/tmp/nn-exit-scout/spreads/`: `rt.py`, `run_hist.py`,
  `run_small.py`, `analyze.py`, `examples.py`; data in `samples.jsonl` and
  `samples_small.jsonl`. 37 blocks from 2026-11-06 to 12-06, sizes $50, $200, $1,000 and
  $5,000, four USDC pools and three ETH routes, 3,792 round trips; $10 and $25 at five
  blocks. Leg 1 from the quoters; leg 2 into an Aero pool worked out from that block's
  reserves and fee, which [S7] found equal to the pool's own answer.
- **[S5]** Windows and receipts, same directory: `ev2.py`, `rcpt.py`; `win_*.json`,
  `receipts.json`, `windows_out.txt`. Swap and Sync logs 15 blocks before to 300 after
  seven large trades; 13 receipts.
- **[S6]** History, `/tmp/nn-exit-scout/spreads/history/`: `fetch_gt.py`,
  `gap_history.py`, `check_close_vs_mid.py` (GeckoTerminal candles in the pools' own quote
  token; `gaps.csv`, `episodes.csv`); `chain_sample.py`, `chain_stats.py` (105 blocks,
  all pools in one call per block; `chain_samples.csv`). Its band of 3.30% for the v4 3%
  pool is recounted in this note at +3.51% / −3.39%.
- **[S7]** The checks made for this note, `/tmp/nn-exit-scout/spreads/check/`:
  `recheck.py` (17 round trips at 9 blocks, both legs asked of the chain at one block:
  all matched [S4] and [S2] to the last digit), `episodes_check.py` (both pools and the
  round trip at the block ending each candle episode; ETH and the ETH-priced pools at
  three blocks of 2026-12-04), `delayed.py` (the legs quoted at later blocks; two
  receipts of 2026-11-19). 41 requests carrying 206 reads.

Pages, read 2026-12-06:

- **[D1]** Base, "Transaction Ordering".
  https://docs.base.org/base-chain/network-information/transaction-ordering
- **[D2]** Base, "Migrate From Flashblocks".
  https://docs.base.org/upgrades/denim/migrate-from-flashblocks
- **[D3]** Wu and Öz, "To Wait or To Probe: Arbitrage Competition on High-Throughput
  Blockchains" (data June 2025 to February 2026).
  https://collective.flashbots.net/t/to-wait-or-to-probe-arbitrage-competition-on-high-throughput-blockchains/5759
  and https://arxiv.org/abs/2606.00720
- **[D4]** Miller, "MEV and the Limits of Scaling", 2025-06-16.
  https://writings.flashbots.net/mev-and-the-limits-of-scaling
- **[D5]** Uniswap, "Fees". https://developers.uniswap.org/docs/get-started/concepts/fees
- **[D6]** Uniswap, "Flash Accounting".
  https://developers.uniswap.org/docs/protocols/v4/concepts/flash-accounting
- **[D7]** Solidity documentation, "Introduction to Smart Contracts", Transactions.
  https://docs.soliditylang.org/en/latest/introduction-to-smart-contracts.html
- **[D8]** Aerodrome contracts, README, `Gauge.sol`.
  https://github.com/aerodrome-finance/contracts
- **[D9]** Nockscan, "Bridge". https://nockscan.com/bridge
- **[D10]** Base, "Network Fees".
  https://docs.base.org/base-chain/network-information/network-fees
- **[D11]** Gogol and others, "Cross-Rollup MEV: Non-Atomic Arbitrage Across L2
  Blockchains", 2024. https://arxiv.org/abs/2406.02172
- Base, "200ms Native Blocks". https://docs.base.org/upgrades/denim/200ms-blocks

Files of this repository quoted above: `OPERATOR_GUIDANCE.md` sections 3, 4 and 7;
`ingestion-worker/src/route_quotes.rs`; `frontend/src/walletconnect.ts`;
`ingestion-worker/src/tests_position_detect.rs`;
`docs/kb/session-2026-12-05-presence-gated-refresh.md`;
`docs/kb/session-2026-12-06-exit-preview.md`.
