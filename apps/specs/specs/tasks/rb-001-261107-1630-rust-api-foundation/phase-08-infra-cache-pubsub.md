---
title: "RB-1.8 infra cache, pubsub, ratelimit: traits, memory and redis drivers"
id: RB-1.8
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-8
blocked_by: [RB-1.4, RB-1.5]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 8
started: "2026-11-07"
finished: "2026-11-07"
minutes: 0
---

# RB-1.8 infra cache, pubsub, ratelimit: traits, memory and redis drivers

Plan: [RB-1](./plan)

## Goal

`rb_infra_cache`, `rb_infra_pubsub`, `rb_infra_ratelimit`: traits with the behaviour of the Go components, memory drivers (moka; tokio broadcast) and redis drivers (redis + deadpool-redis), key prefix from config, rate limiter as fixed window on the cache (and governor for memory if simpler), each driver behind a cargo feature.

## Spec

Go `component/{cache,pubsub,ratelimit}` and `internal/testutil/contract/{cache,pubsub}.go`; ENG-569; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/infra/cache/**`, `apps/rust-api/crates/infra/pubsub/**`, `apps/rust-api/crates/infra/ratelimit/**`.

## Steps

1. Match Go semantics: `Incr` keeps the expiry of an existing key; pubsub delivers to every subscriber, at most once, no persistence.
2. Shared driver suite as a test-helper module (skipped stubs now) that both drivers will run in RB-1.20, redis only when `REDIS_URL` is set.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-8` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] Both drivers compile behind their features; `close()` on each.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.8 blocked`, never done.

## Notes

- Shipped: `rb_infra_cache` (`Cache` trait, `MemoryCache` on moka, `RedisCache` on deadpool-redis with a Lua `incr` that keeps the window's expiry), `rb_infra_pubsub` (`PubSub` + `Subscription`, `MemoryPubSub` on tokio broadcast, `RedisPubSub`), `rb_infra_ratelimit` (`Limiter`, `FixedWindow` on any `Cache`; governor not used, the window on the cache is simpler and identical on both drivers). Features: `memory` (default), `redis`, `contract` (skipped test stubs). `close()` on each.
- Redis key prefix is a constructor argument (wiring passes `REDIS_KEY_PREFIX` from kernel config).
- Outside Files owned (additive, `apps/rust-api/Cargo.toml` `[workspace.dependencies]`): `async-trait =0.1.89` (dyn-compatible async traits for `Arc<dyn Trait>` in Deps; used by nearly every async Rust service) and `futures-util =0.3.31` (stream of redis pubsub messages; std feature only). `redis` gets the `script` feature in the cache crate only.
- clippy `double_must_use` is allowed on the three async_trait traits (false positive).
- RB-1.2 rules not merged yet; cites `RB-1 Design`.
- Tests needed (all unit/integration, run by RB-1.20): `cache/src/contract.rs`, `pubsub/src/contract.rs`, `ratelimit/src/contract.rs` hold the ignored stubs: get/set roundtrip, ttl expiry, delete missing, incr fixed window and NotInteger, closed fails; fan-out, topic isolation, slow subscriber drops, close, redis across-processes (integration, needs REDIS_URL); limit per window, keys and windows, disabled rule. The driver factories to run them with are still to write in RB-1.20.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 0m: cache, pubsub, ratelimit traits with memory and redis drivers behind features, contract stubs
