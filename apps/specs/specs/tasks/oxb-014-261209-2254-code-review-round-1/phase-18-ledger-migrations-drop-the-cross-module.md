---
title: "OXB-14.18 Ledger migrations: drop the cross-module FK; enum columns per ENG-104"
id: OXB-14.18
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-18
blocked_by: [OXB-14.4]
specs: [ENG-104, ENG-129, ENG-593]
created: 2026-12-09
updated: "2026-12-10"
order: 18
started: "2026-12-10"
finished: "2026-12-10"
minutes: 48
---

# OXB-14.18 Ledger migrations: drop the cross-module FK; enum columns per ENG-104

Plan: [OXB-14](./plan)

## Goal

No ledger table references an assets table, and enum-like columns follow ENG-104 (or ENG-104 records the money-table exception).

## Spec

ENG-104, ENG-129, ENG-593; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** `apps/rust-api/migrations/20261209170700_ledger_adjustments.sql:29`: `FOREIGN KEY ("asset_id") REFERENCES "assets"`, while the ledger's first migration says assets and ledger are separate modules with bare uuids (ENG-129, ENG-593). `check:migrations` does not look at `REFERENCES`.
- **P2** `20261209170000_ledger_assets_and_ledger.sql:56` `CREATE TYPE "ledger_book" AS ENUM`, `20261209170603:68` `CHECK ("status" IN (...))`, `20261209170601:21` candles interval CHECK: ENG-104 keeps columns `text` with no Postgres enum or per-value CHECK. Owner decision: for money tables a DB guard may be wanted; then write the exception into ENG-104.

## Expected

A new migration (`pnpm gen rust:migration ledger drop-asset-fk`, never edit an applied one) and either new migrations for the enum columns or an ENG-104 exception.

## Files owned

- Create: `apps/rust-api/migrations/<new>_ledger_*.sql`
- Modify: `apps/rust-api/crates/modules/ledger/src/infra/mod.rs` (casts, if the type changes), `apps/specs/specs/oxbourse/engineering.md` (ENG-104 only if the exception is chosen)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 48m: Dropped ledger_adjustments asset FK; ledger native enums became text + CHECK (migration 20261210190100); ENG-104 money-table exception; ledger tests pass on migrated PG
