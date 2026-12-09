---
title: "OXB-7.11 Admin: markets, halt and resume"
id: OXB-7.11
kind: phase
plan: OXB-7
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-11
blocked_by: [OXB-7.5]
specs: [XAD-21, SPT-9]
created: 2026-12-09
updated: "2026-12-09"
order: 11
started: "2026-12-09"
finished: "2026-12-09"
minutes: 14
---

# OXB-7.11 Admin: markets, halt and resume

Plan: [OXB-7](./plan)

## Goal

Staff create and halt spot symbols.

## Spec

XAD-21, SPT-9; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `crates/modules/spot` admin operations (`app/admin_create_spot_market.rs`, `app/admin_set_status.rs`, `app/audit.rs`, `http/admin_*_spot_market.rs`), `crates/app/src/adapters/spot_admin.rs`, `apps/web/app/features/admin-markets`, `apps/web/app/views/admin/markets`, `apps/web/app/pages/admin/markets.vue`.
- Modify: `PermissionKey` (`exchange:markets_write`, kernel core, `admin_port`, `packages/core`), `MARKET_EXISTS`, spot `infra` / `lib`, the `cli seed`, `orval.config.ts` (member tags `assets`, `spot`), routes, nav icons, EN and VI locales, `admin.md`, `trading-admin.md` (XAD-21).

## Steps

1. Permission and error code, spec lines (XAD-1, XAD-21), `pnpm gen rust:operation` for create, halt and resume.
2. Use cases with the registry port (`Assets`) and the audit port (`Audit`), repository functions, dev seed of BTCUSDT and ETHUSDT.
3. `pnpm generate`, then `pnpm gen web:admin-page markets`, the composable, create dialog, table and view with EN and VI keys.

## Acceptance

- [x] Staff with `exchange:markets_write` create a market from registry assets, halt and resume it, each audited.
- [x] The console page `/admin/markets` lists, creates, halts (confirm) and resumes.
- [x] `pnpm --filter rust-api db:seed` path (`oxb_bin_cli seed`) creates BTCUSDT and ETHUSDT where absent.

## Gates

- [x] `pnpm gates:rust` and `pnpm gates:web` pass; the plan branch merged (nothing newer).

## Notes

- The engine has no halt command (`Command` is place, cancel, cancel-all): halt and resume are the gateway status of SPT-9 in `spot_markets`, so the book and its resting orders are untouched; create appends `Open` through the existing `ensure_open` when `ENGINE_SHARDS` names the symbol.
- The page reads `listSpotMarkets` and `listAssets` (public, member Orval output), so `orval.config.ts` MEMBER_TAGS gained `assets` and `spot`; OXB-7.9 / 7.10 touching that line will merge trivially.
- No tests, per ENG-441; test stubs left ignored for the test ticket.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 14m: Admin spot markets: create, halt, resume (exchange:markets_write, audited), dev seed BTCUSDT/ETHUSDT, /admin/markets page EN+VI
