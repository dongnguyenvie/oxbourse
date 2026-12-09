---
title: "OXB-3.3 Module ledger domain: post entry, balance cache, holds, insufficient funds"
id: OXB-3.3
kind: phase
plan: OXB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-3
blocked_by: [OXB-3.1]
specs: [LED-3, LED-5, LED-6, LED-10, LED-11, LED-21]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-3.3 Module ledger domain: post entry, balance cache, holds, insufficient funds

Plan: [OXB-3](./plan)

## Goal

`ledger_port::post` writes balanced entries with row locks in account order and enforces LED-6.

## Spec

LED-3, LED-5, LED-6, LED-10, LED-11, LED-21; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/ledger/**` (generator `rust:module ledger`), `apps/rust-api/crates/modules/ledger_port/**`, `apps/rust-api/crates/app/src/modules/ledger.rs`, `apps/rust-api/migrations/20261209170001_ledger_holds.sql`
- Modify: `apps/rust-api/crates/app/{Cargo.toml,src/modules/mod.rs}`, `apps/rust-api/Cargo.lock`, `apps/rust-api/crates/kernel/core/src/codes.rs` + `packages/core/src/constants/error-code.constant.ts` (`LEDGER_UNBALANCED`, `INSUFFICIENT_FUNDS`), `apps/specs/specs/oxbourse/ledger.md` (LED-11 detail, LED-12)

## Steps

1. `pnpm gen rust:module ledger`, `pnpm gen rust:migration ledger holds`.
2. Port DTOs (`ledger_port`), domain rules (conservation, signed deltas, LED-6), sqlx store, `Ledger` service (`account`, `balances`, `post`, `place_hold`, `release_hold`, `capture_hold`), exposed by `LedgerModule::ledger()`.

## Acceptance

- [x] `Ledger::post` checks LED-3, locks `ledger_balances` rows `FOR UPDATE` in account-id order (LED-21), refuses member < 0 (LED-6), updates cached balances with version (LED-5)
- [x] Holds placed available→locked and closed exactly once (LED-10, LED-11)

## Gates

- [x] `pnpm gates:rust`

## Notes

- Idempotency (LED-20) is left to OXB-3.4: `post` stores the key but does not dedupe yet.
- No adapter in `oxb_app/adapters` yet: consumers (OXB-3.4/3.5) declare their trait and adapt `LedgerModule::ledger()`.
- New error codes have no web i18n keys yet (OXB-3.8 when they reach the UI).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: ledger + ledger_port crates; Ledger::post (LED-3/5/6/21), holds table + place/release/capture (LED-10/11); LED-12 spec; codes LEDGER_UNBALANCED, INSUFFICIENT_FUNDS
