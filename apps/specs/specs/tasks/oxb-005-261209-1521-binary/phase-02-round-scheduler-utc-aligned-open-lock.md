---
title: "OXB-5.2 Round scheduler: UTC-aligned open, lock, settle with index ticks"
id: OXB-5.2
kind: phase
plan: OXB-5
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-2
blocked_by: [OXB-5.1, OXB-4.5]
specs: [BIN-2, BIN-3, BIN-14]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-5.2 Round scheduler: UTC-aligned open, lock, settle with index ticks

Plan: [OXB-5](./plan)

## Goal

Rounds advance deterministically from index events.

## Spec

BIN-2, BIN-3, BIN-14; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/binary/src/domain/rounds.rs`,
  `apps/rust-api/crates/modules/binary/src/domain/jobs.rs`,
  `apps/rust-api/crates/modules/binary/src/app/advance_rounds_job.rs`,
  `apps/rust-api/crates/app/src/adapters/binary_marketdata.rs`
- Modify: `apps/rust-api/crates/modules/binary/{Cargo.toml,src/lib.rs,src/app/mod.rs,src/domain/mod.rs,src/infra/mod.rs}`,
  `apps/rust-api/crates/app/src/modules/binary.rs`, `apps/rust-api/crates/app/src/adapters/mod.rs`
  (two lines), `apps/specs/specs/oxbourse/binary.md` (BIN-19, BIN-20), `Cargo.lock`

## Steps

1. `pnpm gen rust:job binary advance-rounds --cron "* * * * *"`, then the cron set to every second
   (6 fields).
2. `domain/rounds.rs`: UTC alignment (`aligned_open`, `rounds_to_ensure`), `RoundStatus`,
   `IndexTick`, `boundary_price` (BIN-3 window, BIN-14 void, grace for a late tick).
3. `app/mod.rs`: ports `IndexTicks` (market data, ENG-583) and `RoundRepository`;
   `app/advance_rounds_job.rs`: ensure current + next round, open, lock, move to `settling`, void.
4. `infra/mod.rs`: `PgRoundRepository`, every transition guarded on the status it leaves.
5. `oxb_app`: `BinaryModule::new(deps, index)` with `NoIndexTicks` until OXB-4.5 has a port.
6. Spec BIN-19 (job and transitions) and BIN-20 (prices from the index log only, grace, replay).

## Acceptance

- [x] Rounds created UTC-aligned, current and next per enabled symbol (BIN-2, BIN-19)
- [x] Lock / settle prices are the first index tick at or after the boundary within the window,
      tick id kept on the round (BIN-3, BIN-20)
- [x] No valid tick → `void` (BIN-14); a stale `scheduled` round → `void`
- [x] Transitions idempotent (status-guarded updates, `ON CONFLICT DO NOTHING`)

## Gates

- [x] `pnpm gates:rust`

## Notes

- OXB-4.5 (index aggregator) is not done: `crates/app/src/adapters/binary_marketdata.rs` has
  `NoIndexTicks` (always `None`), so every round voids at lock until OXB-4.5 adds an index port
  and an adapter replaces it there (implement `oxb_mod_binary::IndexTicks::first_at_or_after`).
- `BIN_PRICE_WINDOW_MS` / `BIN_PRICE_GRACE_MS` are constants in `domain/rounds.rs` (2000 each);
  making them config needs `kernel/config` (not owned here).
- OXB-5.4: settle rounds in `settling` (prices set) and refund every order of `void` rounds; set
  `settled` when every order has its entry (BIN-13). OXB-5.3: accept orders only on `open` rounds
  with `locks_at` > now. OXB-5.5: realtime `binary.round` is not published by the scheduler yet.
- The job runs in the worker role through the queue schedule; the `binary` engine service
  (`crates/app/src/service.rs`) is still a skeleton.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: advance-rounds job (every second): UTC-aligned current+next rounds, open, lock/settling on first index tick within BIN_PRICE_WINDOW_MS, void on missing index; IndexTicks port with NoIndexTicks until OXB-4.5; spec BIN-19, BIN-20
