---
title: "OXB-4.2 Feed driver: first public exchange stream"
id: OXB-4.2
kind: phase
plan: OXB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-2
blocked_by: [OXB-4.1]
specs: [MKD-1]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-4.2 Feed driver: first public exchange stream

Plan: [OXB-4](./plan)

## Goal

Driver passes the feed contract suite against recorded messages.

## Spec

MKD-1; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/infra/feeds/src/<first driver>.rs`
- Modify: `apps/rust-api/crates/infra/feeds/Cargo.toml` (the first driver feature), `src/lib.rs` (module)

## Steps

1. The first driver feature with its feed type: connects to the public endpoint, subscribes the `@trade` streams (no API key), answers pings, closes map to `FeedError::Connection` so `run` reconnects.
2. `decode` is pure over a message text (recorded messages feed it in the contract suite).

## Acceptance

- [x] The first driver feed implements `PriceFeed`; messages decode to `Tick { source: "<first driver>", .. }` (MKD-1).

## Gates

- [x] `pnpm gates:rust`

## Notes

The contract suite stays an ignored stub until the test ticket (ENG-441). TLS roots: `rustls-tls-webpki-roots`. Windows: pnpm needed `--config.engine-strict=false` because its shim runs Node 24.14.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: first public exchange trade driver
