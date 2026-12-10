---
title: OXB-14.42 Paper module owns the market-maker bot
id: OXB-14.42
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P3
owner: Dong Nguyen
branch: task/oxb-14-42
blocked_by: [OXB-14.9, OXB-14.40]
specs: [ENG-580, ENG-583, PAP-10, PAP-11]
created: 2026-12-10
updated: "2026-12-10"
order: 42
started: "2026-12-10"
finished: "2026-12-10"
minutes: 16
---

# OXB-14.42 Paper module owns the market-maker bot

Plan: [OXB-14](./plan)

## Goal

The market-maker bot (PAP-10, PAP-11, XAD-22) lives in `oxb_mod_paper`, placing and cancelling through a consumer trait that `oxb_app` adapts to the spot use cases; `crates/app/src/mm_bot/` is gone (ENG-580).

## Spec

ENG-580, ENG-583, PAP-10, PAP-11, XAD-22, SPT-5.

## Files owned

- Create: `apps/rust-api/crates/modules/paper/src/app/` files for the bot loop, its config and quoting (ENG-582 names), and its consumer traits (spot orders, index ticks)
- Create: `apps/rust-api/crates/app/src/adapters/paper_spot.rs` (type mapping to `oxb_mod_spot` use cases)
- Modify: `apps/rust-api/crates/modules/paper/{Cargo.toml,src/lib.rs}`, `apps/rust-api/crates/app/src/mm_bot/**` (removed), `apps/rust-api/crates/app/src/{lib,service,single}.rs`, `apps/rust-api/crates/app/src/adapters/{mod,spot_admin}.rs`, `apps/rust-api/crates/app/src/modules/paper.rs`

## Steps

1. Declare in paper's `app/` the traits the bot needs (`MmOrders`: place post-only, cancel all, read fills and markets; `MmIndex`: latest tick), in paper's own types (ENG-583).
2. Move `mm_bot/{mod,config,quote}.rs` into paper; the limits and the kill switch stay as PAP-11 says. Config comes from the typed `Config` (OXB-14.9).
3. `oxb_app` adapts spot's use cases and the index log to those traits and starts the bot for the `mm-bot` role and `single --mm-bot`.

## Acceptance

- [ ] `apps/rust-api/crates/app/src/mm_bot/` is gone; the bot's quoting and limits live in `crates/modules/paper`.
- [ ] The adapters do type mapping only (ENG-583); the bot's existing tests pass.

## Gates

- [ ] `pnpm gates:rust`, cargo tests of the crates touched (`oxb_app` and the module); no new tests beyond moving the existing ones (ENG-441).
- [ ] `pnpm lint:spec` 0 duplicates, `pnpm format:check`.

## Notes

From the decision of OXB-14.20 (plan Decisions): `oxb_app` is wiring only.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 16m: market-maker bot moved to oxb_mod_paper (app/mm_bot*.rs) behind MmOrders/MmIndex; oxb_app adapters/paper_spot.rs maps to spot use cases and the index log
