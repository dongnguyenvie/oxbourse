---
title: "OXB-15.13 Binary: exposure per book; one failing round does not stop settlement"
id: OXB-15.13
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-15-13
blocked_by: []
specs: [BIN-13, BIN-14, BIN-15, BIN-18, PAP-7, EXC-5]
created: 2026-12-10
updated: "2026-12-10"
order: 13
started: "2026-12-10"
finished: "2026-12-10"
minutes: 87
---

# OXB-15.13 Binary: exposure per book; one failing round does not stop settlement

Plan: [OXB-15](./plan)

## Goal

Paper stakes never change the real book's exposure or totals, and settlement keeps paying out when one round or a disabled asset fails.

## Spec

BIN-13, BIN-14, BIN-15, BIN-18, PAP-7, EXC-5; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P0** `binary_rounds` has one `up_potential`/`down_potential` pair per round (`apps/rust-api/migrations/20261209170004_binary_symbols_rounds_orders.sql:45-48`); `add_exposure` adds every order whatever its book (`apps/rust-api/crates/modules/binary/src/infra/orders.rs:172-190`) and `check_exposure` reads the shared totals (`apps/rust-api/crates/modules/binary/src/app/place_binary_order.rs:102`). Free paper stakes on DOWN rebalance the round, so real UP stakes grow past the 10 000 USDT house cap without bound; paper alone can also fill the cap and block real bets. Public `upStake`/`downStake` mix both books.
- **P2** `apps/rust-api/crates/modules/binary/src/app/advance_rounds_job.rs:66,75`: `self.price_round(...).await?` inside the loops: one symbol's index read failure skips every symbol's lock, settle and `settle_rounds` (BIN-13).
- **P2** `apps/rust-api/crates/modules/binary/src/app/settle_rounds.rs:64-70` resolves the asset through `LedgerAssets::enabled` (`apps/rust-api/crates/app/src/adapters/ledger_assets.rs:28-36` returns `None` when disabled): disabling USDT leaves every open order `open` and every run failing (BIN-13, BIN-14).

## Expected

Exposure and stake totals per (round, book) (a migration adding paper columns or a per-book table), BIN-15 says "per round and book"; the job logs a failing round, continues and returns a retry at the end; settlement of existing orders ignores `enabled`.

## Files owned

- Create: `apps/rust-api/migrations/<ts>_binary_exposure_per_book.sql`
- Modify: `apps/rust-api/crates/modules/binary/src/infra/orders.rs`, `apps/rust-api/crates/modules/binary/src/app/{place_binary_order,advance_rounds_job,settle_rounds}.rs`, `apps/rust-api/crates/modules/binary/src/infra/rounds.rs` (totals), `apps/rust-api/crates/app/src/adapters/ledger_assets.rs` (an `any` lookup), `apps/specs/specs/oxbourse/binary.md` (BIN-15, BIN-18), `apps/specs/specs/oxbourse/paper.md` (PAP-7)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 1h 27m: Exposure and stake totals per (round, book): migration 20261210201300 adds paper_* columns to binary_rounds and backfills them, real up_*/down_* (and public upStake/downStake) hold real orders only; advance-rounds logs a failing symbol/round, continues, settles, then returns a retry; settlement looks the quote asset up whether enabled or not (LedgerAssets::any). Spec BIN-15, BIN-18, BIN-19, BIN-21, BIN-23, BIN-24, PAP-7. Tests: 3 new binary_flows DB tests (fail before, pass after); recorded_index test now asserts real-only totals. DB: oxb_mod_binary + oxb_app 178 passed, 0 failed, 1 ignored (binary_flows 10, binary_http 8, paper_http 5).
