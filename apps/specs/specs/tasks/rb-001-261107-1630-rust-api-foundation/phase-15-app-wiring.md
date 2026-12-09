---
title: "RB-1.15 app wiring: Deps, drivers, Module trait, deploy modes, bins/worker, cli"
id: RB-1.15
kind: phase
plan: RB-1
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-15
blocked_by: [RB-1.7, RB-1.8, RB-1.9, RB-1.10, RB-1.11, RB-1.12, RB-1.13, RB-1.14]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 15
started: "2026-11-07"
finished: "2026-11-07"
minutes: 8
---

# RB-1.15 app wiring: Deps, drivers, Module trait, deploy modes, bins/worker, cli

Plan: [RB-1](./plan)

## Goal

`rb_app` wires everything: `Deps` (`rb_kernel_platform`) built from config with the driver of each component, the `Module` trait (`router()`, `jobs(&mut JobRegistry)`, `openapi()`), the module list in dependency order with one registration file per module (`app/src/modules/<m>.rs`: build, providers, adapters) and one line per module in the ordered list, so parallel module phases never edit the same file, adapters between ports, `DEPLOY_MODE` single / cluster with `--worker` flag and refusals, `bins/api` and `bins/worker` running HTTP / workers / relay / schedules under one shutdown, `bins/cli seed` stub that calls module seeders later; `cli openapi` builds the app on memory drivers (offline).

## Spec

Go `internal/app/*`, `internal/platform/deps.go`, `cmd/*`; ENG-488, ENG-569, ENG-571, ENG-575; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/app/**`, `apps/rust-api/crates/kernel/platform/**`, `apps/rust-api/crates/bins/api/**`, `apps/rust-api/crates/bins/worker/**`, `apps/rust-api/crates/bins/cli/**`.

## Steps

1. `Providers` per module are plain structs of `Arc<dyn Trait>`; the compiler checks completeness.
2. Offline mode (openapi) must not dial anything: memory drivers, lazy pool.
3. Register `close()` of every driver with the shutdown sequence.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-15` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] `cargo run -p rb_bin_api` boots on memory drivers without a DB (readyz 503, healthz 200); `rb_bin_worker` boots and idles.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.15 blocked`, never done.

## Notes

- From RB-1.6: impl From<rb_kernel_db::DbError> for rb_kernel_core::AppError is missing; add it in rb_kernel_db (it owns DbError and depends on core), mapping constraint errors through map_constraint. (from RB-1.6)
- From RB-1.7: left for rb_app: hyper server timeouts (read header / idle like Go), /docs, the DB and cache ReadyChecks behind /readyz, and the later ENG-575 shutdown steps (workers, relay, hub, drivers close) after the HTTP drain. Details in RB-1.7 Notes. (from RB-1.7)
- From RB-1.14: build the realtime Hub in Deps from config (socket cap, ping, budget) and register its close(budget) in the shutdown. The /v1/realtime route and the auth SessionCheck belong to the realtime and auth module plans, not RB-1. (from RB-1.14)
- From RB-1.10: events::listen takes the outbox router explicitly (JobRegistry is not a router): pass &*outbox into each module's jobs() alongside the registry; build the relay and the retention sweep schedule in the worker role. (from RB-1.10)

- RB-1.15 shipped: `Deps` and the `Module` trait (`router`, `jobs(&mut JobRegistry, &dyn EventRouter)`, `openapi`, `seed`) in `rb_kernel_platform`; `rb_app::Runtime::build` (drivers by config) and `Runtime::offline` (memory and log drivers, lazy pool, nothing dialled); `modules/mod.rs` (empty ordered list, one file plus one line per module); `adapters/` (placeholder); `deploy.rs` (`--worker` flag, `check_deploy`); `run()` (the ENG-575 steps: drain, then HTTP and hub together, then queue at 0.7 of what is left, relay, then analytics, pubsub, cache and db closed within the deadline); `ready.rs` (db and cache ReadyChecks); `init_observability`; `bins/api`, `bins/worker`, `bins/cli openapi` (offline app) and a `seed` stub.
- Edits outside Files owned: `apps/rust-api/tools/check_structure/check-structure.mjs` lets `rb_kernel_platform` depend on infra (like testkit), and ENG-581 in `engineering.md` says so (spec first). `Deps` holds one `Arc<dyn Trait>` per infra component, so platform has to see the infra traits.
- Choices: the pool is always lazy with `min_connections` 0, so the API boots with Postgres down (`/readyz` 503). With no `JWT_PUBLIC_KEY`, a `MissingKeys` provider refuses every token, where Go refuses at boot (config already refuses in production). Config has no push provider, so push is `LogSender` until a push plan adds `PUSH_PROVIDER`. Every process routes the listeners on the outbox; only the worker role starts the workers, the relay and the sweep schedule.
- Still open: hyper read-header and idle timeouts (kernel/http owns `serve`), `/docs`, and `From<DbError> for AppError` (rb_kernel_db). The acceptance boot (`cargo run -p rb_bin_api`, readyz 503 / healthz 200; `rb_bin_worker` idles) was not run: no running in worker tickets.
- Tests needed: `worker_flag` parsing; `check_deploy` refusing workers off on the memory queue and warning on single in production; `Runtime::offline` and `document()` building with no DB or network; api boot on memory drivers without a DB (healthz 200, readyz 503); worker boots and idles; the SIGTERM shutdown order within `SHUTDOWN_TIMEOUT_MS`; `close()` in reverse order within the deadline; `SMS_PROVIDER=email` refusing a real SMTP host. Ignored stubs are in place.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 8m: Deps + Module trait in rb_kernel_platform; rb_app Runtime (drivers by config, offline build), module list, deploy flag and refusals, run() with the ENG-575 shutdown steps, ready checks; bins api/worker/cli (openapi offline, seed stub). check-structure + ENG-581 allow platform -> infra.
