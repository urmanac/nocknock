# Koinly: plan the fixes, then check them

Koinly sometimes books a pool deposit as money going out and a position token coming in with
no cost. The later exit then shows a gain that was never made. The fix is a merge that a person
makes in Koinly. This tool lists the merges, and afterwards checks that each one did what it should.

- **It never talks to Koinly**, or to anything else: it reads CSV files and writes files. It has no
  way to change your account.
- **Koinly is the source of truth** for cost basis. The numbers here are what Koinly should show
  after a fix. They are not a tax calculation.
- **Your results stay out of git.** They hold real amounts and hashes, so the tool refuses to write
  inside a git checkout. Python 3.9 or later, standard library only.

## 1. Plan

Download the transaction history and the capital gains report from Koinly on the same day.

```bash
python3 -I tools/koinly/koinly.py plan \
  --transactions TRANSACTIONS.csv --gains GAINS.csv --settings SETTINGS.json --out ~/koinly-plan
```

Open `plan.html` and tick what you have reviewed. The ticks stay in your browser; "Save my ticks to
a file" writes them to a small JSON file on your machine. Then merge in Koinly, in the page's order.

**A merge is planned only on an exact fit.** One transaction hash, one wallet, one time, with:

| | Deposit | Exit (Solana) |
|---|---|---|
| Position token | exactly one received, with no cost | exactly one given up, untagged, and it has a cost |
| Money | one or two different untagged assets going out, each with a cost and a value | one or two different untagged assets coming in, each with a value |

Position tokens are `UNI-V4-POS-<id>-LIQUIDITY` and Solana's `LP-<A>-<B>-<pool>-…`. A Solana asset has
to be one of the two in the pool's name; another one (often SOL) may be account rent. Rows to leave
alone are listed with the reason: the `POSM` NFT, Cost, Reward, Other fee, Fee refund, and small
change that came back (at most $1 and 1% of the deposit). Anything else is under **Needs a person**
with its reason, and is not planned.

A pool with no position token is listed there too, also when only one asset came back: its row is beside a
reward this plan tags, or its sender pays in the other pool transactions. Other single rows are only counted.

Three other groups follow the merges:

- **Rewards** (AERO by default): newly issued to your wallet in a transaction it sent. Where Koinly has
  no value, the one to enter comes from your settings. With none there, it needs a person.
- **Pool fees**: only from a payer, or in a transaction, that your settings name.
- **Fake transfers**: a single outgoing row with no cost and no fee that Koinly calls "Missing cost
  basis", copying an amount you sent in the two days before, to an address that imitates one you use.

### Settings

All keys are optional. Keep the file with your results, never in the repository.

```json
{
  "time_zone": "America/New_York",
  "already_merged": ["0x…"],
  "reward_assets": ["AERO"],
  "reward_values": [["0x…", "AERO", "1.23"]],
  "fee_claim_senders": ["0x…"],
  "fee_claim_transactions": ["0x…"],
  "known_addresses": ["0x…"]
}
```

`time_zone` is the one set in Koinly: its gains report has local times. `already_merged` marks what you
merged by hand before the plan; it waits for the check and has no tick box. `known_addresses` are
addresses that receipts show in your transactions and Koinly's export does not.

## 2. Check

Download the transaction history again and compare. Do this after the first merge, and again as you go.
`plan.html` has this command with your own paths in it: only the new file's name is left to put in.

```bash
python3 -I tools/koinly/koinly.py check \
  --plan ~/koinly-plan/plan.json --transactions NEWER.csv --out ~/koinly-plan
```

Each item is **done as expected**, **not done**, or **done but different**, with both numbers. On merged
rows, the only tag that passes is none, "Liquidity in" for a deposit or "Liquidity out" for an exit; a new
fee, date, wallet, address or note is reported too. A merge under `already_merged` that the new export does
not show **stops the check**: Koinly may still be calculating, or the merge did not save.

Then every other row that changed is listed, so that a wrong click shows:

- **Koinly's recalculation**: only the cost or gain of a sale moved, its gain is still its value less its
  cost, a done item touches that asset, and the sale is not older than the item. Asset by asset, the
  moved costs also have to add up to what the done items brought in.
- **Not explained**: every other change. A tag, a type, a value, an amount, a row that is gone, or a row
  added in the past.
- **New**: rows later than the first export. Not errors; a new plan covers them.

What it cannot see: a deleted fake looks the same as one marked as spam, because both are gone from the
export. How Koinly writes a merge is taken from the pool transactions it grouped by itself. If it writes a
hand-made merge another way, the item reads "done but different" with the numbers.

It exits with 0 when all is as expected, 1 when something needs a look, and 2 when a file is wrong.

## The JSON

`plan.json` carries, for each item, the exact rows (`action.select`), the rows not to touch
(`leave_alone`), the expected result (`expect`) and `how_to_apply`: only ticked items, one at a time,
stopping at the first result that differs. No program that applies it exists here. The file also holds
the whole first export (`baseline`), which `check` compares with.

## Tests

`make test-koinly`. The account in `tests/synthetic.py` is invented. Never add a row from a real export.
