# Oxbourse

Oxbourse is an open-source, self-hostable crypto exchange in Rust + TypeScript: **binary options**
(Up/Down rounds, the MVP), a **spot** order book and **USDT-M perpetual futures**, with copy
trading, paper trading and a market-maker bot, all on one double-entry ledger. On-chain deposits
and withdrawals run on the **EVM Sepolia testnet** only.

> **Disclaimer.** Oxbourse is for education and self-hosting. It is not a custodial service, not
> financial advice, and ships for testnets only. Binary options are restricted or illegal in many
> jurisdictions; whoever runs an instance is responsible for licensing and compliance where it
> runs. The software is provided "as is", without warranty (see the MIT licence).

Status: specification and plans; the repo is being stripped from its foundation boilerplate
(plan OXB-1). Licence: [MIT](LICENSE). Contributing: [CONTRIBUTING.md](CONTRIBUTING.md).
Security reports: [SECURITY.md](SECURITY.md).

- Product scope and releases: [`SUMMARY.md`](SUMMARY.md)
- Exchange spec: [`apps/specs/specs/oxbourse/exchange.md`](apps/specs/specs/oxbourse/exchange.md)
- Conventions (agent entry point): [`CLAUDE.md`](CLAUDE.md); other agents: [`AGENTS.md`](AGENTS.md)
- How to work (setup, spec first, generators, gates, commits): [`docs/workflow.md`](docs/workflow.md)
- Where to find what: [`docs/codebase-summary.md`](docs/codebase-summary.md)

## Stack

| Layer    | Technology                                                                 |
| -------- | -------------------------------------------------------------------------- |
| API      | Rust · axum · utoipa (OpenAPI 3.1) · sqlx · PostgreSQL                      |
| Web      | Nuxt 4 (Vue 3) · shadcn-vue · Tailwind 4 · Orval: web app, legal pages, admin console |
| Specs    | Markdown spec hub (React + Vite)                                            |
| Storage  | S3-compatible object storage for files (MinIO in dev)                      |
| Monorepo | Turborepo · pnpm workspaces                                                 |

## Structure

```
.
├── apps
│   ├── rust-api     # Rust REST API (port 7001)
│   ├── web          # Nuxt: home, members, chat, photos, profile, legal pages, /admin (port 3001)
│   └── specs        # Spec hub, markdown-only (port 3002)
├── packages
│   ├── core                 # @repo/core: enums and constants shared by api and web
│   ├── email                # @repo/email: transactional email templates (React Email)
│   ├── eslint-config
│   ├── jest-config
│   └── typescript-config
├── docs             # architecture per app, workflow, code standards, design guidelines
├── mockups          # boilerplate-redesign.html: visual reference for web
└── scripts          # gen/ (pnpm gen), check-*.mjs, lint-spec.mjs, setup.mjs, worker-sync.sh
```

## Prerequisites

- Node.js >= 24 (see `.nvmrc`: v24.22.1)
- pnpm 10 (`packageManager` in `package.json`, 10.34.8); run `corepack enable` once so `pnpm` is that version
- Rust 1.99.1 via rustup (`apps/rust-api/rust-toolchain.toml`); it is the MSRV, the same value as `rust-version` in `apps/rust-api/Cargo.toml` (OSS-8). `cargo install cargo-deny --locked` for the dependency gate (SEC-10)
- Docker (for Postgres, Redis and Mailpit in dev; MinIO only for the offline fallback)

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
Every API variable is documented in [`apps/rust-api/.env.example`](apps/rust-api/.env.example).

### Object storage (local MinIO)

Files go to the local MinIO started by `docker-compose.dev.yml` (S3 API `http://localhost:9000`,
console `http://localhost:9001`, `minioadmin` / `minioadmin`, dev only), bucket `oxbourse-files`
(private: every read goes through a signed URL). `apps/rust-api/.env.example` already holds these
values. Any S3-compatible store (AWS S3, Cloudflare R2, your own MinIO) works in production through
the `S3_*` variables, whose values come from your secret store, never from the repo.

## Development

```bash
pnpm dev                         # all apps

pnpm --filter api dev            # :7001, API docs at /docs, contract at /openapi.yaml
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

Which other gate a change needs (i18n, spec, docs, generators): [`docs/workflow.md`](docs/workflow.md).

## Deploy

`docker-compose.full-dev-deploy.yaml` with `.env.deploy.example` runs the API image built from
`apps/rust-api/Dockerfile` (a `migrate` service applies the sqlx migrations first) with Postgres and
Redis (e.g. as a Portainer stack). The production hosting decision belongs to the launch milestone.
