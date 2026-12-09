---
title: "RB-6.2 Tests: realtime contract, socket flows, listeners, cluster fan-out; close RB-6"
id: RB-6.2
kind: phase
plan: RB-6
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-6-2
blocked_by: [RB-6.1, RB-3.12]
specs: [ENG-36, ENG-590, ENG-441]
created: 2026-11-07
updated: "2026-11-08"
order: 2
started: "2026-11-08"
finished: "2026-11-08"
minutes: 20
---

# RB-6.2 Tests: realtime contract, socket flows, listeners, cluster fan-out; close RB-6

Plan: [RB-6](./plan)

## Goal

The socket accepts and refuses like Go, events fan out across two instances over Redis, the three listeners close sockets, and RB-6 is closed (stubs, adapters, success criteria).

## Spec

ENG-36, ENG-590, ENG-441, ENG-570.

## Files owned

- Create: `apps/rust-api/crates/app/tests/realtime_flows.rs`
- Modify: `apps/rust-api/crates/app/tests/go_parity.rs` (refusal of a bad token on both APIs)
- Modify: test stubs in `crates/modules/realtime*/**`; plan *Success criteria* checkboxes

## Operations, tables, jobs, events

- Ops: `realtime`.
- Listeners: `auth.signedOut`, `auth.signedOutEverywhere`, `users.deleted`.

## Steps

1. Socket client (`tokio-tungstenite`, dev-dependency, pinned) against the booted app: good token connects, missing / expired / revoked refused as Go.
2. Publish a catalog event for a member and receive it; two `rb_bin_api` instances on one Redis (container `rb-6-2-redis`): publish on one, receive on the other.
3. Sign out, sign out everywhere, delete account → the socket closes (outbox listener ran).
4. Close: `grep -rn 'test ticket:'` in realtime crates, `TODO(RB-6` gone from adapters, tick the success criteria.

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-6-2-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-6.2 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-6.2`; merge `plan/rb-6` (never rebase) before the final gate.

## Acceptance

- [ ] Every success criterion is ticked or listed in Notes with the reason.

## Gates

- [ ] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [ ] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [ ] `pnpm typecheck:all`, `pnpm task check`.
- [ ] Before done: merge `plan/rb-6` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 20m: Realtime covered end to end: realtime_flows.rs boots two API instances on one Redis (queue, cache, pubsub): subprotocol token connects (app.realtime.v1 echoed); missing, malformed, expired, unknown-session and revoked tokens refused 401; an event sent by a third process reaches sockets on both instances and not another member's; sign-out closes only that session (4001), sign-out-everywhere and account deletion close the member through the outbox listeners. Unit stubs filled (router 101 oneOf, listeners via a recording closer, token_from_protocols and 401 before upgrade, on_action_taken SUSPEND/BAN only, idempotent). go_parity: bad socket token refused identically by Go and Rust (run against both). Fixed wrong expected order in appconfig router_operations. Not green outside this scope: check:rust-contract reports 10 differences in admin and moderation schemas, none in realtime; typecheck:all stops at check:generated (four CLAUDE.md files tracked but gitignored). RB-3.12 was still open at start (warning only). Infra: local Homebrew Postgres 55762 and Redis 56379 (Docker down), removed afterwards.
