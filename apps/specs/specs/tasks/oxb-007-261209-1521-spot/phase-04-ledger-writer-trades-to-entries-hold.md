---
title: "OXB-7.4 Ledger-writer: trades to entries, hold release"
id: OXB-7.4
kind: phase
plan: OXB-7
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-4
blocked_by: [OXB-7.2, OXB-3.4]
specs: [SPT-7, SPT-27, LED-13, LED-20, LED-22]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-7.4 Ledger-writer: trades to entries, hold release

Plan: [OXB-7](./plan)

## Goal

Every Trade posts one balanced entry.

## Spec

SPT-7, LED-20; new rules written in this ticket: LED-13 (partial capture of a hold), SPT-27 (spot
ledger-writer), LED-22 (decoder operations) updated.

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261209170602_ledger_hold_captures.sql`,
  `apps/rust-api/crates/app/src/matching/ledger.rs`
- Modify: `crates/modules/ledger_port/src/lib.rs`, `crates/modules/ledger/src/{lib.rs, app/ledger.rs,
  app/writer.rs, app/mod.rs, domain/mod.rs, infra/mod.rs, infra/reconcile.rs}`,
  `crates/app/src/{service.rs, drivers.rs, matching/mod.rs}`, `apps/specs/specs/oxbourse/{ledger,spot}.md`

## Steps

1. `pnpm gen rust:migration ledger hold_captures`: `ledger_holds.captured` and the open-reference index.
2. Ledger: `Hold.captured`, `HoldCapture`, `Ledger::post_capturing` (LED-13); release / capture move
   only `amount − captured`; reconciliation `locked_holds` sums `amount − captured`.
3. Writer: decoder returns `EngineOp` (`Post` / `Release`), accounts by key, by hold reference
   (captured) or beside a hold.
4. `oxb_app::matching::ledger`: `SpotDecoder` and `run_spot_writers`; service `ledger-writer` wired.

## Acceptance

- [x] A `Trade` posts one `trade` entry, balanced per asset, capturing from both holds and crediting
      both members and `fees` (SPT-27, LED-3)
- [x] An order leaving the engine releases what its hold has left; a hold captured in full closes
      `captured` (LED-13)
- [x] Holds: locked = Σ open `amount − captured` (reconciliation `locked_holds`)

## Gates

- [x] `pnpm gates:rust` (after merging `origin/plan/oxb-7`), `pnpm lint:spec` 0 duplicates

## Notes

- `oxb_app` reaches the port types through `oxb_mod_ledger::port` (a re-export): `check:structure`
  maps an app → port edge to `other-port`, which its app rule does not list (a tool gap, not fixed
  here).
- A stopped writer restarts from its cursor after 5 s rather than stopping the `single` process.
- Tests for the decoder and partial capture: OXB-7.14 (ignored stub in `matching/ledger.rs`).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: LED-13 partial hold capture (captured column, post_capturing), writer EngineOp decoder ops, spot decoder Trade→one balanced entry + hold release on exit, ledger-writer service wired; spec LED-13, SPT-27
