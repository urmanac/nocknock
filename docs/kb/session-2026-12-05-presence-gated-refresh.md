# Session 2026-12-05: what the Alchemy key cost and why; the chain is read for a viewer (v0.10.0)

Agent: Claude (Fable 5.2). Operator present throughout.

## The question

The Alchemy key cost just over $5 in November. Where is it used, what drives the bill,
and how is it brought down?

## What was measured

Each line says how it is known.

- **Where the key is used** (read on chudmax): only the `nocknock-worker` quadlet. No cron
  entry and no systemd timer calls Alchemy; the schedule was a tokio interval in the worker
  with `sync_window_seconds: 300`.
- **One cycle** (a scratch copy of the worker at `1acfe79`, run on the workstation through
  a local proxy that counts JSON-RPC methods, against a copy of chudmax's database): 172
  requests: 159 `eth_call`, 9 `eth_getBlockByNumber`, and one each of `eth_getLogs`,
  `eth_gasPrice`, `eth_getBalance`, `alchemy_getTokenBalances`. The boot cycle made 180.
  The largest `eth_call` groups were `ownerOf` (27) and `positions()` (18).
- **Compute units** (Alchemy's published table, read 2026-12-05: `eth_call` 26,
  `eth_getLogs` 60, the others here 20): about 4,434 a cycle; 288 cycles a day is about
  1.28M a day and about 38M a 30-day month.
- **No backfill**: the scans keep a block cursor; the boot cycle is 8 requests more than a
  steady one.
- **Storage** (read on chudmax): `snapshots` held 6,039 rows, 168 MB of a 179 MB database,
  288 rows a day. Left as it is by the operator's decision.
- **How often anything moves** (chudmax's stored snapshots, 7 days): the NOCK spot was the
  same in 92% of consecutive 5-minute snapshots and in 71% of snapshots 30 minutes apart;
  the wallet's gas balance was the same in 99%.
- **NOCK transfers** (a public Base node, the 24 hours before the session): 157 `Transfer`
  logs; 17% of 5-minute windows and 56% of 30-minute windows had at least one.

## What is inferred, not measured

- **The price.** Alchemy's pricing page on the day lists a free tier of 30M units a month
  and Pay As You Go at $0.50 per million. The operator's plan was not read (the dashboard
  needs their login). "Just over $5" fits about 40M units with the first 30M free; if the
  plan bills from the first unit, the same volume is about $19 and November must have been
  about 10M units.
- **The volume after the change**: about 27 full cycles and 21 quiet checks a day with
  nobody looking, about 122k units a day, about 3.7M a month, from the one day of NOCK
  transfers above. A busier market means more full cycles.

## What was decided (the operator's words, shortened)

- Track twice an hour when nobody is looking; every 5 minutes when a signed-in user is.
- A real user is one who signed in with the tracked wallet. No identities are brokered.
- The sign-in must last 30 days without asking for the wallet again.
- Trust cheap evidence that nothing moved instead of reading everything again.
- Leave the stored 5-minute snapshots alone.
- Version 0.10.0, not 0.9.2: endpoints, a migration and a changed `POST /v1/ingest`.

## What was built (#184)

`presence.rs` (wallet sign-in, sessions, heartbeat), `quiet.rs` (the two-request check and
what a scheduled tick does), migration `20261205000014_viewer_sessions`, and the
dashboard's sign-in bar. CHANGELOG 0.10.0 has the detail.

## What was verified

- 812 worker tests and 552 frontend tests.
- The new build run on the workstation against a fresh copy of chudmax's database and the
  real chain: the migration applied; boot 182 requests; the next tick 2 requests and the
  snapshot stood; refresh without a token 401; sign-in with a published test key (signed
  with a second, independent secp256k1 implementation), heartbeat and gated refresh worked;
  the session survived a restart; sign-out removed the row.
- Deployed to chudmax at `12f1a10`: `/health` ok, migration applied, refresh without a
  token 401, `make test-mcp` against the deployment passed on both transports.

## Not verified at the time of writing

- Sign-in in a browser with the operator's wallet. The bar had not been looked at on screen.
- The path where a successful operator write drops the baseline (only the refused path has
  a test).

## Limitations worth knowing

- The cheap check does not see the ETH and AERO prices, the gas price, fees in pools
  without a NOCK leg, rewards accruing with time, or tokens other than NOCK sent to the
  wallet. With nobody looking those can be `quiet_full_read_seconds` (a day) old.
- The check watches every NOCK transfer on Base, not only the pools the wallet is in, so
  it runs more full cycles than it strictly needs to.
- A contract wallet (EIP-1271) cannot sign in.
- The MCP tools that estimate gas still make their own RPC calls on demand.

## Left for later

- Narrow the check to the pools the wallet holds positions in.
- Trim the per-cycle reads (`ownerOf` and `positions()` are 45 of 159 calls).
- The major dependency versions (axum 0.8, sqlx 0.9, reqwest 0.13, React 19, recharts 3,
  TypeScript 7).
- The Android app, which would use the same four endpoints.
