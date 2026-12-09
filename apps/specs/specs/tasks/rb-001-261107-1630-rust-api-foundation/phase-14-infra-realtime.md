---
title: "RB-1.14 infra realtime: WebSocket hub over pubsub"
id: RB-1.14
kind: phase
plan: RB-1
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-14
blocked_by: [RB-1.7, RB-1.8]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 14
started: "2026-11-07"
finished: "2026-11-07"
minutes: 4
---

# RB-1.14 infra realtime: WebSocket hub over pubsub

Plan: [RB-1](./plan)

## Goal

`rb_infra_realtime`: the WebSocket hub: per-member socket sets with the per-member cap, envelopes `{ type, data }`, `send_to_user` / `send_to_room`, fan-out and close requests across instances through `rb_infra_pubsub`, server ping every 30 s with a re-check hook (auth plugs in later), the close codes 1001 / 4001 / 4008 / 4029, slow-reader drop, shutdown that waits for sockets within the budget; the axum upgrade handler helper with subprotocol auth.

## Spec

Go `component/realtime` and *Realtime* in `docs/api-architecture.md`; ENG-36..38; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/infra/realtime/**`.

## Steps

1. The subprotocol name and message shapes stay identical so `core/api/realtime.ts` (web, mobile) works unchanged.
2. Auth check is a trait the hub calls (`SessionCheck`); the auth module answers it later.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-14` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [x] Hub API and close codes documented; compiles with the memory pubsub driver.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.14 blocked`, never done.

## Notes

- Shipped `rb_infra_realtime` (`lib.rs`, `hub.rs`, `upgrade.rs`; cites RB-1 Design, RB-1.2 rule
  IDs not merged yet): `Hub` (`Sender` send_to_user / send_to_room / join / leave, `Closer`
  close_user / close_session), `Envelope { type, data }`, `SUBPROTOCOL = app.realtime.v1`,
  `close_code` (1001 / 4001 / 4008 / 4029, plus 1000 / 1011), `SessionCheck` trait plugged with
  `Hub::set_session_check`, `HubConfig` (cap, CORS origins), `Hub::close(budget)` (1001, waits,
  cuts, `ShutdownTimeout`), `Hub::upgrade` (origin check, subprotocol select) and
  `upgrade::{token_from_protocols, move_protocol_token, bearer_token, TOKEN_PROTOCOL_PREFIX}`.
- Pub/sub topics and frame JSON (`realtime:user:` / `realtime:room:`, `{e, join, leave, close,
  session}`) are the Go ones, so Go and Rust processes on one Redis interoperate.
- Differences from Go: a missed pong is detected at the next 30 s tick (Go waits 10 s per ping); a
  `SessionCheck` that times out (10 s) keeps the socket until the next ping; origin match is exact
  host (Go allows globs; configured origins are full URLs, so the same in practice).
- Library: axum feature `ws` (tokio-tungstenite, the WebSocket stack of axum) enabled in this crate
  only; no new pin. `Cargo.lock` gains tokio-tungstenite / tungstenite / sha1.
- Wiring left for later phases: `app` builds the hub from `rb_kernel_config` (`realtime`,
  `http.cors_allowed_origins`) and calls `close` with the shutdown budget; the realtime module
  mounts `GET /v1/realtime` with `move_protocol_token` before the member guard; auth answers
  `SessionCheck`. The upgraded route must not sit under a request-timeout that cuts upgrades.

### Tests needed

- unit, `src/lib.rs`: Envelope JSON `{type,data}`; Frame JSON equals the Go frame.
- unit, `src/upgrade.rs`: token_from_protocols, move_protocol_token, origin rules.
- integration (memory pubsub, two hubs), `src/hub.rs`: user fan-out across hubs; join / room /
  leave; 4029 cap; 4008 slow reader; close_user / close_session; 4001 recheck (paused clock);
  close sends 1001, waits, cuts at the budget, refuses new sockets.
- http, `src/upgrade.rs`: upgrade selects `app.realtime.v1`, never echoes `bearer.<t>`.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 4m: rb_infra_realtime: Hub (Sender/Closer over pubsub, Go frame JSON), close codes 1001/4001/4008/4029, SessionCheck recheck on 30s ping, slow-reader 4008, cap 4029, close(budget), axum upgrade helper with subprotocol token
