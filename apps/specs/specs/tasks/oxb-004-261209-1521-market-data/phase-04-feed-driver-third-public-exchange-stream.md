---
title: "OXB-4.4 Feed driver: third public exchange stream"
id: OXB-4.4
kind: phase
plan: OXB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-4
blocked_by: [OXB-4.1]
specs: [MKD-1]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 1
---

# OXB-4.4 Feed driver: third public exchange stream

Plan: [OXB-4](./plan)

## Goal

Driver passes the feed contract suite against recorded messages.

## Spec

MKD-1; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/infra/feeds/src/source3.rs`
- Modify: `apps/rust-api/crates/infra/feeds/Cargo.toml` (feature `source3`, `tokio-tungstenite`), `apps/rust-api/crates/infra/feeds/src/lib.rs` (`mod source3`)

## Steps

1. `source3` feature: public `trades` stream, subscribe, text ping, `decode` of recorded messages, `PriceFeed` impl.

## Acceptance

- [x] `Source3Feed` implements `PriceFeed`; `source3::decode` maps recorded messages to ticks (contract suite itself is the test ticket).

## Gates

- [x] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

Third source chosen: source 3 (names only in `source3.rs`); assumes 4.2/4.3 took other exchanges. `tokio-tungstenite =0.29.0` is pinned in the feeds crate manifest, not the workspace, to avoid a conflict with 4.2/4.3 (hoist later). `Cargo.toml`/`lib.rs` feature lines will conflict textually with 4.2/4.3; keep all.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 1m: source3 feed driver (public trades stream, decode, ping)
