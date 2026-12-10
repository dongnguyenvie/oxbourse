# Getting started

How to run Oxbourse on your own machine or server: the demo, a development setup, the checks and
deployment. What it is and how it works: the [README](../README.md).

## Prerequisites

- Node.js >= 24 (see `.nvmrc`: v24.22.1)
- pnpm 10 (`packageManager` in `package.json`, 10.34.8); run `corepack enable` once so `pnpm` is that version
- Rust 1.99.1 via rustup (`apps/rust-api/rust-toolchain.toml`); it is the MSRV, the same value as `rust-version` in `apps/rust-api/Cargo.toml` (OSS-8). `cargo install cargo-deny --locked` for the dependency gate (SEC-10)
- Docker (for Postgres, Redis, NATS, MinIO and Mailpit in dev)

## Run the demo

The exchange runs as one process with a recorded price feed, the market-maker bot and the faucet,
so it needs no exchange account and no chain node. From the repository root:

```bash
docker compose -f docker-compose.dev.yml up -d
pnpm install && pnpm generate
scripts/demo-api.sh                                              # API on :7001
```

[`scripts/demo-api.sh`](../scripts/demo-api.sh) creates `apps/rust-api/.env` if it is missing, turns
on the faucet, the bot and the replay feed, keeps the engines' log on the local NATS JetStream (so
you can stop it and run it again), applies the migrations, seeds the database and starts
`oxb_bin_single --mm-bot`. If a database was used with the in-memory log (`EVENTLOG_DRIVER=memory`,
what `pnpm dev` runs) and its orders no longer fill, reset the dev data:
`docker compose -f docker-compose.dev.yml down -v`. In a second terminal:

```bash
NUXT_PUBLIC_API_ENDPOINT=localhost:7001 pnpm --filter web dev    # :3001
```

Open <http://localhost:3001>, create an account with an email and a password, and use
**Wallet → Top up (demo)** for test funds. For the admin console (`/admin`), set `ADMIN_EMAIL` and
`ADMIN_PASSWORD` (12 characters or more) when you run the script.

### The whole stack in Docker

```bash
docker compose up --build
```

[`docker-compose.yml`](../docker-compose.yml) builds the single-process image and starts it in paper
mode with replayed prices and the bot, with Postgres, Redis, NATS JetStream, MinIO and Mailpit. The
API is on <http://localhost:7001>, Grafana on <http://localhost:3000>, Prometheus on
<http://localhost:9090>. It does not start the web app. Its credentials are throwaway values for
localhost only.

### Record the demo video

Needs ffmpeg and `psql`; the steps are in [`scripts/demo-video`](../scripts/demo-video/README.md).

```bash
pnpm demo:video
```

## Setup

```bash
pnpm run setup                   # `pnpm setup` is a built-in pnpm command
```

`scripts/setup.mjs` copies the `.env.example` files, starts the dev services from
`docker-compose.dev.yml`, installs dependencies, runs `pnpm generate` (core and email
builds, the mail templates, `apps/rust-api/openapi.yaml`, the web service layer),
applies the sqlx migrations and seeds the local database. Or step by step:

```bash
cp apps/rust-api/.env.example apps/rust-api/.env
docker compose -f docker-compose.dev.yml up -d
pnpm install
pnpm generate
pnpm --filter rust-api db:migrate
pnpm --filter rust-api seed
```

Dev services:

| Service  | Address                 | Credentials                     |
| -------- | ----------------------- | ------------------------------- |
| Postgres | `localhost:5432`        | `user` / `password`, db `oxbourse` |
| Redis    | `localhost:6379`        | none                            |
| NATS JetStream | `localhost:4222`  | none                            |
| Mailpit  | SMTP `localhost:1025`, inbox `localhost:8025` | none                  |

Redis serves the Redis drivers: the cache, pub/sub and queue of the API run in memory unless
`CACHE_DRIVER`, `PUBSUB_DRIVER` and `QUEUE_DRIVER` say `redis` (ENG-587, `docs/rust-api-architecture.md`). Point
`apps/rust-api/.env` at the rest: `DATABASE_URL=postgresql://user:password@localhost:5432/oxbourse?sslmode=disable`.
Every API variable is documented in [`apps/rust-api/.env.example`](../apps/rust-api/.env.example).

### Object storage (local MinIO)

Files go to the local MinIO started by `docker-compose.dev.yml` (S3 API `http://localhost:9000`,
console `http://localhost:9001`, `minioadmin` / `minioadmin`, dev only), bucket `oxbourse-files`
(private: every read goes through a signed URL). `apps/rust-api/.env.example` already holds these
values. Any S3-compatible store (AWS S3, Cloudflare R2, your own MinIO) works in production through
the `S3_*` variables, whose values come from your secret store, never from the repo.

## Development

```bash
pnpm dev                         # all apps

pnpm --filter rust-api dev       # :7001, API docs at /docs, contract at /openapi.yaml
pnpm --filter web dev            # :3001
pnpm --filter @repo/specs dev    # :3002 spec hub
```

## Checks

No `build` and no tests in feature work (tests only in test tickets). Before a commit:

```bash
pnpm format && pnpm format:check
pnpm gates:rust                  # the gates of the Rust API (fmt, clippy, check, structure, names, format)
pnpm --filter web check-types
pnpm typecheck:all               # all typechecks plus the lockfile, generated code, i18n, API-client, deps, errors and Rust gates
pnpm lint:names                  # kebab-case file and folder names
```

Which other gate a change needs (i18n, spec, docs, generators): [`workflow.md`](workflow.md).

## Deploy

Two modes, compared in the [README](../README.md#deploy-and-scale).

### Single process

`DEPLOY_MODE=single`: `oxb_bin_single`, built by
[`deploy/Dockerfile.demo`](../deploy/Dockerfile.demo). Run exactly one replica.

### Cluster

`DEPLOY_MODE=cluster`: one process per service, on one Redis, one NATS JetStream, one S3-compatible
store and one Postgres.
[`docker-compose.full-dev-deploy.yaml`](../docker-compose.full-dev-deploy.yaml) runs all of it from
the image of [`apps/rust-api/Dockerfile`](../apps/rust-api/Dockerfile):

```bash
cp .env.deploy.example .env.deploy
docker compose -f docker-compose.full-dev-deploy.yaml --env-file .env.deploy up -d --build
curl http://localhost:7001/readyz
```

The first build compiles every binary in release mode. If the Docker VM runs out of memory doing
that (10 GB shared with other containers is not enough), set `CARGO_BUILD_JOBS=3` in `.env.deploy`.
The single-process image and the web image take the same arg (default `4`): `docker build --build-arg CARGO_BUILD_JOBS=3 -f deploy/Dockerfile.demo .`

| Service | Binary | What it does |
| --- | --- | --- |
| `migrate`, `seed` | `oxb_bin_cli` | One-shot: migrations, then markets, legal documents and the first admin |
| `api` | `oxb_bin_api --worker=false` | HTTP and WebSocket |
| `worker` | `oxb_bin_worker` | Queue jobs, schedules, projections, binary rounds, copy trading, the wallet's chain jobs |
| `matching-0`, `matching-1` | `oxb_bin_matching` | Order books, one process per shard group (`MATCHING_0_SHARDS`, `MATCHING_1_SHARDS`) |
| `ledger-writer` | `oxb_bin_ledger_writer` | Spot settlement |
| `risk` | `oxb_bin_risk` | Mark price, funding, liquidation |
| `marketdata` | `oxb_bin_marketdata` | Price feeds into the index |
| `mm-bot` | `oxb_bin_mm_bot` | Optional market maker (`COMPOSE_PROFILES=mm`, `MM_ENABLED=true`) |

`oxb_bin_binary` and `oxb_bin_wallet` are not in the image or the compose file: they only idle, and
their work runs in the worker.

[`.env.deploy.example`](../.env.deploy.example) documents every variable. As copied it is a
production setup, which will not start until you give it secrets and a remote signer. To try the
cluster on your own machine, set `APP_ENV=staging` and `SIGNER=mock`, uncomment the demo block at the
end (faucet, replayed prices, market-maker bot) and fill in the secrets; then sign up through the API
or a web app pointed at it.

A process refuses to start in cluster mode unless `CACHE_DRIVER`, `PUBSUB_DRIVER` and `QUEUE_DRIVER`
are `redis` with `REDIS_URL` set and `EVENTLOG_DRIVER` is `jetstream` with `NATS_URL` (EXC-21,
EXC-26); matching also needs `S3_BUCKET`, `S3_ACCESS_KEY_ID` and `S3_SECRET_ACCESS_KEY` for its
snapshots (EXC-24). The compose file sets these.

The web app is a separate image, [`deploy/Dockerfile.web`](../deploy/Dockerfile.web) (set
`NUXT_PUBLIC_API_ENDPOINT`, and `NUXT_PUBLIC_USE_SSL=true` behind TLS). The production hosting
decision belongs to the launch milestone.

Before running for anyone else: use your own secrets, a remote signer (`SIGNER=remote`; production
refuses the mock) and read the disclaimer in the [README](../README.md).
