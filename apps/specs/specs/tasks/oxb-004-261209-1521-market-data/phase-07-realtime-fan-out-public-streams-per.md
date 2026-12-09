---
title: "OXB-4.7 Realtime fan-out: public streams, per-client bounded queues, conflation, slow-client close"
id: OXB-4.7
kind: phase
plan: OXB-4
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-7
blocked_by: [OXB-2.10]
specs: [MKD-20, MKD-21, XAP-20]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
---

# OXB-4.7 Realtime fan-out: public streams, per-client bounded queues, conflation, slow-client close

Plan: [OXB-4](./plan)

## Goal

Each replica subscribes once per stream and enforces MKD-21.

## Spec

MKD-20, MKD-21, XAP-20; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/infra/realtime/src/outbox.rs`, `apps/rust-api/crates/infra/realtime/src/streams.rs`
- Modify: `apps/rust-api/crates/infra/realtime/src/{lib,hub,testutil}.rs`, `apps/rust-api/crates/modules/realtime/src/http/realtime.rs` (operation description), `apps/rust-api/crates/kernel/config/src/{groups,validate}.rs`, `apps/rust-api/crates/app/src/drivers.rs`, `apps/rust-api/.env.example`, `apps/specs/specs/oxbourse/market-data.md` (MKD-20, MKD-21), `apps/specs/specs/oxbourse/engineering.md` (ENG-37, ENG-590 wording)

## Steps

1. No generator covers infra code: hand edits in `oxb_infra_realtime`.
2. `streams`: stream names and classes (MKD-20), `StreamSender::send_to_stream` (publish on `realtime:stream:<stream>`), the per-process registry that subscribes once per stream and fans the same bytes to its sockets.
3. `outbox`: the per-socket bounded queue (MKD-21): conflation, trades oldest-first with `gap`, 4008 on a full queue for `WS_SLOW_MS` or a member event on a full queue.
4. Hub: the serve loop drains the outbox, takes `subscribe` / `unsubscribe` text frames, a blocked write yields to a kick; `WS_CLIENT_QUEUE` / `WS_SLOW_MS` in config and the app wiring.
5. Spec: MKD-20 / MKD-21 protocol and details, ENG-37 / ENG-590 wording; the operation description.

## Acceptance

- [x] One pub/sub subscription per stream per process, dropped after its last socket (MKD-20).
- [x] Bounded queue with conflation, trades gap notice, 4008 slow close (MKD-21).
- [x] Subscribe protocol documented on the operation and in MKD-20.

## Gates

- [x] `pnpm gates:rust`

## Notes

- Public streams ride the member socket (`/v1/realtime` still needs a session). XAP-20 lets anonymous clients read public streams; an unauthenticated socket (and per-IP caps) is left for a later ticket (OXB-7.7 adds the API-key auth message).
- Publishers (OXB-4.5 index, OXB-4.6 candles/trades, matching depth/ticker, RSK-1 mark) call `deps.hub.send_to_stream` (`oxb_infra_realtime::StreamSender`).
- Stream kinds and candle intervals are in `oxb_infra_realtime::streams`; a client-facing copy in `packages/core` belongs to the web chart ticket (OXB-4.8, rule 5).
- Unit tests for the outbox and the stream registry live in the crate; the load test is OXB-4.9.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: public streams with one pub/sub subscription per stream per replica, subscribe/unsubscribe protocol, bounded per-socket queue (WS_CLIENT_QUEUE) with conflation, trade gap notices, 4008 slow close (WS_SLOW_MS); MKD-20/21 spec
