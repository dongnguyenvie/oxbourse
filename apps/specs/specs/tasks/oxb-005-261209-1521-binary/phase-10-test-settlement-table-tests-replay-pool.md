---
title: "OXB-5.10 Test: settlement table tests, replay, pool conservation"
id: OXB-5.10
kind: phase
plan: OXB-5
status: done
area: test
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-10
blocked_by: [OXB-5.1, OXB-5.2, OXB-5.3, OXB-5.4, OXB-5.5, OXB-5.6, OXB-5.7, OXB-5.8, OXB-5.9, OXB-5.11]
specs: [BIN-17]
created: 2026-12-09
updated: "2026-12-09"
order: 10
started: "2026-12-09"
rerun: yes
minutes: 14
finished: "2026-12-09"
---

# OXB-5.10 Test: settlement table tests, replay, pool conservation

Plan: [OXB-5](./plan)

## Goal

BIN-17 suites pass.

## Spec

BIN-17; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/app/tests/binary_flows.rs`, `binary_http.rs`, `paper_http.rs`,
  `binary_common/mod.rs`, `fixtures/binary_index_btcusdt.jsonl` (all under
  `apps/rust-api/crates/app/tests/`)
- Modify: the `#[cfg(test)]` blocks of `apps/rust-api/crates/modules/binary/src/**` and
  `apps/rust-api/crates/modules/paper/src/**` (test stubs replaced)

## Steps

1. Domain table tests in `binary/src/domain/{settlement,orders,rounds}.rs` and
   `paper/src/domain/mod.rs`.
2. Postgres flows (`binary_flows.rs`): real repositories, real ledger adapter, fixed clock, the
   recorded index file on the memory event log through `IndexLogTicks`.
3. HTTP matrix of the binary and paper operations on the booted app (`binary_http.rs`,
   `paper_http.rs`).

## Acceptance

- [x] Settlement table: win, lose, tie, void (missing lock tick, missing settle tick), floor of
      EXC-11 at rate 0.8333, real and paper books (BIN-12, BIN-14, BIN-23)
- [x] Replay of the recorded index file gives the same rounds, prices, tick ids and payouts
      (EXC-22, BIN-20)
- [x] Pool + members sum unchanged by every run and every stake, scenario and seeded random
      rounds (BIN-17); one `binary_payout` entry per paid order, none for a loser
- [x] Settlement resumes after an injected crash, concurrent runs and a replayed payout key pay
      once (BIN-13)
- [ ] All suites green: blocked by OXB-5.11 (paper reset with an open paper binary stake)

## Gates

- [x] `pnpm gates:rust`, `pnpm format:check`

## Notes

- Run: `TEST_DATABASE_URL=<migrated Postgres> cargo test -p oxb_app --test binary_flows --test
  binary_http --test paper_http`; without it the suites print `skipped`.
- `binary_flows.rs` tests run one at a time (a static mutex): `binary.advance-rounds` moves the
  rounds of every symbol. Times are an hour ahead of now, inside the ledger partitions (LED-40).
- Exposure totals of a round count paper and real orders together (BIN-21 does not split them by
  book); the tests assert the current behaviour.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): waiting for OXB-5.11
- 2026-12-09 blocked → done (Dong Nguyen): suites pass after OXB-5.11
