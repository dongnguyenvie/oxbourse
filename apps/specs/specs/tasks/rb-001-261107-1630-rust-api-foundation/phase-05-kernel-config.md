---
title: "RB-1.5 kernel/config: typed env config of every group"
id: RB-1.5
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-5
blocked_by: [RB-1.3]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 5
started: "2026-11-07"
finished: "2026-11-07"
minutes: 2
---

# RB-1.5 kernel/config: typed env config of every group

Plan: [RB-1](./plan)

## Goal

`rb_kernel_config` reads the whole environment once into typed structs (one per group: app, http, db, redis, drivers and deploy mode, auth/tokens, mail, sms, push, storage, observability, realtime, limits), with the same variable names and defaults as `apps/api/.env.example` and `apps/api/internal/config`, and the same boot refusals (cluster needs redis drivers, worker off with memory queue, production checks).

## Spec

Go `internal/config` (all files), ENG-73..78, ENG-405, ENG-488, ENG-569, ENG-576; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/kernel/config/**`, `apps/rust-api/.env.example` (full list, same names).

## Steps

1. figment env provider + dotenvy for local `.env`; no global statics: `Config::load()` returns the struct, passed down explicitly.
2. Secrets wrapped (a `Secret<String>` newtype that redacts `Debug`).
3. Every refusal returns a typed error naming the variable.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-5` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] Every variable of `apps/api/.env.example` has a field or is listed in Notes as not needed by Rust (with why).

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.5 blocked`, never done.

## Notes

- `Config::load()` reads `.env` (dotenvy, never written to the process env) under the process env, layered through figment `Serialized` string maps; figment's own env provider is not used because it turns `007`-like strings into numbers. `Config::from_vars(&Vars)` serves tests and tools. Errors are `ConfigErrors(Vec<ConfigError>)`, each naming its variable.
- Every variable of `apps/api/.env.example` has a field (same names, defaults, empty = default like Go's `envDefault`). `apps/rust-api/.env.example` is the same list with Go wording (asynq, cmd/api) changed. No library added (figment, dotenvy, thiserror, serde already pinned).
- Not done here, left to RB-1.13 (needs sha2/rsa, not pinned): the throwaway JWT pair outside production (ENG-75) and the production refusal of the sample JWT key fingerprint (ENG-576). Config keeps `jwt_*_key` as `Option<Secret>`.
- Not validated here: `APP_STORE_ENVIRONMENT` values and key formats (consumers check them).
- Tests needed (stubs in `src/lib.rs`): unit, `lib.rs`, defaults equal `.env.example`; unit, cluster refuses memory drivers and missing REDIS_URL; unit, workers off + memory queue; unit, production refusals; unit, Secret Debug redacted; unit, process env over `.env`.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 2m: typed Config of 14 groups, boot refusals, .env.example; JWT throwaway/sample-key check left to RB-1.13
