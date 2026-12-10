---
title: OXB-14.25 Module errors and discarded results
id: OXB-14.25
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: dongnguyenvie/oxb-14-25
blocked_by: [OXB-14.14, OXB-14.15, OXB-14.21]
specs: [ENG-585, ENG-80]
created: 2026-12-09
updated: "2026-12-10"
order: 25
started: "2026-12-10"
finished: "2026-12-10"
minutes: 12
---

# OXB-14.25 Module errors and discarded results

Plan: [OXB-14](./plan)

## Goal

Each module builds its errors in `domain/errors.rs`, fail-open paths log `warn`, and redundant rollbacks are gone.

## Spec

ENG-585, ENG-80; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** 8 of 13 modules have no `domain/errors.rs` (apikeys, appconfig, assets, ledger, marketdata, realtime, spot, support); spot builds ~50 `AppError` inline (`apps/rust-api/crates/modules/spot/src/app/place_spot_order.rs:88`, `gateway.rs:54`, `admin_create_spot_market.rs:160`); empty log messages at `apps/rust-api/crates/modules/support/src/app/submit_support_request.rs:38`, `apps/rust-api/crates/modules/ledger/src/domain/adjustment.rs:79` (ENG-585).
- **P2** silently dropped results (ENG-80): cache invalidation `apps/rust-api/crates/modules/appconfig/src/app/update_app_config.rs:57`, `publish_legal_document.rs:73`, `apps/rust-api/crates/modules/assets/src/app/cache.rs:34`; undo steps `apps/rust-api/crates/modules/support/src/app/submit_support_request.rs:85`, `apps/rust-api/crates/modules/notifications/src/app/schedule_campaign.rs:67`.
- **P2** `record_audit` returns `Result` but every caller discards it (`apps/rust-api/crates/modules/admin/src/app/shared.rs:167,181`, `admin_sign_out.rs:13`) and it already logs: return `()`.
- **P3** ~59 `let _ = tx.rollback().await` across 7 modules (e.g. `apps/rust-api/crates/modules/assets/src/app/admin_create_asset.rs:33,39,43`); dropping a `Tx` rolls back (`apps/rust-api/crates/kernel/db/src/lib.rs:7`).

## Expected

Error constructors per module; `warn` on every fail-open; no redundant rollbacks.

## Files owned

- Modify/Create: `apps/rust-api/crates/modules/{apikeys,appconfig,assets,ledger,marketdata,realtime,spot,support}/src/domain/errors.rs` and their `app/` call sites, `apps/rust-api/crates/modules/admin/src/app/**`, `apps/rust-api/crates/modules/notifications/src/app/schedule_campaign.rs`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 12m: domain/errors.rs for the 8 modules, warn on fail-open, record_audit returns (), redundant rollbacks removed
