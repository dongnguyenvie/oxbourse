---
title: OXB-15.53 Working cluster deploy and demo script
id: OXB-15.53
kind: phase
plan: OXB-15
status: done
area: infra
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: fix/oxb-15-53
blocked_by: []
specs: [EXC-20, EXC-21, EXC-23, EXC-25, FUT-20]
created: 2026-12-10
updated: "2026-12-10"
order: 53
started: "2026-12-10"
finished: "2026-12-10"
minutes: 45
---

# OXB-15.53 Working cluster deploy and demo script

Plan: [OXB-15](./plan)

## Goal

The cluster deploy of `docker-compose.full-dev-deploy.yaml` starts every service and trades, and
`scripts/demo-api.sh` still trades when it is run a second time.

## Spec

- ENG-584: an HTTP process without the workers runs each module's read views (`Module::views`).
- MKD-13, FUT-20: the worker's feed publishes; a cluster `api` builds the same books view-only.

## Files owned

- `apps/rust-api/Dockerfile`, `docker-compose.full-dev-deploy.yaml`, `.env.deploy.example`
- `docker-compose.dev.yml` (NATS), `scripts/demo-api.sh`
- `crates/kernel/platform`, `crates/app/src/run.rs`, `crates/modules/marketdata` (read views)
- `README.md` *Deploy and scale*, `docs/getting-started.md`

## Steps

1. Image: api, worker, matching, ledger-writer, risk, marketdata, mm-bot, cli;
   `oxb_bin_binary` and `oxb_bin_wallet` only idle and stay out.
2. Compose: Postgres, Redis, NATS JetStream, MinIO, migrate, seed, one matching service per shard
   group, health checks and `depends_on`.
3. Fix what the runs find; update the docs.

## Acceptance

- [x] `scripts/demo-api.sh`, run twice on one database: books, candles, sign-up, faucet and filled
      spot and futures orders both times.
- [x] The cluster compose: every service healthy; the same checks before and after `down` + `up`;
      `depth.BTCUSDT` frames arrive with no duplicate or gap.

## Gates

- [x] `pnpm gates:rust`, `pnpm format:check`, `pnpm check:docs`, `pnpm lint:spec`

## Notes

- Found: a cluster `api` served empty books (the book feeds ran only in the worker role).
- Found: the demo script's in-memory event log did not match the database on a second run, so every
  book stayed empty.
- The release build of all binaries on 8 jobs exhausted a 10 GB Docker VM; `CARGO_BUILD_JOBS` caps it.
- Run one `worker`: a second one would publish every market stream twice.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 45m
