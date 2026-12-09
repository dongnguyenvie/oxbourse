---
title: OXB-2.11 Service binaries skeleton and single-mode supervisor
id: OXB-2.11
kind: phase
plan: OXB-2
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-11
blocked_by: [OXB-2.7, OXB-2.9]
specs: [EXC-20]
created: 2026-12-09
updated: "2026-12-09"
order: 11
started: "2026-12-09"
finished: "2026-12-09"
minutes: 9
---

# OXB-2.11 Service binaries skeleton and single-mode supervisor

Plan: [OXB-2](./plan)

## Goal

`crates/bins` has one binary per service (EXC-20) and `single` runs them as tasks in one process with graceful shutdown.

## Spec

EXC-20; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/bins/{matching,risk,binary,marketdata,ledger_writer,wallet,mm_bot,single}/`, `apps/rust-api/crates/app/src/{service,single,metrics}.rs`
- Modify: `apps/rust-api/crates/app/src/{lib,run,observe}.rs`, `apps/rust-api/crates/app/Cargo.toml`, `apps/rust-api/crates/bins/{api,worker,cli}/src/main.rs`, `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/exchange.md` (EXC-20)

## Steps

1. No generator makes a bin: hand-written. One `oxb_bin_<service>` per EXC-20 engine service, each calling `oxb_app::run_service` (skeleton engine, `/healthz` + `/metrics` on `PORT`).
2. `oxb_app::run_until`: `run` with an external stop future and a `MetricsSet` mounted on the API router.
3. `oxb_bin_single` / `oxb_app::run_single`: api + engines as tasks under one stop signal; refuses `DEPLOY_MODE=cluster`; `--mm-bot` adds the optional bot.
4. OXB-2.7 wiring: `init_observability(cfg, service)` calls `init_telemetry` (OTLP `service.name` `oxb-<service>`); the guard flushes OTLP on drop.

## Acceptance

- [x] One binary per EXC-20 service; `single` runs them as tasks with graceful shutdown.
- [x] Every service binary serves `GET /metrics` (the API on its router, engines on their own listener, `single` one merged endpoint).
- [x] EXC-20 says how `single` stops and serves metrics.

## Gates

- [x] `pnpm gates:rust`

## Notes

- `oxb_bin_worker` has no HTTP listener, so it serves no `/metrics`; a later phase can add a metrics port if wanted.
- `pnpm generate` fails in `apps/web` (Orval INVALID_REFERENCE in the member/admin specs); not caused by this phase (the OpenAPI document is unchanged).
- Engine bodies are skeletons: they log running and wait for stop.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 9m: 8 bins (7 engine skeletons + single supervisor), run_until/MetricsSet, init_telemetry wiring, /metrics on every service, EXC-20 updated
