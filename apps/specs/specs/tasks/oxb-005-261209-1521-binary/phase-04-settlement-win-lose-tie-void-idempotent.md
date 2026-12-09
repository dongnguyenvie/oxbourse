---
title: "OXB-5.4 Settlement: win, lose, tie, void, idempotent resume"
id: OXB-5.4
kind: phase
plan: OXB-5
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-4
blocked_by: [OXB-5.2, OXB-5.3]
specs: [BIN-12, BIN-13, BIN-14, BIN-23]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-5.4 Settlement: win, lose, tie, void, idempotent resume

Plan: [OXB-5](./plan)

## Goal

Rounds settle every order exactly once with keys of LED-20.

## Spec

BIN-12, BIN-13, BIN-14; the settlement detail is written into the spec as BIN-23 (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/modules/binary/src/domain/settlement.rs`,
  `apps/rust-api/crates/modules/binary/src/app/settle_rounds.rs`,
  `apps/rust-api/crates/modules/binary/src/infra/settlement.rs`,
  `apps/rust-api/crates/app/src/adapters/binary_ledger.rs`
- Modify: `apps/rust-api/crates/modules/binary/{Cargo.toml,src/lib.rs,src/app/mod.rs,src/app/advance_rounds_job.rs,src/domain/mod.rs,src/domain/jobs.rs,src/infra/mod.rs}`,
  `apps/rust-api/crates/app/src/adapters/mod.rs`, `apps/rust-api/crates/app/src/modules/binary.rs`,
  `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/binary.md` (BIN-23)

## Steps

1. Domain `settlement.rs`: round result from the prices (up, down, tie, void), `settle_order`
   (winner `stake + floor(stake × rate)` with `Rounding::AGAINST_MEMBER_CREDIT`, tie and void
   refund, loser 0), key `binary:<roundId>:<orderId>`, quote asset of the symbol code.
2. App: `BinaryLedger` (asset id, `post_payout`) and `SettlementRepository` traits in `app/mod.rs`;
   `settle_rounds` runs at the end of `binary.advance-rounds`: one transaction per order (lock while
   `open` with `SKIP LOCKED`, post, close guarded on `open`), then `settling` → `settled` when no
   order is `open`.
3. Infra `PgSettlementRepository`; adapter `BinaryLedgerAdapter` (pool = system `binary_pool`,
   wallet `binary`, `available`, order's book) registered in `modules/binary.rs`.
4. Spec BIN-23.

## Acceptance

- [x] Win, lose, tie and void give `won` / `lost` / `tie` / `void` with the BIN-12 payout (BIN-12, BIN-14)
- [x] Each paid order posts one `binary_payout` entry keyed `binary:<roundId>:<orderId>` (LED-20)
- [x] A rerun or crash mid-round settles only the `open` orders; a round is `settled` only with none left (BIN-13)
- [x] Paper orders post to the paper book and the paper `binary_pool` (PAP-7)

## Gates

- [x] `pnpm gates:rust`

## Notes

- OXB-5.3 (placeBinaryOrder) must post the stake to the same pool account: system `binary_pool`,
  wallet `binary`, sub-balance `available`, the order's book, the symbol's quote asset
  (`oxb_mod_binary::POOL_ACCOUNT`); it can add its stake method to `BinaryLedger` and
  `BinaryLedgerAdapter` (expect a small merge in `app/mod.rs`, `lib.rs` and the adapter). It must
  also insert orders only while the round is `open` (guarded update of the round totals), so no
  order reaches a `settling` round after it is settled.
- Realtime `binary.order` / `binary.round` on settlement is OXB-5.5; the job tests are OXB-5.10
  (ignored stubs in `settlement.rs` and `settle_rounds.rs`).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: settle_rounds in binary.advance-rounds: won/lost/tie/void per BIN-12/14, one binary_payout entry per paid order keyed binary:<roundId>:<orderId>, per-order tx with SKIP LOCKED and open-guarded close, settling->settled when no open order; BinaryLedgerAdapter (system binary_pool, wallet binary, order book); spec BIN-23
