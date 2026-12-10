# Oxbourse

Oxbourse is an open-source crypto exchange you can host yourself, written in Rust and TypeScript:
a **spot** order book, **USDT-M perpetual futures**, **binary options** (Up/Down rounds) and **copy
trading**, all on one double-entry ledger, with a market-maker bot, a demo faucet and an admin
console. On-chain deposits and withdrawals run on the **EVM Sepolia testnet** only.

> **Disclaimer.** Oxbourse is for education and self-hosting. It is not a custodial service, not
> financial advice, and ships for testnets only. Binary options are restricted or illegal in many
> jurisdictions; whoever runs an instance is responsible for licensing and compliance where it
> runs. The software is provided "as is", without warranty (see the MIT licence).

## Demo

[![Watch the Oxbourse demo video](docs/media/oxbourse-demo-poster.jpg)](docs/media/oxbourse-demo.mp4)

**[Watch the 2-minute video](docs/media/oxbourse-demo.mp4)**: sign-up, faucet, spot, futures, binary
options, copy trading, wallet and admin. English captions are on screen; subtitles are also in
[English](docs/media/oxbourse-demo.vtt) and [Vietnamese](docs/media/oxbourse-demo.vi.vtt). There is a
short [phone-sized clip](docs/media/oxbourse-demo-mobile.mp4) too. Everything in it is test data.

![Spot trading preview](docs/media/oxbourse-demo.gif)

| Home | Spot |
| --- | --- |
| ![Landing page with live markets](docs/media/screenshots/home.jpg) | ![Spot chart, order book and order form](docs/media/screenshots/spot.jpg) |
| **Futures** | **Binary options** |
| ![Open futures position with mark price and PnL](docs/media/screenshots/futures.jpg) | ![Binary round with a stake placed](docs/media/screenshots/binary.jpg) |
| **Copy trading** | **Wallet** |
| ![Lead trader leaderboard](docs/media/screenshots/copy-trading.jpg) | ![Balances per wallet](docs/media/screenshots/wallet.jpg) |
| **Admin ledger** | **On a phone** |
| ![A member's balances and ledger entries in the admin console](docs/media/screenshots/admin-ledger.jpg) | <img src="docs/media/screenshots/mobile-spot.jpg" alt="Spot trading on a phone" width="240"> |

## Features at a glance

| Area | What you get |
| --- | --- |
| **Spot** | Central limit order book with price-time priority; limit (GTC, IOC, FOK, post-only) and market orders, maker and taker fees |
| **USDT-M perpetuals** | Leveraged futures with a mark price, funding and liquidation backed by an insurance fund |
| **Binary options** | Up/Down rounds (1 or 5 minutes) with a fixed payout, locked and settled on the index price |
| **Copy trading** | Follow a lead trader's futures positions by fixed amount or ratio, with take-profit, stop-loss and a max-loss stop |
| **Wallet** | Spot, futures, binary and funding balances; Sepolia deposits and withdrawals; a demo faucet for test funds (while it is on, on-chain withdrawals are refused) |
| **Admin console** | Members, markets, withdrawal approvals and the ledger; manual ledger adjustments need a second admin (four-eyes) |
| **Accounts** | Email and password sign-in; emailed one-time codes are optional (`AUTH_EMAIL_CODE_ENABLED`) |
| **Languages** | English (default) and Vietnamese |

Every balance change is a balanced, append-only journal entry in one double-entry ledger, and
amounts are integers or decimals, never floating point.

## Run it locally

There is no hosted site: Oxbourse runs on your machine or your own server. You need Docker,
Node 24, pnpm 10 and Rust 1.99.1 (installed through rustup).

```bash
docker compose -f docker-compose.dev.yml up -d && pnpm install && pnpm generate
scripts/demo-api.sh                                              # API on :7001
NUXT_PUBLIC_API_ENDPOINT=localhost:7001 pnpm --filter web dev    # second terminal, web on :3001
```

Open <http://localhost:3001>, sign up with an email and a password, then use
**Wallet → Top up (demo)**. The demo replays recorded prices, so it needs no exchange account, API
key or chain node. Admin account, full setup, development and deployment:
[`docs/getting-started.md`](docs/getting-started.md).

## Market data

Prices come from **free, public market data**: the trade streams of several major exchanges, over
WebSocket, with no API key.

- The **index price** of a symbol is the weighted median of the sources (equal weights by default).
- A source that has gone quiet (**stale**) or strays too far from the others (**outlier**) is left
  out of that tick.
- A **circuit breaker** freezes the index when sources disagree or the price jumps; whatever depends
  on it (binary settlement, funding, liquidation) pauses until it resets.
- `MARKET_FEED=live` (default) reads the public streams; `MARKET_FEED=replay` plays a recorded file,
  for offline demos.
- The optional **market-maker bot** quotes the spot and perpetual books around the index, so a fresh
  install has liquidity. It is meant for paper and demo use.

The sources are listed in the
[feed adapter table](apps/specs/specs/oxbourse/market-data.md#feed-adapters-feed-adapter-documentation);
review each one's API terms before you enable it. Tuning (`INDEX_FEEDS`, `INDEX_WEIGHTS`,
`INDEX_QUORUM`, `INDEX_STALE_MS`, `INDEX_OUTLIER_BPS`, `INDEX_MAX_JUMP_BPS`, `MARKET_FEED`) is
documented in [`apps/rust-api/.env.example`](apps/rust-api/.env.example).

## Architecture

A Nuxt web app talks to a Rust API. Orders go through an event log to the matching engine; Postgres
holds the ledger and is the system of record.

```mermaid
flowchart TB
    web["Web app (Nuxt)<br/>trading + admin"] <-- "REST + WebSocket" --> api["API (Rust)"]
    sources(["Public exchange trade feeds"]) --> md

    api -- "order commands" --> log[("Event log<br/>NATS JetStream or in memory")]

    subgraph engines["Engines"]
        md["Market data<br/>index price"]
        matching["Matching<br/>shards by symbol"]
        risk["Risk<br/>mark, funding, liquidation"]
        mm["Market-maker bot<br/>(optional)"]
    end

    subgraph writers["Background processing"]
        ledgerw["Ledger writer<br/>spot settlement"]
        worker["Worker<br/>jobs, projections, binary rounds,<br/>copy trading, wallet"]
    end

    log <--> engines
    log --> writers

    api --> pg[("Postgres<br/>accounts, orders, ledger")]
    writers --> pg
    api --> redis[("Redis<br/>cache, queue, pub/sub")]
    matching -- snapshots --> s3[("S3 / MinIO<br/>snapshots, files")]
    worker --> signer["Signer<br/>mock or remote"] --> chain(["EVM Sepolia"])
```

- **API**: one Rust crate per domain module (auth, spot, futures, binary, copy trading, wallet,
  ledger, admin and more). It publishes the OpenAPI contract the web client is generated from.
- **Matching engine**: pure and deterministic, with one order book per symbol. It reads commands
  from the event log and writes events back, so replaying the log rebuilds the same books.
- **Event log**: NATS JetStream, or an in-process log when everything runs in one process.
- **Redis** is optional in a single process (in-memory drivers) and required in a cluster.
- **Signer**: the only component that signs chain transactions. A mock with public test keys is for
  development; production needs a remote signer or KMS.

More detail: [`docs/rust-api-architecture.md`](docs/rust-api-architecture.md) and the
[exchange spec](apps/specs/specs/oxbourse/exchange.md).

## How an order flows

A spot order, from the click to the updated balance:

```mermaid
sequenceDiagram
    participant B as Browser
    participant A as API
    participant P as Postgres
    participant L as Event log
    participant M as Matching shard
    participant S as Ledger writer and projector

    B->>A: Place order (REST)
    A->>A: Check market rules and engine load
    A->>P: One transaction: pending order + hold on funds
    A->>L: Append command
    L->>M: Command, in sequence
    M->>M: Match (price-time priority)
    M->>L: Events: accepted, trades, done
    A-->>B: Accepted or rejected (or "pending" if slow)
    L->>S: Events
    S->>P: Post trade to ledger, release hold, update order
    S-->>B: WebSocket: orders, trades, balances changed
    B->>A: Re-read the new figures
```

If the funds are not there, the hold fails and nothing reaches the engine. Every ledger write has an
idempotency key, so replaying events never pays twice. Public trades, order-book depth and candles
are streamed over the same WebSocket.

**The chain is only at the edges.** Trading, fees, funding and payouts are database entries, never
transactions on chain. The chain is used for:

- **Deposits**: each member gets an address; a watcher follows new blocks and credits the ledger
  after enough confirmations.
- **Withdrawals**: funds are held first, large requests wait for staff approval (two people above a
  higher threshold), then the signer signs and the transaction is broadcast and tracked.
- **Sweeps**: credited deposits are moved to the hot wallet.

## Deploy and scale

| | Single process | Cluster |
| --- | --- | --- |
| For | Demo, development, small install | Production |
| Processes | `oxb_bin_single`: API, workers and engines together (`--mm-bot` adds the bot) | `oxb_bin_api --worker=false`, `oxb_bin_worker`, `oxb_bin_matching`, `oxb_bin_ledger_writer`, `oxb_bin_risk`, `oxb_bin_marketdata`, optionally `oxb_bin_mm_bot` |
| Event log | In memory (default) or JetStream | JetStream (required) |
| Cache, queue, pub/sub | In memory (default) or Redis | Redis (required) |
| Engine snapshots | In memory, or S3 with JetStream | S3-compatible storage |

The whole cluster runs from one compose file:

```bash
cp .env.deploy.example .env.deploy    # fill it in; its last block is a demo setup
docker compose -f docker-compose.full-dev-deploy.yaml --env-file .env.deploy up -d --build
```

```mermaid
flowchart TB
    lb["Load balancer"] --> a1["API"] & a2["API"] & a3["API ..."]
    a1 & a2 & a3 --> bus[("Redis + NATS JetStream")]
    bus --> w["Worker"]
    bus --> m["Matching<br/>shard 0, shard 1, ..."]
    bus --> one["Ledger writer, risk,<br/>market data"]
    a1 & a2 & a3 & w & one --> pg[("Postgres<br/>system of record")]
```

**Scales horizontally**

- **API**: stateless; add replicas behind a load balancer. Each one keeps its own copy of the order
  books for reads and fans market streams out to its own WebSocket clients.
- **Matching**: one process per shard group (the compose file runs two, BTC and ETH).

**Does not**

- **One symbol's order book** has a single writer, which is what keeps matching deterministic.
  `ENGINE_SHARDS` (for example `BTCUSDT=0,ETHUSDT=1`) assigns symbols to shards and each book runs
  on its own thread; change the map only with the engine stopped.
- **Worker, ledger writer, risk and market data** are run as one process each. The worker's queue
  jobs can be shared by several processes, but it also publishes the market streams, which a second
  one would send twice.
- **Postgres** is a single system of record; scale it as you would any Postgres.

When the engine falls behind, the API refuses new orders (`ENGINE_BUSY`) instead of queueing without
limit.

**Docker**

| File | What it is |
| --- | --- |
| [`docker-compose.yml`](docker-compose.yml) | `docker compose up --build`: the exchange API in one process with replayed prices and the bot, plus Postgres, Redis, NATS, MinIO, Mailpit, Prometheus and Grafana (no web app) |
| [`docker-compose.dev.yml`](docker-compose.dev.yml) | Backing services for local development |
| [`docker-compose.full-dev-deploy.yaml`](docker-compose.full-dev-deploy.yaml) | The cluster: one container per service, with Postgres, Redis, NATS JetStream and MinIO (no web app) |
| [`deploy/Dockerfile.demo`](deploy/Dockerfile.demo) | Single-process image |
| [`apps/rust-api/Dockerfile`](apps/rust-api/Dockerfile) | Cluster image: API, worker, engines, market-maker bot and CLI |
| [`deploy/Dockerfile.web`](deploy/Dockerfile.web) | Web app image |

## Repository layout

```
.
├── apps
│   ├── rust-api    # Rust backend: API, workers, engines (crates/{bins,engines,infra,kernel,modules})
│   ├── web         # Nuxt member app and admin console
│   └── specs       # Business and engineering specs, served as a site
├── packages        # shared enums and helpers (core), email templates, tooling
├── docs            # getting started, architecture, workflow, media
├── deploy          # Dockerfiles, Prometheus and Grafana config
└── scripts         # demo, setup, code generators and checks
```

## Stack

| Layer | Technology |
| --- | --- |
| Backend | Rust · axum · utoipa (OpenAPI 3.1) · sqlx |
| Web | Nuxt 4 (Vue 3) · shadcn-vue · Tailwind 4 · Orval |
| Data | PostgreSQL · Redis · NATS JetStream · S3-compatible storage (MinIO in dev) |
| Chain | EVM Sepolia testnet |
| Observability | Prometheus · Grafana · OpenTelemetry |
| Monorepo | Turborepo · pnpm workspaces |

## About the project

Licence: [MIT](LICENSE). Contributing: [CONTRIBUTING.md](CONTRIBUTING.md).
Security reports: [SECURITY.md](SECURITY.md).

- Run, develop and deploy: [`docs/getting-started.md`](docs/getting-started.md)
- Product scope and releases: [`SUMMARY.md`](SUMMARY.md)
- Exchange spec: [`apps/specs/specs/oxbourse/exchange.md`](apps/specs/specs/oxbourse/exchange.md)
- How to work (spec first, generators, gates, commits): [`docs/workflow.md`](docs/workflow.md)
- Where to find what: [`docs/codebase-summary.md`](docs/codebase-summary.md)
- Conventions for coding agents: [`CLAUDE.md`](CLAUDE.md), [`AGENTS.md`](AGENTS.md)
