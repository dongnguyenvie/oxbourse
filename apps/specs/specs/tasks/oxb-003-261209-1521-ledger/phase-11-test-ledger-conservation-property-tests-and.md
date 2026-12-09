---
title: "OXB-3.11 Test: ledger conservation property tests and idempotency replay"
id: OXB-3.11
kind: phase
plan: OXB-3
status: done
area: test
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-11
blocked_by: [OXB-3.1, OXB-3.2, OXB-3.3, OXB-3.4, OXB-3.5, OXB-3.6, OXB-3.7, OXB-3.8, OXB-3.9, OXB-3.10, OXB-3.12, OXB-3.13]
specs: [LED-51, LED-20]
created: 2026-12-09
updated: "2026-12-10"
order: 11
started: "2026-12-09"
rerun: yes
minutes: 40
finished: "2026-12-10"
---

# OXB-3.11 Test: ledger conservation property tests and idempotency replay

Plan: [OXB-3](./plan)

## Goal

proptest suites of LED-51 pass.

## Spec

LED-51, LED-20; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/modules/ledger/tests/ledger_properties.rs`,
  `apps/rust-api/crates/modules/ledger/tests/ledger_pg.rs`,
  `apps/rust-api/crates/modules/ledger/tests/ledger_guards.rs`,
  `apps/rust-api/crates/modules/ledger/tests/ledger_reconcile.rs`,
  `apps/rust-api/crates/app/tests/ledger_http.rs`, `apps/rust-api/crates/app/tests/assets_http.rs`
- Modify: `apps/rust-api/crates/modules/ledger/Cargo.toml` (dev-dependencies, `proptest` 1.12.0
  pinned without the fork runner), `Cargo.lock`, the unit tests of `ledger/src/domain/` (mod,
  reconcile, adjustment); the ignored placeholder tests of the ledger and assets operations these
  suites cover are removed.

## Steps

1. Domain unit tests: `deltas` / `apply` / `entry_book` / `fingerprint` / `replay` rules, a
   proptest that balanced random entries conserve per asset and one changed amount is refused;
   reconciliation `totals` and `RunStatus::of`; four-eyes `decidable_by` and `reason`.
2. LED-51 on Postgres (`ledger_properties.rs`): random sequences of deposits, withdrawals,
   transfers, holds (place, release, capture to the fee account or another member), trades with
   fees, fees, reversals, replays, conflicts and unbalanced attempts, against an in-memory model;
   after every step LED-3 per entry, Σ balances = 0 per asset, no member balance < 0, locked =
   Σ open holds, cache = postings = model; at the end every entry and hold placement replayed
   changes nothing. `LEDGER_PROPTEST_CASES` (default 48).
3. `ledger_pg.rs`: replay / conflict (409) / per-book keys / concurrent same-key posts write once;
   concurrent opposite transfers conserve without deadlock; `INSUFFICIENT_FUNDS` leaves the key
   free; holds placed, replayed, released, captured exactly once, concurrent closes post one entry;
   the deferred trigger refuses raw unbalanced / single-posting / asset-mismatch entries; the
   ledger-writer keys, replay after a cursor reset posts nothing, an undecodable
   event stops it before the event.
4. `ledger_guards.rs` (own binary, serialised: its TRUNCATE and partition DDL could deadlock
   concurrent posts): UPDATE / DELETE / TRUNCATE refused; the maintenance job guards every
   partition and is idempotent; new partitions guarded at creation.
5. `ledger_reconcile.rs`: ok run, corrupted cached and locked balances → `balance_cache` and
   `locked_holds` drift rows, metric values, one outbox event, nothing corrected; staff run
   replayed does nothing; outbox event rolls back with its transaction; partition job idempotent.
6. HTTP (`ledger_http.rs`, `assets_http.rs`): member balances, history, transfers (replay,
   conflict, member-scoped keys, validation); staff RBAC, four-eyes adjustments with audit,
   reconciliation runs; the ledger operations and tags in the contract; the asset registry reads
   and staff writes with `assets.changed` and audit.

## Acceptance

- [x] proptest suites of LED-51 pass (48 cases by default, 300 run once locally)
- [x] idempotency replay (LED-20, LED-22) covered for `post`, holds, the writer and
      `createTransfer`
- [ ] `partitions_are_guarded_when_created` passes: fix phase OXB-3.12

## Gates

- [x] `pnpm gates:rust`; `pnpm format:check`
- [x] suites run against a throwaway Postgres (`TEST_DATABASE_URL`)

## Notes

- Run: `TEST_DATABASE_URL=postgres://… cargo test -p oxb_mod_ledger` and
  `cargo test -p oxb_app --test ledger_http --test assets_http` (a migrated Postgres; skipped
  without it). The reconciliation suite reads the whole ledger, so it is its own test binary.
- Bug found: partitions are created without their TRUNCATE guard until the first maintenance run
  (LED-4) → OXB-3.12. No implementation code changed here.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): waiting for OXB-3.12
- 2026-12-09 blocked → done (Dong Nguyen): suites pass after OXB-3.12
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-3.13
- 2026-12-10 blocked → done (Dong Nguyen): ledger_reconcile isolated by OXB-3.13
