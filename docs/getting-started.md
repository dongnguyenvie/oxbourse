# Getting started

How to run Oxbourse on your own machine or server: the demo, a development setup, the checks and
deployment. What it is and how it works: the [README](../README.md).

## Prerequisites

- Node.js >= 24 (see `.nvmrc`: v24.22.1)
- pnpm 10 (`packageManager` in `package.json`, 10.34.8); run `corepack enable` once so `pnpm` is that version
- Rust 1.99.1 via rustup (`apps/rust-api/rust-toolchain.toml`); it is the MSRV, the same value as `rust-version` in `apps/rust-api/Cargo.toml` (OSS-8). `cargo install cargo-deny --locked` for the dependency gate (SEC-10)
- Docker (for Postgres, Redis, MinIO and Mailpit in dev)

## Run the demo

The exchange runs as one process with a recorded price feed, the market-maker bot and the faucet,
so it needs no exchange account and no chain node. From the repository root:

```bash
docker compose -f docker-compose.dev.yml up -d
pnpm install && pnpm generate
scripts/demo-api.sh                                              # API on :7001
```

[`scripts/demo-api.sh`](../scripts/demo-api.sh) creates `apps/rust-api/.env` if it is missing, turns
on the faucet, the bot and the replay feed, applies the migrations, seeds the database and starts
`oxb_bin_single --mm-bot`. In a second terminal:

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

- **Single process** (`DEPLOY_MODE=single`): `oxb_bin_single`, built by
  [`deploy/Dockerfile.demo`](../deploy/Dockerfile.demo). Run exactly one replica.
- **Cluster** (`DEPLOY_MODE=cluster`): `CACHE_DRIVER`, `PUBSUB_DRIVER` and `QUEUE_DRIVER` must be
  `redis` with `REDIS_URL` set, and `EVENTLOG_DRIVER` must be `jetstream` with `NATS_URL`; the
  process refuses to start otherwise (EXC-21, EXC-26). The matching service also needs `S3_BUCKET`,
  `S3_ACCESS_KEY_ID` and `S3_SECRET_ACCESS_KEY` for its snapshots (EXC-24). Run any number of
  `oxb_bin_api --worker=false` and `oxb_bin_worker`, plus `oxb_bin_matching`,
  `oxb_bin_ledger_writer`, `oxb_bin_risk` and `oxb_bin_marketdata`; `oxb_bin_mm_bot` is optional.
  Binary rounds and the wallet's chain jobs run in the worker.

[`apps/rust-api/Dockerfile`](../apps/rust-api/Dockerfile) builds the API, worker and CLI binaries,
and [`deploy/Dockerfile.web`](../deploy/Dockerfile.web) the web app (set
`NUXT_PUBLIC_API_ENDPOINT`, and `NUXT_PUBLIC_USE_SSL=true` behind TLS).

[`docker-compose.full-dev-deploy.yaml`](../docker-compose.full-dev-deploy.yaml) with
`.env.deploy.example` runs that API image as `api` and `worker` (a `migrate` service applies the
sqlx migrations first) with Postgres and Redis, e.g. as a Portainer stack. It does not yet set up
JetStream or the engine processes, so as it stands it does not meet the cluster requirements above:
add them before using it. The production hosting decision belongs to the launch milestone.

Before running for anyone else: use your own secrets, a remote signer (`SIGNER=remote`; production
refuses the mock) and read the disclaimer in the [README](../README.md).
