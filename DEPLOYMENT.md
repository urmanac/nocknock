# NockNock Cloud Deployment Guide

This guide details how to deploy the **NockNock Asset State Room** to the cloud or any remote server.

---

## 1. System Overview

```
                      INTERNET / USER
                            │
                            ▼
              ┌───────────────────────────┐
              │    Nginx (Port 80/443)    │  (or Cloud Load Balancer / Fly.io / Caddy)
              │    - Serves SPA assets    │
              │    - Proxies /v1/ to API  │
              └─────────────┬─────────────┘
                            │
               ┌────────────┴────────────┐
               ▼                         ▼
     ┌───────────────────┐     ┌───────────────────────┐
     │  React Dashboard  │     │   Ingestion Worker    │ (Rust Daemon, Port 8080)
     │  (Vite Static)    │     │   - Alchemy JSON-RPC  │
     └───────────────────┘     │   - Dynamic Strategy  │
                               └───────────┬───────────┘
                                           │
                                           ▼
                               ┌───────────────────────┐
                               │  PostgreSQL Database  │ (Port 5432)
                               │  - Snapshots table    │
                               │  - JSONB metrics data │
                               └───────────────────────┘
```

The system consists of three components:
1. **PostgreSQL Database** — Stores immutable historical snapshots (with JSONB payload, state hash, and timestamps).
2. **Ingestion Worker** (`nocknock-ingestion-worker`) — High-performance Rust binary that polls Base mainnet via Alchemy every 5 minutes, computes derived strategic metrics, and exposes the REST API.
3. **Frontend Dashboard** — Static React/Vite web application served via Nginx with reverse proxy to `/v1/`.

---

## 2. Environment Variables & Secrets

Configure these environment variables in your cloud provider:

| Variable | Description | Example / Default | Required |
|:---|:---|:---|:---:|
| `DATABASE_URL` | PostgreSQL connection string | `postgresql://user:pass@host:5432/nocknock` | **Yes** |
| `APP_DATABASE_URL` | Config prefix override for DB | Same as `DATABASE_URL` | Optional |
| `APP_PORT` / `PORT` | Worker HTTP listen port | `8080` | Optional (default 8080) |
| `APP_ALCHEMY_API_KEYS` | Comma-separated Alchemy API keys | `alch_ZE5FcqyTa3z3ZhhqQQbWK` | **Yes** |
| `APP_TRACKED_WALLETS` | Wallet address to track on Base | `0xeE114cC97eC5adeB34bA5645e315B497D8487a45` | **Yes** |
| `APP_SYNC_WINDOW_SECONDS`| Ingestion polling interval | `300` (5 minutes) | Optional |
| `VITE_API_BASE` | Base URL for frontend API calls | `/v1` (via Nginx proxy) or `http://api.domain.com/v1` | Optional |

---

## 3. Deployment Methods

### Option A: One-Click Docker Compose (Simplest for VPS)
Suitable for DigitalOcean Droplet, Hetzner Cloud, Linode, or AWS EC2 ($5–$10/mo).

1. **SSH into your server**:
   ```bash
   ssh root@your-server-ip
   ```

2. **Clone the repository**:
   ```bash
   git clone https://github.com/your-username/nocknock.git /opt/nocknock
   cd /opt/nocknock
   ```

3. **Verify configuration**:
   Ensure `docker-compose.yml` has your desired database credentials and ports.

4. **Launch all services**:
   ```bash
   docker compose up -d --build
   ```

5. **Verify health**:
   ```bash
   curl http://localhost:8080/health
   # Returns: {"status":"ok","ingestion_lag_seconds":...}
   ```
   Open `http://your-server-ip:3000` in your browser.

---

### Option B: Fly.io (Zero-DevOps Serverless Containers)

Fly.io runs containers close to users with built-in HTTPS and automatic TLS.

1. **Install Fly CLI & Authenticate**:
   ```bash
   curl -L https://fly.io/install.sh | sh
   fly auth login
   ```

2. **Create a Managed Postgres Cluster**:
   ```bash
   fly postgres create --name nocknock-db --region iad --initial-cluster-size 1 --vm-size shared-cpu-1x --volume-size 10
   ```

3. **Deploy Ingestion Worker**:
   In `ingestion-worker/`:
   ```bash
   cd ingestion-worker
   fly launch --no-deploy --name nocknock-api
   fly postgres attach nocknock-db
   fly deploy
   ```

4. **Deploy Frontend**:
   In `frontend/`:
   ```bash
   cd ../frontend
   fly launch --name nocknock-web
   fly deploy
   ```

---

### Option C: Railway or Render (GUI-Driven Deployment)

1. **Fork/Push repository** to GitHub.
2. In **Railway** / **Render**:
   - Create a **PostgreSQL Database** service.
   - Create a **Web Service** for `ingestion-worker`:
     - Root directory: `ingestion-worker`
     - Dockerfile: `Dockerfile`
     - Environment variable: `DATABASE_URL` linked to the PostgreSQL service.
     - Port: `8080`
   - Create a **Static Site** or **Web Service** for `frontend`:
     - Root directory: `frontend`
     - Dockerfile: `Dockerfile`
     - Port: `80`

### Option D: Rootless Podman Quadlets (Internal Hosts, No Public Exposure)

For a LAN-only host you own. Services run as systemd user units under your account, start
at boot and survive logout.

1. **One-time host setup** (needs sudo on the host):
   ```bash
   sudo apt install podman
   ```

2. **Deploy from your checkout** (needs `ingestion-worker/config.yaml` with your Alchemy key):
   ```bash
   deploy/podman/deploy.sh <host>
   ```
   The script ships the working tree minus gitignored files, builds both images on the
   host, stores `config.yaml` and a generated database password as Podman secrets,
   installs the quadlets into `~/.config/containers/systemd/` and restarts the stack.
   Re-run it to upgrade; the database volume and password are kept. Upgrades are forward-only: a build older than the newest migration already applied will not start (see AGENTS.md section 13).
   Any change to `config.yaml` reaches the host only through this step, because the
   worker reads the stored secret. A ladder rung deposited in the Uniswap app needs no
   such change since v0.9.0: the worker finds the new position NFT on-chain and tracks
   it from the database (a "Found on-chain" block shows it, with one tap when its range
   is not exactly the suggested rung's). A `role: ladder` entry in `config.yaml` (#167)
   still works and wins over a database row for the same NFT.

3. **Endpoints**: dashboard on `http://<host>:3000`, API and HTTP MCP on
   `http://<host>:8081` (host port 8080 is left free). PostgreSQL is reachable only
   inside the `nocknock` container network.

4. **Operate**:
   ```bash
   systemctl --user status nocknock-db nocknock-worker nocknock-frontend
   journalctl --user -u nocknock-worker -f
   ```

5. **The database is disposable.** Nothing here is a backup, and none is installed. The
   wallet and the chain are the record: after losing the database, start fresh with the
   latest release and your `config.yaml`. To restore an accumulation plan's progress, set
   `accumulation_plan.starts_at` to its real start. From v0.6.0 the worker then finds each
   buy since that time and offers it for confirmation on the dashboard; recording each
   buy's transaction hash again works too. Receipts are re-verified on-chain either way.

6. **Point a local MCP client at the deployment** by setting `NOCKNOCK_API_URL` for the
   stdio server (it defaults to `http://127.0.0.1:8080`):
   ```json
   { "mcpServers": { "nocknock": { "command": "./dist/nocknock-mcp", "env": { "NOCKNOCK_API_URL": "http://<host>:8081" } } } }
   ```

7. **After repositioning liquidity**, update the `positions:` list in `config.yaml` and
   make sure the entry flagged `is_price_source: true` is a pool that still has active
   liquidity; the worker refuses to publish a price from an empty pool.

8. **On your phone** (home-screen install, notifications, optional HTTPS): see
   [section 7](#7-on-your-phone-install-notifications-https-opt-in). A default deploy
   installs none of the HTTPS parts.

---

## 4. Reverse Proxy & SSL (HTTPS) with Caddy

If deploying on a VPS, use Caddy for automated Let's Encrypt SSL:

```caddyfile
# /etc/caddy/Caddyfile
state.yourdomain.com {
    reverse_proxy localhost:3000
}

api.yourdomain.com {
    reverse_proxy localhost:8080
}
```
Reload Caddy:
```bash
sudo systemctl reload caddy
```

This section is for a public server with a real domain. For a LAN-only host, where no
public certificate authority can vouch for the name, see
[section 7.3](#73-https-on-the-lan-opt-in).

---

## 5. Database Maintenance

1. **No backups.** The database is disposable; the wallet and the chain are the record
   (operator decision 2026-11-14, issue #96 closed as not planned).

   **After a database loss (v0.9.0).** Positions tracked from the chain are found again:
   the first cycle reads the wallet's position-NFT transfers and lists every position it
   finds, with its value, as found and not counted. From the next cycle one whose pool and
   ticks are exactly a suggested rung's is tracked by itself, with its mint as the
   baseline; any other is tracked with one tap. What is lost with the database is the
   taps themselves (a position tracked or set aside by hand is offered again) and the
   snapshot history.

   **Going back to a release older than v0.9.0.** Two things stop it. sqlx refuses to
   start a build that lacks migration `20261121000013` (AGENTS.md section 13). And an
   older build does not read the `tracked_positions` table: the wallet's USDC is lower by
   what the rungs hold, the rungs are in no total, and nothing says so. Before running an
   older build, read `GET /v1/positions/found` and add each row's `config_entry` under
   `positions:` in `config.yaml` (it carries the NFT id, pool, ticks, role, rung and
   `deposit_tx`), redeploy the secret, and only then remove the migration row. The
   ladder card's plan is worked out from the tracked rungs; the database keeps only what
   each rung was deposited with and the most it held (`tracked_positions`). A rung
   left out of `config.yaml` this way is a rung the older card offers again: do not
   deposit from an older build's card until every row is copied.

2. **The wallet's transactions (v0.13.0, #56).** Migration
   `20261224000015_wallet_transactions` adds the tables. They fill only when a signed-in
   viewer presses READ TRANSACTIONS on the WALLET TRANSACTIONS card (#232), the last one on
   the dashboard and low on the phone page (`/?view=lite`). No cycle fills them, and no
   request has to be made by hand. The card shows the state per year, signed in or not:
   amber is missing or not checked, and there is no overall "complete". What follows is what
   the card reads: the button sends `POST /v1/history/backfill`, and the figures are
   `GET /v1/history/status`.

   - Each tap starts no request after 240 seconds. "What is left" on the card (the answer's
     `read.stopped`, then the status's `last_error`) says in words
     what is left: hashes not stored, a category the node refused, missing nonces, a check
     that could not be made, a second listing that is due. Tap again, a minute or more
     apart, until the card says that the last read named nothing more to ask for (null in the
     API). A read runs on when the page is closed; the card says so and shows the words once
     it ends. If a tap changes nothing, the words
     name something another tap cannot fix. A hash, a nonce, a balance or a page of the
     index the node keeps refusing stays named and holds up nothing else. What the index
     listed before a page was refused, or before HTTP 429 or the time limit, is stored or
     named in `not_stored`.
   - The card's date and block are those of the last read that reached the chain, and the open
     year is headed with that date. A tap whose first request the node refused, or did not
     answer, changes neither: the card adds "A later try did not reach the chain", marks
     the year's "Checked to" in amber, and "What is left" says when and why. The card asks for the status again by itself: every
     10 seconds while a read runs, every 5 minutes otherwise, on coming back to the page and
     after a sign-in.
   - A hash the index listed once and then no longer is asked for directly. Only when two
     reads found no receipt for it, and its block without it, does a read stop waiting; the
     year's `not_on_chain` names it. Later reads still ask for its receipt, and it leaves
     `not_on_chain` if it is stored after all.
   - That is not a proof. Then look at every UTC year on the card: "Sent by the wallet" must
     be "All accounted for" or "Nothing was sent" (`nonces.none_missing` true), and "ETH"
     must be "Explained, to the wei" (`eth.unexplained_wei` `"0"`). Both are
     null while the account was not read up to the year's last block, and the text names the
     blocks not checked. The count and the balance are read apart: one can be ahead. `not_proved` names what no check covers.
   - A closed year is listed twice, because the index can be behind the chain. The second
     listing counts from one day after the year ended: 2026 needs a tap after
     2027-01-02 00:00 UTC. `listed_again` says whether it was done.
   - `GET /v1/history/transactions` lists them. Neither GET asks the node for anything.
   - Receipts are stored whole. The size of a full history has not been measured.
   - After a database loss, the same taps bring everything back.

   `wallet_history.first_year` in `config.yaml` sets the year read first (2026 when unset).
   A year before Base began (2023) or after the current one is refused in words.

3. **Deduplication Safeguard**:
   The ingestion worker includes built-in deduplication. If on-chain balances and pool reserves do not change between intervals, `store_snapshot` refreshes the `generated_at` timestamp on the active record rather than inserting redundant rows. Storage footprint remains under 50 MB/year.

---

## 6. Operational Monitoring & Runbook

* **Liveness Probe**: `GET /health` returns HTTP 200 with `status: "ok"` and `ingestion_lag_seconds`.
* **Schedule and its cost**: a full cycle is about 170 RPC requests (about 4,400 Alchemy compute units; measured 2026-12-05). The worker ticks every `idle_sync_window_seconds` (1800) while nobody is looking and every `sync_window_seconds` (300) while a signed-in viewer is on screen. A tick first makes two cheap requests (the wallet's transaction count, the NOCK token's transfers since the last full cycle); when neither changed the snapshot stands and the cycle is skipped. A standing snapshot is read in full anyway once it is `idle_sync_window_seconds` old with a viewer present, `quiet_full_read_seconds` (86400) old otherwise: the ETH and AERO prices are not part of the cheap check. `/health` reports `viewer_present`, `last_quiet_check_at` and the windows.
* **Signing in**: `POST /v1/session/challenge {"address"}` answers a text; the wallet signs it (`personal_sign`; no transaction); `POST /v1/session/verify {"address","nonce","signature"}` answers a token. Only a wallet in `tracked_wallets` can sign in. The token (sent as `Authorization: Bearer`) lasts 30 days from its last use and survives a restart (table `viewer_sessions`, which holds its SHA-256). `POST /v1/presence` with the token, about once a minute while on screen, is the heartbeat; `POST /v1/session/end` signs out. A phone app uses the same four calls.
* **Force Manual Ingest**: `POST /v1/ingest` with a signed-in viewer's token runs a full cycle now (401 `SIGN_IN_REQUIRED` without one). Each cycle first looks for new position NFTs in the wallet (v0.9.0); the dashboard's Refresh now and CHECK NOW buttons are this call.
* **Positions found on-chain**: `GET /v1/positions/found` returns the latest check (status, how far back the transfers were read, what is found and not counted) and the rows tracked from the database.
* **Logs Inspection**:
  ```bash
  # Docker Compose
  docker compose logs -f worker

  # Systemd / Bare Metal
  journalctl -u nocknock-worker -f
  ```

---

## 7. On Your Phone: Install, Notifications, HTTPS (opt-in)

For the Podman deployment (Option D). Three separate parts; each is off until you turn
it on. The full guide, with the trade-offs and a precise list of what has and has not
been tested, is
[`docs/kb/how-to-phone-install-notifications-tls.md`](docs/kb/how-to-phone-install-notifications-tls.md).
None of this has been tried on a real phone or on the host yet.

### 7.1 Install on a phone

The dashboard ships a web app manifest, icons and the iOS and Android home-screen tags.
Nothing to configure.

1. On the phone, on the same network, open `http://<host>:3000/?view=lite`.
2. iPhone: Safari, Share, "Add to Home Screen". Android: Chrome, ⋮, "Add to Home screen".
3. Open it from the home screen: it opens the Lite cockpit.

- Android installs a web app only from an HTTPS address. Over plain HTTP it adds a
  bookmark that opens in a browser tab (see 7.3).
- There is no service worker. Nothing is cached, so the app never shows an old snapshot
  as live, and it does not open away from the LAN.
- The Lite cockpit's DIRECTIVE card says whether the page is live. `NOT LIVE · last read
  12m ago` means the numbers below it are that old. If the phone leaves the LAN with the
  app open, the card reads `NOT LIVE · Worker unreachable: …` after the next poll (10 s),
  and it reads the worker again when the app returns to the foreground.

### 7.2 Notifications

The worker pushes a message when the directive changes between two cycles, when an
accumulation plan completes, and when spot reaches the top of the price-source range (a
range exit; pushed even under a floor lock or a due tranche, where the directive does
not change). It does not push when spot falls back into the range unless that changes
the directive, and a failed ingestion cycle pushes nothing. It is off until
`ingestion-worker/config.yaml` has a `notifications:` block. Set one channel or several.

**Telegram**

```yaml
notifications:
  telegram_bot_token: "123456789:AAExampleExample"
  telegram_chat_id: "123456789"
  cockpit_url: "http://<host>:3000/?view=lite"
```

1. In Telegram, message **BotFather**, send `/newbot`, and follow it. The token it
   gives you is `telegram_bot_token`.
2. Open a chat with your new bot and send it any message.
3. `curl -s "https://api.telegram.org/bot<token>/getUpdates"`: in the answer,
   `result[0].message.chat.id` is `telegram_chat_id`.

**Pushover**

```yaml
notifications:
  pushover_token: "your-application-api-token"
  pushover_user: "your-user-key"
  cockpit_url: "http://<host>:3000/?view=lite"
```

1. Create an account at pushover.net and install the Pushover app on the phone.
2. **Your User Key**, on the website's front page after login, is `pushover_user`.
3. **Create an Application/API Token** gives the **API Token/Key**: `pushover_token`.

`pushover_user_key`, the name the example used until v0.5.3, is read when
`pushover_user` is not set. A config with both loads, and `pushover_user` is used.

**Webhook**: `webhook_url: "https://…"` receives `POST {"text": "…"}`.

**Hermes** (#192)

If a Hermes Agent already runs with Telegram connected, NockNock can push through it
instead of through a bot of its own. NockNock posts each message to one route on Hermes's
webhook adapter; the route delivers the text to Telegram as it is, with no model run.
Both keys are needed; with one of them set the channel reports `incomplete`.

```yaml
notifications:
  hermes_webhook_url: "http://<host>:<port>/webhooks/nocknock"   # the full route URL
  hermes_webhook_secret: "<the route's secret>"
  cockpit_url: "http://<host>:3000/?view=lite"
```

What NockNock sends, per message:

- `POST <hermes_webhook_url>` with the JSON body
  `{"event_type": "nocknock", "delivery_id": "nocknock-<uuid v7>", "text": "…"}`, plus
  `"cockpit_url": "…"` when `cockpit_url` is set. `text` is the same message the other
  channels get; it already ends with the cockpit link (`→ …`) when `cockpit_url` is set.
- `X-Webhook-Timestamp`: Unix seconds from the worker's clock.
- `X-Webhook-Signature-V2`: the lowercase hex HMAC-SHA256 of `<timestamp>.<raw body>`
  under `hermes_webhook_secret` (Hermes's generic V2 scheme). The body-only V1 header is
  never sent; Hermes rejects it.
- `X-Request-ID`: the `delivery_id` again. Hermes keys its one-hour duplicate cache on
  this header, so every message gets its own.

The secret signs the post and is never sent, logged or returned.

*On Hermes: the adapter and the route.* Hermes's own docs (`hermes-agent`,
`website/docs/user-guide/messaging/webhooks.md`) are the reference. Enable the adapter in
Hermes's environment (`~/.hermes/.env`, or the pod's env from a Kubernetes Secret):

```bash
WEBHOOK_ENABLED=true
WEBHOOK_PORT=8644                 # the default
WEBHOOK_SECRET=<openssl rand -hex 32>
```

Then add the route to Hermes's `config.yaml`. It sets no `secret` of its own, so it uses
the adapter's `WEBHOOK_SECRET` from the environment, and no secret is written into a
config file that may be committed. (If other routes also fall back to `WEBHOOK_SECRET`,
they share it; give NockNock its own with the dynamic route below instead.)

```yaml
platforms:
  webhook:
    enabled: true
    extra:
      port: 8644
      routes:
        nocknock:
          signature: generic        # only X-Webhook-Signature-V2 + X-Webhook-Timestamp
          events: ["nocknock"]      # NockNock's event_type
          deliver: telegram         # Hermes's Telegram home channel, unless deliver_extra.chat_id is set
          deliver_only: true        # the rendered prompt is the message: no agent run, no cost
          prompt: "{text}"          # NockNock's text, cockpit link included
          mirror_to_session: true   # a reply in Telegram has the alert in context
```

Keep the prompt `"{text}"`. Hermes leaves a template key that is missing from the payload
as the literal `{key}`, so `"{text}\n{cockpit_url}"` would print `{cockpit_url}` whenever
`cockpit_url` is not set; the link is in `text` already.

Or create the route at runtime, with no Hermes restart and a secret of its own:

```bash
hermes webhook subscribe nocknock \
  --signature generic \
  --events "nocknock" \
  --deliver telegram \
  --deliver-only \
  --prompt "{text}" \
  --mirror-to-session \
  --description "NockNock alerts"
```

It prints the route URL and a masked secret; the full secret is stored in Hermes's
`~/.hermes/webhook_subscriptions.json` (pass `--secret` to choose it). Either way, copy
the secret into NockNock's `config.yaml` only, never into git.

*The network path (outside this repo).* The worker runs in rootless Podman on the host,
and Hermes runs in k3s on the same host. The worker needs a LAN-only path to Hermes's
port 8644: for example a NodePort Service for the webhook port, kept off the internet by
the host firewall, or an internal Gateway route. That change belongs in the Hermes
HelmRelease, not in NockNock. The adapter must listen on an address the Service reaches
(`host` in its settings; in a pod that is `0.0.0.0`, which is allowed because the route
has a secret). `hermes_webhook_url` is then that path plus `/webhooks/nocknock`. From
inside the worker container, check it answers before configuring NockNock:
`curl -s http://<host>:<port>/health` should print `{"status": "ok", "platform": "webhook"}`.
On Hermes's side, `hermes webhook test nocknock --payload '{"event_type": "nocknock", "text": "route test"}'`
checks the route and the Telegram delivery without NockNock.

*Reading the outcome.* The test route reports `Hermes: accepted` when Hermes answered
2xx with `"status": "delivered"`. `HTTP 404` means an unknown route or a signature Hermes
rejected (Hermes answers both the same way): check the route name in the URL, the secret,
`signature: generic`, and that the two clocks agree within 300 s. `HTTP 502` means Hermes
could not deliver to Telegram; `HTTP 429` is Hermes's per-route rate limit (30 a minute by
default). A 2xx answer of `ignored` (a route filter) or `duplicate` is reported as failed.

*What goes through.* The same pushes as every other channel: directive changes, a plan
completing, a range exit, a tracked position closing, and the bet field's level crossings
(#196). Telegram bot chats are not end-to-end encrypted, and with `mirror_to_session` the
text also enters Hermes's chat history, so nothing secret is ever sent: no key, no seed,
no token, only what the dashboard already shows.

Then deploy (`deploy/podman/deploy.sh <host>`) and test:

```bash
curl -s http://<host>:8081/v1/notifications/status         # which channels are configured
curl -s -X POST http://<host>:8081/v1/notifications/test   # send one message labelled TEST
```

or press **SEND TEST NOTIFICATION** on the dashboard (last panel) or the Lite cockpit
(bottom card). Each channel is reported as `delivered`, `failed` with the provider's
reason, `incomplete` (half a channel is set) or `not_configured`. `delivered` means the
provider accepted the message. With no channel configured the route says so and sends
nothing. Tokens are never logged or returned. Test sends are limited to one per 30 s.

Keep credentials in `config.yaml` only (gitignored; stored on the host as the Podman
secret `nocknock-config`). `config.yaml.example` is the base layer of every deployment's
config, so nothing real belongs in it.

### 7.3 HTTPS on the LAN (opt-in)

```bash
NOCKNOCK_TLS=1 NOCKNOCK_TLS_NAMES="<host> <host-ip>" deploy/podman/deploy.sh <host>
```

This installs one more rootless quadlet, `nocknock-tls`: a Caddy container with its own
private certificate authority, serving `https://<host>:3443` in front of the dashboard.
No `sudo`, no privileged port, and host port 8080 is refused.

| Variable | Meaning | Default |
|:---|:---|:---|
| `NOCKNOCK_TLS` | `1` installs and restarts the proxy; `remove` stops it and removes its quadlet (its CA volume is kept). Unset: the deploy does not touch it. | unset |
| `NOCKNOCK_TLS_NAMES` | Every name or IPv4 address the phone will type, space separated. The certificate covers only these. | the host argument |
| `NOCKNOCK_TLS_PORT` | Host port, 1024 to 65535, not 8080, 3000 or 8081, no leading zero. | `3443` |

A private CA means **each phone must install and trust its root certificate**:
download it from `https://<host>:3443/nocknock-root-ca.crt` (or fetch it with
`deploy/podman/tls/export-root-ca.sh <host>`), compare its SHA-256 fingerprint with the
one the deploy printed, then install it (iPhone: Settings, Profile Downloaded, then
General, About, Certificate Trust Settings; Android: Settings, Security, Encryption &
credentials, Install a certificate, CA certificate).

Know the cost before doing that. The root you install can vouch for **any** website, and
its private key sits in the `nocknock-tls-data` volume on the host. Install it only on
your own devices and remove it when you stop using this. Ports 3000 and 8081 still serve
plain HTTP.

Two alternatives avoid the private root but need accounts that are yours to open, so
they are described in the guide and not built: a tailnet (Tailscale issues a public
certificate and also reaches the dashboard away from home), or a real domain with a
DNS-01 certificate.
