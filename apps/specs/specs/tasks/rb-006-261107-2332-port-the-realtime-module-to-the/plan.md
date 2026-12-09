---
title: RB-6 Port the realtime module to the Rust API
id: RB-6
kind: plan
priority: P1
owner:
specs: [ENG-36, ENG-590, CHA-1]
mode: coordinated
planBranch: plan/rb-3
created: 2026-11-07
order: 6
updated: "2026-11-08"
---

# RB-6 Port the realtime module to the Rust API

## Overview

Port the Go `realtime` module (the member WebSocket at `GET /v1/realtime`, its event catalog and the session
closing on sign-out, deletion and moderation) to `apps/rust-api` on top of the `rb_infra_realtime` hub that RB-1
built (ENG-590). Chats (RB-7.4 / RB-7.5) publish typing, messages and read state through it. Starts after RB-3;
runs beside RB-4 and RB-5.

## Spec

- ENG-36 (realtime contract), ENG-590 (Rust realtime hub, cluster fan-out through pubsub), `chat.md` realtime
  events (CHA rules that name the socket), ACC-30.. (a revoked session loses its socket).
- No spec phase: a gap found is written into the spec in the same commit (ENG-531).

## Design

**Crate.** `pnpm gen rust:module realtime` → `rb_mod_realtime` + `rb_mod_realtime_port` (the event catalog
names and payload DTOs chats publishes, as Go `realtime/port`). The transport (upgrade, heartbeats, per-member
fan-out, Redis pubsub in cluster) is `rb_infra_realtime` on master; the module adds the HTTP operation, the
member token check, the catalog and the listeners.

**Token.** Go reads the member token from the `Sec-WebSocket-Protocol` header (browsers cannot set
Authorization on a socket) and validates it with the auth member validator; Rust uses the `MemberValidator`
bound in `Guards` (RB-3.1 / RB-3.3) and echoes the subprotocol as Go.

**Listeners** (`realtime/listener.go`, lane as Go): `auth.signedOut` (close that session's sockets),
`auth.signedOutEverywhere` and `users.deleted` (close the member's sockets), `moderation.actionTaken` (close on
ban / suspension): the last topic exists only after RB-7.6, so RB-7.6 adds that listener
(`pnpm gen rust:event moderation actionTaken --listen realtime`); this phase leaves `// TODO(RB-7.6)` at the
`// gen:jobs` marker.

**Contract.** `realtime` GET /v1/realtime is in OpenAPI as Go (101 response); `check:rust-contract` compares it.

## Sizing

| Unit | Go size | Ops | Tables | Listeners | Phase |
|---|---|---|---|---|---|
| realtime module (upgrade, token, catalog, close sessions) | ~0.4k | 1 (realtime) | — | 3 (+1 by RB-7.6) | RB-6.1 |
| Tests (contract, socket flows, listeners, cluster fan-out) | — | 1 | — | 3 | RB-6.2 |

One implementation phase: the module is small and the hub exists; a split would leave a phase under 20 minutes.

## Decisions

- 2026-11-07 (owner brief): realtime is its own plan, coordinated on `plan/rb-6`, blocked by RB-3.12, beside
  RB-4 and RB-5.
- 2026-11-07: one implementation phase and one test phase (it also closes the plan); the `moderation.actionTaken`
  listener is written by RB-7.6.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [RB-6.1](./phase-01-module-realtime-socket-operation-token-check) | Module realtime: socket operation, token check, catalog, session-close listeners | rust | sonnet | no | — |
| [RB-6.2](./phase-02-tests-realtime-contract-socket-flows-listeners) | Tests: realtime contract, socket flows, listeners, cluster fan-out; close RB-6 | test | sonnet | no | RB-6.1, RB-3.12 |
<!-- phases:end -->

## Success criteria

- [x] `GET /v1/realtime` upgrades with a member token in `Sec-WebSocket-Protocol` and refuses a bad one like Go;
      `pnpm check:rust-contract` counts `realtime` served and equal (ENG-36).
- [x] An event published on one API instance reaches a socket on another (Redis pubsub, ENG-590).
- [x] Sign-out, sign-out-everywhere and deletion close the sockets through the outbox listeners.
- [x] `pnpm gates:rust`, `pnpm typecheck:all` green.

## Out of scope

- Chat events themselves (RB-7.4 / RB-7.5 publish them). The `moderation.actionTaken` listener (RB-7.6).

## Open questions

- None at dispatch.
