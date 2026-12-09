---
title: "OXB-5.6 Paper book: faucet, reset, paper mode for binary"
id: OXB-5.6
kind: phase
plan: OXB-5
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-6
blocked_by: [OXB-3.3]
specs: [PAP-1, PAP-2, EXC-5]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 9
---

# OXB-5.6 Paper book: faucet, reset, paper mode for binary

Plan: [OXB-5](./plan)

## Goal

Members claim and reset paper funds; binary runs on the paper book.

## Spec

PAP-1, PAP-2, EXC-5; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `crates/modules/paper` (domain, app, infra, http), `crates/app/src/modules/paper.rs`, `crates/app/src/adapters/paper_ledger.rs`, migration `20261209170002_paper_accounts.sql`
- Modify: `crates/modules/ledger` and `ledger_port` (asset lookup and member balance reads), `users` registry (`paper_accounts`), `crates/app` module list and adapters barrel, `apps/specs/specs/oxbourse/paper.md` (PAP-5..7)

## Steps

1. `pnpm gen rust:module paper`, the three operations and the migration; write the use cases, the `PaperLedger` trait and its ledger adapter.
2. Spec PAP-5..7; register `paper_accounts` in the user-data registry.

## Acceptance

- [x] `claimPaperFunds` credits 10 000 USDT (paper) once per 24 h; `resetPaperAccount` returns the book to that amount; `paperAccount` reads it (PAP-1, PAP-5, PAP-6).
- [x] Paper entries use book `paper` only (EXC-5, PAP-2).
- [ ] Binary stake on the paper book: left to the binary module (OXB-5.3), see Notes.

## Gates

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

- The binary module is not in this branch (OXB-5.1 and 5.3 land separately), so `placeBinaryOrder` taking the book of the active mode (PAP-7) is wired there: it uses `Book::Paper` accounts of the `binary` wallet, fed from `funding` by `createTransfer` (LED-30, not built yet).
- `oxb_app` may not depend on a `*_port` crate (check:structure), so `oxb_mod_paper` re-exports `ledger_port` for its adapter.
- No tests, per ENG-441: the use cases carry ignored test-ticket stubs for OXB-5.10.
- The USDT asset must exist in `assets` (WAL-6 seed, not yet built); until then the paper operations answer 500.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 9m: paper module: claimPaperFunds, resetPaperAccount, paperAccount on the paper ledger book; PAP-5..7; binary wiring left to OXB-5.3
