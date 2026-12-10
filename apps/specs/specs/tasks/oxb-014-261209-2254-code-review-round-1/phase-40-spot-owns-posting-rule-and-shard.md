---
title: OXB-14.40 Spot owns the trade posting rule and the matching shard runner
id: OXB-14.40
kind: phase
plan: OXB-14
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-40
blocked_by: [OXB-14.19, OXB-14.20, OXB-14.27, OXB-14.32]
specs: [ENG-580, ENG-581, ENG-583, SPT-7, LED-22]
created: 2026-12-10
updated: "2026-12-10"
order: 40
started: "2026-12-10"
finished: "2026-12-10"
minutes: 26
---

# OXB-14.40 Spot owns the trade posting rule and the matching shard runner

Plan: [OXB-14](./plan)

## Goal

Spot's posting rule (`trade_entry`, SPT-7) and the matching shard runner live in `oxb_mod_spot`; `oxb_app` only starts them for the `matching` and `ledger_writer` roles (ENG-580, decision of OXB-14.20).

## Spec

ENG-580 (`app` wiring only; a service lives in the module that owns its rules), ENG-581 (add the edge `modules/<m>` → `engines/*`, pure crates, to the rule and to `check:structure`), ENG-583, SPT-7, SPT-23..27, LED-22.

## Files owned

- Create: `apps/rust-api/crates/modules/spot/src/app/` service files (shard runner, snapshot store, spot ledger decoder with `trade_entry`), named per ENG-582
- Modify: `apps/rust-api/crates/modules/spot/{Cargo.toml,src/lib.rs}`, `apps/rust-api/crates/modules/ledger_port/src/**` and `apps/rust-api/crates/modules/ledger/src/app/**` (the engine entry types `EngineEntry`, `EngineAccount`, `EnginePosting`, `EngineOp`, `EventDecoder` move to the port), `apps/rust-api/crates/app/src/matching/**` (removed or reduced to the start of the role), `apps/rust-api/crates/app/src/adapters/spot_matching.rs`, `apps/rust-api/crates/app/src/{lib,run,service}.rs`, `apps/rust-api/crates/app/tests/**` that name the moved items, `apps/rust-api/tools/check_structure/check-structure.mjs` (module → engine edge), `apps/specs/specs/oxbourse/engineering.md` (ENG-581)

## Steps

1. ENG-581 first: allow `modules/<m>` → `engines/*` in the rule and in `check-structure.mjs` (`EDGE_RULES` of `module`).
2. Move the engine entry types of `oxb_mod_ledger::app` that a decoder produces into `oxb_mod_ledger_port`; the ledger writer keeps the logic.
3. Move `SpotDecoder`, `trade_entry`, `hold_reference`, `FEES_ACCOUNT` and `run_spot_writers` from `crates/app/src/matching/ledger.rs` into the spot module; move `shard.rs`, `store.rs`, `ShardMap`, `ShardSettings` and `engine_busy` the same way. Keep behaviour byte for byte (same subjects, snapshot keys, references).
4. `oxb_app` keeps only the role start (`run_shard` / `run_spot_writers` called with `Deps` parts) and the adapters' type mapping (ENG-583).

## Acceptance

- [ ] `rg -n "fn trade_entry|fn run_shard" apps/rust-api/crates/app` finds nothing; both live in `crates/modules/spot`.
- [ ] `pnpm --filter rust-api check:structure` passes with the module → engine edge and no other new edge.
- [ ] The moved tests (spot flows, ledger writer, shard) pass unchanged in substance.

## Gates

- [ ] `pnpm gates:rust`, cargo tests of the crates touched (`oxb_app` and the module); no new tests beyond moving the existing ones (ENG-441).
- [ ] `pnpm lint:spec` 0 duplicates, `pnpm format:check`.

## Notes

From the decision of OXB-14.20 (plan Decisions): `oxb_app` is wiring only.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 26m: spot owns trade_entry, shard runner, store; ledger engine types in ledger_port; module->engine edge
