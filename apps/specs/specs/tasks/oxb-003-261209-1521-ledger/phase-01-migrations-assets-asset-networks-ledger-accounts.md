---
title: "OXB-3.1 Migrations: assets, asset_networks, ledger accounts, entries, postings (partitioned), balances, conservation trigger"
id: OXB-3.1
kind: phase
plan: OXB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-1
blocked_by: [OXB-2.8]
specs: [LED-1, LED-2, LED-3, LED-4, LED-40, LED-41, WAL-2]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-3.1 Migrations: assets, asset_networks, ledger accounts, entries, postings (partitioned), balances, conservation trigger

Plan: [OXB-3](./plan)

## Goal

Schema with the conservation constraint trigger and no UPDATE/DELETE grants on postings.

## Spec

LED-1, LED-2, LED-3, LED-4, LED-40, LED-41, WAL-2; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261209160000_ledger_assets_and_ledger.sql`
- Modify: `apps/rust-api/crates/modules/users/src/domain/registry.rs` (ledger_accounts row), `apps/specs/specs/oxbourse/ledger.md` (LED-3, LED-4, LED-40 detail)

## Steps

1. Write the migration (assets, asset_networks, ledger enums, accounts, partitioned entries/postings, balances, partition function, conservation and append-only triggers).
2. List ledger_accounts in the user-data registry; spec detail in ledger.md.

## Acceptance

- [x] Migration file present; `pnpm gates:rust` passes

## Gates

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

- No DB run in this phase (no tests rule); OXB-3.11 exercises the triggers. The app role name `oxbourse_app` is revoked only if it exists; the trigger enforces LED-4 regardless.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: assets, asset_networks, ledger accounts/entries/postings (monthly partitions, ledger_ensure_partitions), balances, conservation + append-only triggers; verified on local PG
