---
title: "OXB-3.9 Admin: assets and networks pages"
id: OXB-3.9
kind: phase
plan: OXB-3
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-9
blocked_by: [OXB-3.2]
specs: [XAD-12, XAD-1]
created: 2026-12-09
updated: "2026-12-09"
order: 9
started: "2026-12-09"
minutes: 0
finished: "2026-12-09"
---

# OXB-3.9 Admin: assets and networks pages

Plan: [OXB-3](./plan)

## Goal

Staff add, edit and enable/disable assets and networks.

## Spec

XAD-12, XAD-1; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/web/app/features/admin-assets`, `apps/web/app/views/admin/assets`, `apps/web/app/pages/admin/assets.vue`, `crates/modules/assets/src/{app,http}/admin_*.rs`, `crates/app/src/adapters/assets_admin.rs`
- Modify: `crates/modules/assets` (domain, ports, store, lib, Cargo.toml), `crates/app/src/modules/assets.rs` and `adapters/mod.rs`, `crates/kernel/core/src/enums.rs`, `crates/modules/admin_port/src/lib.rs`, `packages/core` (`permission.enum.ts`, `rbac.constant.ts`), `apps/web` (`orval.config.ts`, nav routes and icons, `i18n/locales/{en,vi}.json`, `admin-audit-actions.ts`), `specs/oxbourse/wallet.md` (WAL-8), `specs/oxbourse/trading-admin.md` (XAD-1, XAD-12)

## Steps

1. `pnpm gen rust:operation assets` for adminAssets, adminCreateAsset, adminUpdateAsset, adminCreateAssetNetwork, adminUpdateAssetNetwork; use cases with audit rows and `assets.changed` in one transaction; new `PermissionKey`s `exchange:assets_write` and `exchange:wallet_approve` granted to `admin`.
2. `pnpm generate` (openapi, Orval with the `admin-assets` tag); web feature `admin-assets`, view and page `/admin/assets`, nav entry, EN and VI keys, audit labels.

## Acceptance

- [x] Staff with `exchange:assets_write` list, add, edit and enable / disable assets and networks; every write is audited and publishes `assets.changed`; EN and VI strings.

## Gates

- [x] `pnpm gates:rust`, `pnpm gates:web`, `pnpm gates:spec`, `pnpm gates:core`

## Notes

- Scope widened by the coordinator from web-only to full stack: the staff operations did not exist (OXB-3.2 shipped only the public reads).
- Persisted permission values follow the `resource:verb` form (`exchange:assets_write`, `exchange:wallet_approve`); XAD-1 records the mapping. `exchange:wallet_approve` is only declared and granted here; its operations come with the withdrawals phases.
- Network chain, kind, contract and decimals, and the asset scale, are immutable after creation (WAL-3, WAL-8); new networks start with deposits and withdrawals off.
- Duplicates (code, chain, contract) answer 422 on the field rather than a new problem code.
- Not run (no DB here): integration tests of `PgStore`; the SQL is covered by the test ticket OXB-3.11.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): No admin API exists: the assets module (OXB-3.2) has only listAssets/getAsset (public, enabled only). No phase owns adminListAssets / adminCreateAsset / adminUpdateAsset / network create+update (with assets.changed publish), so the Orval client has nothing to call and web may not hand-write fetches (ENG-66). Needs a rust phase (or a widened 3.2) adding those admin-assets operations; then this phase builds pages under apps/web (features/admin-assets, views/admin/assets, pages/admin/assets, EN+VI keys).
- 2026-12-09 blocked → done (Dong Nguyen): Staff API (adminAssets, create/update asset and network; audited, assets.changed), permissions exchange:assets_write and exchange:wallet_approve, /admin/assets page with EN/VI
