---
title: "OXB-8.2 Mark price: EMA basis, cap, publish"
id: OXB-8.2
kind: phase
plan: OXB-8
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-2
blocked_by: [OXB-8.1, OXB-4.5]
specs: [RSK-1, RSK-6, MKD-23]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 9
---

# OXB-8.2 Mark price: EMA basis, cap, publish

Plan: [OXB-8](./plan)

## Goal

Mark ticks published every 250 ms.

## Spec

RSK-1, RSK-6, MKD-23; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/risk/src/mark.rs`, `apps/rust-api/crates/app/src/mark/mod.rs`
- Modify: `apps/rust-api/crates/engines/risk/src/lib.rs` (module and exports),
  `apps/rust-api/crates/app/src/lib.rs` (`pub mod mark`), `apps/rust-api/crates/app/Cargo.toml`
  (`oxb_engine_risk`, `oxb_infra_index`, `rust_decimal`, `serde`), `apps/rust-api/Cargo.lock`,
  `apps/specs/specs/oxbourse/futures.md` (RSK-6), `apps/specs/specs/oxbourse/market-data.md` (MKD-23)

## Steps

1. No `pnpm gen` target covers engine math or an engine feed; written by hand on the pattern of
   `oxb_infra_index::service` (grid) and `oxb_app::marketdata` (stream publishing).
2. `oxb_engine_risk::MarkPricer` (pure, integer ticks, EMA in 10⁻⁹ tick): basis sample from mid,
   else last, clamped to ± cap; EMA 2 / (N + 1); mark = index + capped EMA truncated toward index.
3. `oxb_app::mark`: `MarkTick` (event and frame), `MarkLog` (`evt.mark_<symbol>.0`, restore),
   `MarkFeed::step` (pure per step), `run_mark` (live 250 ms grid driver).
4. Spec: RSK-6 (mark mechanics), MKD-23 (mark tick and frame shape).

## Acceptance

- [x] Mark = index + EMA(basis, 60 s), basis from mid (else last), clamped to ± `MARK_BASIS_CAP_BPS`
      of index; integer, deterministic; mark never leaves the band (RSK-1, RSK-6).
- [x] Each 250 ms step appends `evt.mark_<symbol>.0` (idempotent id) and publishes `mark.<symbol>`
      in the MKD-23 shape; a restart restores the EMA from the last tick.

## Gates

- [x] `pnpm gates:rust`; plan branch merged and gates run again.

## Notes

- `run_mark` is a library driver like `oxb_app::marketdata::run_feed`: the `risk` service in
  `crates/app/src/service.rs` is still a skeleton, so starting it (with the perp symbols, their
  tick sizes and the shared `MarketBoard` of the perp shard) is wiring for the phase that boots the
  risk service (OXB-8.5 / 8.7). `MARK_INDEX_MAX_AGE_MS`, `MARK_BASIS_CAP_BPS`,
  `MARK_EMA_WINDOW_MS` are constants with config-ready constructors, not env yet.
- The base had no MKD-23: it is added here as the mark tick / frame shape.
- Table tests of the mark (RSK-40) belong to OXB-8.12.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 9m: oxb_engine_risk MarkPricer (integer EMA basis 60 s, mid else last, cap 50 bps band, truncated toward index); oxb_app::mark MarkTick, MarkLog evt.mark_<symbol>.0 with EMA restore, MarkFeed::step, run_mark 250 ms driver publishing mark.<symbol>; spec RSK-6, MKD-23
