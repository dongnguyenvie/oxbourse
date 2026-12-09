# Oxbourse

An open-source (Apache-2.0), self-hostable crypto exchange in Rust + TypeScript: binary options
(MVP), spot and USDT-M perpetual futures on one double-entry ledger, with copy trading, paper
trading and a market-maker bot. Being stripped to the foundation by plan OXB-1, then built plan by
plan (OXB-2..10).

This file says **what Oxbourse is** and **how we work**. Rules live in the spec
(`apps/specs/specs/oxbourse/`, start at `exchange.md`); tasks live in `apps/specs/specs/tasks/`
(`pnpm task`).

| | |
|---|---|
| Spec | `apps/specs/specs/oxbourse/` (browse with `pnpm --filter @repo/specs dev` → http://127.0.0.1:3002) |
| API and services | `apps/rust-api/` — Rust (axum + utoipa + sqlx), engines and services as binaries (EXC-20) |
| Web | `apps/web/` — Nuxt: trading screens, wallet, public pages, admin console |

## Product

### In one sentence

A self-hosted exchange for learning and running a crypto venue: trade binary Up/Down rounds, spot
and perpetual futures with real (Sepolia testnet) or paper funds, and run it from an admin console.

### Core loop

```
Sign in (email OTP / Google) → Paper funds or Sepolia deposit → Transfer to a wallet
      → Trade (binary, spot, futures, copy) → Realtime results → Withdraw
```

### Releases (EXC-1)

| # | Release | Plan |
|---|---|---|
| 0 | Strip and rename; tooling, no-secrets, scale foundations | OXB-1, OXB-2 |
| 1 | Ledger and asset registry; market data and index | OXB-3, OXB-4 |
| 2 | **Binary options MVP** (paper funds) | OXB-5 |
| 3 | On-chain wallet on Sepolia | OXB-6 |
| 4 | Spot CLOB, trading API, market-maker bot | OXB-7 |
| 5 | USDT-M perps v1 (one-way, isolated) | OXB-8 |
| 6 | Copy trading on futures | OXB-9 |
| 7 | Perps v2 (tiers, cross, hedge, ADL) | OXB-10 |

### Not in scope

Custody as a service, fiat, mainnet by default, mobile app, store payments, margin (borrow)
trading, options other than binary rounds.

### Decisions

Recorded as rules EXC-90..100 in `exchange.md`, each with an ADR in `docs/adr/` (OXB-2.5):
NATS JetStream event log; i128 minor units and decimal prices, never floats; engines as separate
processes sharded by symbol, event-sourced, deterministic; Postgres double-entry ledger; Sepolia
only with an external signer; mainstream exchange conventions for behaviour and a compat API.

## Business-logic principles

1. **Block beats everything.** Blocked members never see each other again in the member
   directory or chat.
2. **Negative actions are never revealed.** Nobody learns they were blocked or reported.
3. **No conversation without the gate.** A conversation opens only when the
   `ConversationGate` allows the pair.
4. **The spec is the source of truth.** Behaviour the spec does not describe is written there
   first (ENG-531).
5. **Staff actions are audited.** Every warn, suspend, ban, restore and role change leaves an
   audit row.
6. **A member owns their data.** Delete and export are in the app, and every table with a member
   id is listed in `apps/rust-api/crates/modules/users/src/domain/registry.rs` (ENG-129).
7. **Real money goes through the app stores.** Subscriptions use in-app purchase;
   the server only verifies receipts and grants entitlements.

The spec expands each principle into concrete rules.

## Engineering

### API — Rust + REST

A pnpm + turbo monorepo. The API keeps domain-agnostic infrastructure (`crates/kernel` and `crates/infra`: cache,
queue, pub/sub, realtime hub, mail, push, uploads, tracing) and one
crate per domain module (`crates/modules/<name>`). It serves REST under `/v1` with an OpenAPI 3.1
contract and one WebSocket for realtime events; both clients generate their service layer from the
contract. The spec lists every module and what it owns
([Spec index](apps/specs/specs/oxbourse/_index.md)); the code map is
[`docs/rust-api-architecture.md`](docs/rust-api-architecture.md).

### Web — Nuxt + shadcn-vue

- The app in the browser: home, members, chat, photo gallery, profile. No in-app purchase on the web.
- Public pages: landing, Terms, Privacy, Community Guidelines, support.
- Admin console under `/admin`.

### Mobile — Expo + NativeWind

- Latest Expo SDK, Expo Router (tabs: Home, Chat, Profile).
- NativeWind for Tailwind plus React Native Reusables (shadcn-style components).
- REST to the API through a service layer generated from its OpenAPI contract, and one
  WebSocket for realtime events.

## How we work

1. **Spec first.** A feature has a spec in `apps/specs/specs/oxbourse/` before
   it is built. If the spec is wrong, fix the spec, then the code.
2. **Tasks in the repo.** A plan folder under `apps/specs/specs/tasks/` with a phase file per
   ticket; `pnpm task` drives them (`docs/workflow.md`).
3. **Workers.** Several agents on several machines, coordinated with Orca orchestration,
   sync through one shared git remote (see `CLAUDE.md`). Feature tickets carry no tests, no build,
   typecheck only; test tickets come after them.

## Spec

Lives in `apps/specs/specs/oxbourse/`, starting from `_index.md`.
