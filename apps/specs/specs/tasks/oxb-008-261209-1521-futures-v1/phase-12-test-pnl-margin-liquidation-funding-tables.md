---
title: "OXB-8.12 Test: PnL, margin, liquidation, funding tables, conservation, replay"
id: OXB-8.12
kind: phase
plan: OXB-8
status: done
area: test
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-12
blocked_by: [OXB-8.1, OXB-8.2, OXB-8.3, OXB-8.4, OXB-8.5, OXB-8.6, OXB-8.7, OXB-8.8, OXB-8.9, OXB-8.10, OXB-8.11, OXB-8.14, OXB-8.15, OXB-8.16]
specs: [RSK-40]
created: 2026-12-09
updated: "2026-12-09"
order: 12
started: "2026-12-09"
rerun: yes
minutes: 12
finished: "2026-12-09"
---

# OXB-8.12 Test: PnL, margin, liquidation, funding tables, conservation, replay

Plan: [OXB-8](./plan)

## Goal

RSK-40 suites pass.

## Spec

RSK-40; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/risk/tests/tables.rs`, `apps/rust-api/crates/engines/risk/tests/conservation.rs`,
  `apps/rust-api/crates/engines/risk/tests/replay.rs`, `apps/rust-api/crates/app/tests/futures_flows.rs`
- Modify: `apps/rust-api/crates/modules/futures/src/domain/position.rs`,
  `apps/rust-api/crates/modules/futures/src/domain/risk_loop.rs` (their unit tests only)

## Steps

1. Pure table tests of `oxb_engine_risk` against the worked examples of futures.md and hand-computed cases.
2. Seeded property tests (a fixed xorshift, no new dependency) for per-symbol conservation.
3. Crash-replay of the mark pricer, premium sampler and liquidator from what a restart reads back.
4. Postgres flows: the module's use cases, the real perp shard on the memory event log, the real projector and ledger.

## Acceptance

- [x] Tables: PnL (RSK-2, RSK-4, RSK-5), margin worked examples (RSK-3, RSK-6, RSK-7, RSK-10..13), liquidation settlement and stages (RSK-21, RSK-24..26), funding rate, sampler and payments (RSK-30, RSK-31, RSK-33), mark (RSK-8), FUT-10
- [x] Property: Σ realized PnL + fees + funding + insurance flows = 0 per symbol; pnl account empty once flat (RSK-4, RSK-40)
- [x] Crash-replay at any step gives the same marks, rates and liquidation commands (RSK-23, EXC-22); fails before the first basis sample (OXB-8.14)
- [x] Postgres: fills, partial and full liquidation into the fund, RSK-22 pause, funding once (RSK-34), leverage re-hold (RSK-10), FUT-10 cancels
- [ ] Fix phases OXB-8.14, OXB-8.15, OXB-8.16 green

## Gates

- [x] `cargo clippy -p oxb_engine_risk -p oxb_mod_futures -p oxb_app --all-targets -- -D warnings`; `cargo fmt`
- [x] `cargo test -p oxb_engine_risk`; `cargo test -p oxb_mod_futures --lib`; `TEST_DATABASE_URL=… cargo test -p oxb_app --test futures_flows`

## Notes

- Suites: `oxb_engine_risk` `tests/tables.rs` (47 table tests), `tests/conservation.rs` (300 + 200 seeded
  symbol lives), `tests/replay.rs` (determinism and a crash at every 37th step); futures domain
  `settle_fill_flows` (FUT-13 flow table and a 20 000-case identity grid) and `funding_effect` (RSK-34);
  `oxb_app` `tests/futures_flows.rs` on Postgres (`TEST_DATABASE_URL`), each test on its own market,
  settle asset (own insurance fund) and shard (own projection cursor).
- Bugs filed: OXB-8.14 (mark EMA restored as `Some(0)` when no sample was taken yet: marks diverge after
  a restart), OXB-8.15 (a member's own loss past its margin drives the fund below zero with no RSK-22
  pause or alert), OXB-8.16 (`pnl:<SYMBOL>` breaks the ledger's system-name check for symbols over 12
  characters; the projector of the shard then retries forever).
- Stop, stop-limit and TP/SL through the risk service are not built: four ignored stubs in
  `tests/tables.rs` name the trigger phase (FUT-3, FUT-6..10).
- The ledger-writer path of funding is gone (RSK-34): funding is tested through `apply_funding`, the
  risk loop's own feeds (`run_mark`, `run_funding`, `follow_marks`) are not started by these suites.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): waiting for OXB-8.14
- 2026-12-09 waiting for OXB-8.15 too
- 2026-12-09 waiting for OXB-8.16 too
- 2026-12-09 blocked → done (Dong Nguyen): All futures_flows (8) and oxb_engine_risk suites pass on Postgres with 8.14, 8.15 and 8.16 merged; 4 stop/TP-SL stubs stay ignored for OXB-8.17; the pnl helper of the flows harness uses pnl_account
