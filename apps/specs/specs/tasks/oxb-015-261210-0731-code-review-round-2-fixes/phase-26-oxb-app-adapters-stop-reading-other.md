---
title: "OXB-15.26 oxb_app adapters stop reading other modules' tables; check:structure scans crates/app"
id: OXB-15.26
kind: phase
plan: OXB-15
status: todo
area: rust
model: opus
brainstorm: yes
priority: P2
owner:
branch:
blocked_by: [OXB-15.6, OXB-15.7, OXB-15.23, OXB-15.24, OXB-15.13, OXB-15.15]
specs: [ENG-567, ENG-580, ENG-583]
created: 2026-12-10
updated: 2026-12-10
order: 26
---

# OXB-15.26 oxb_app adapters stop reading other modules' tables; check:structure scans crates/app

Plan: [OXB-15](./plan)

## Goal

Adapters in `crates/app` only map types and forward to ports (owner decision: oxb_app is wiring only), and the gate proves it.

## Spec

ENG-567, ENG-580, ENG-583; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Brainstorm

<!-- Before any code: 2–3 options with trade-offs, the one chosen and why. -->

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** `apps/rust-api/crates/app/src/adapters/copytrading_mirror.rs` (683 lines) imports `oxb_mod_copytrading::infra::mirrors::CursorRow` (`:20`), runs SQL on `futures_positions`, `futures_orders`, `futures_markets`, `futures_market_brackets`, `futures_trades` (`:210`, `:237`, `:398`, `:438`, `:464`, `:541`, `:594`), holds the ledger posting rule `transfer_entry` (`:292`), the `copy:<wallet>` account naming (`:100`), unrealized PnL maths and the `close_all` loop (`:222-278`). `copytrading_stats.rs:47,51,102` reads `futures_trades` and `copy_wallets` with one query per wallet (`:105-125`); `copytrading_eligibility.rs:69,76` reads `users` and `futures_trades` and `:56` counts an unparsable balance as 0 (`unwrap_or(0)`, also `copytrading_stats.rs:92`).
- **P2** `apps/rust-api/crates/app/src/adapters/paper_stakes.rs:16` reads `binary_orders`; `apps/rust-api/crates/app/src/adapters/spot_wallet.rs:12` and `apps/rust-api/crates/app/src/adapters/marketdata_spot.rs:29` call ledger and spot `infra` directly, so modules must expose `pub mod infra`. `apps/rust-api/tools/check_structure/check-structure.mjs:368` skips every crate that is not a module, so none of this is caught.

## Expected

Brainstorm the ports: futures (positions, orders, trades, brackets), ledger (balances, transfer), users (eligibility facts), binary (has open stakes); move the posting rule and the close loop into copytrading/futures; adapters forward only; parse errors surface; the gate scans `crates/app` for SQL on module tables and `infra` imports.

## Files owned

- Modify: `apps/rust-api/crates/app/src/adapters/{copytrading_mirror,copytrading_stats,copytrading_eligibility,paper_stakes,spot_wallet,marketdata_spot}.rs`, `apps/rust-api/crates/modules/{futures,ledger,users,binary,spot}_port/src/lib.rs` (or create `futures_port`, `binary_port` with `pnpm gen`), the matching provider use cases in those modules, `apps/rust-api/crates/modules/copytrading/src/app/` (moved rules), `apps/rust-api/tools/check_structure/check-structure.mjs`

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

