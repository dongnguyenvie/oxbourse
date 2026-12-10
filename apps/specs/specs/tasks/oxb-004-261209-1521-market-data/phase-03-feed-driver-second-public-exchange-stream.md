---
title: "OXB-4.3 Feed driver: second public exchange stream"
id: OXB-4.3
kind: phase
plan: OXB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-3
blocked_by: [OXB-4.1]
specs: [MKD-1]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
---

# OXB-4.3 Feed driver: second public exchange stream

Plan: [OXB-4](./plan)

## Goal

Driver passes the feed contract suite against recorded messages.

## Spec

MKD-1; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/infra/feeds/src/source2.rs`, `apps/rust-api/crates/infra/feeds/fixtures/source2_trades.jsonl`
- Modify: `apps/rust-api/crates/infra/feeds/Cargo.toml` (feature `source2`), `apps/rust-api/crates/infra/feeds/src/lib.rs` (`pub mod source2`)

## Steps

1. Feature `source2` and module `source2` in `oxb_infra_feeds`; `Source2Feed` subscribes `publicTrade.<symbol>` on the public spot endpoint (no key), JSON ping every 20 s, `decode` turns a frame into ticks.
2. Recorded frames in `fixtures/source2_trades.jsonl` for the contract suite.

## Acceptance

- [x] `Source2Feed` implements `PriceFeed`; `decode` of the recorded frames yields ticks in order (the contract test itself is OXB-4.9, ENG-441).

## Gates

- [x] `pnpm gates:rust`; clippy with `--features source2,source3,contract` clean

## Notes

Source assigned by the coordinator: source2 (4.2 the first public exchange, 4.4 source3). Pings are sent only after 20 s of silence; the run loop's 10 s heartbeat reconnects first on a silent stream, so ping matters only for the handshake-idle case. Not run against the live endpoint.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: source2 driver (feature source2, src/source2.rs, publicTrade stream, no key) with recorded-frame fixture
