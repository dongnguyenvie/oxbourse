---
title: "OXB-9.8 Admin: lead trader moderation"
id: OXB-9.8
kind: phase
plan: OXB-9
status: done
area: web
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-8
blocked_by: [OXB-9.1]
specs: [CPY-50]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 12
---

# OXB-9.8 Admin: lead trader moderation

Plan: [OXB-9](./plan)

## Goal

Staff approve, suspend and hide.

## Spec

CPY-50; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261210180800_copytrading_add_moderation_reason.sql`; in `crates/modules/copytrading`: `src/infra/moderation.rs`, `src/app/{audit,moderate_portfolio,admin_*}.rs`, `src/http/{admin_schemas,admin_*}.rs`; `crates/app/src/adapters/copytrading_admin_audit.rs`; `apps/web/app/features/admin-copy-trading/`, `apps/web/app/views/admin/copy-trading/`, `apps/web/app/pages/admin/copy-trading.vue`
- Modify: copytrading `lib.rs`, `app/mod.rs`, `http/mod.rs`, `http/schemas.rs`, `infra/mod.rs`, `Cargo.toml`; `crates/app` adapters `mod.rs` and `modules/copytrading.rs`; permission `exchange:copy_write` in `packages/core` (`permission.enum.ts`, `rbac.constant.ts`), `kernel/core/src/enums.rs`, `admin_port` table; code `LEAD_APPLICATION_DECIDED` (core, `codes.rs`); `apps/web` `orval.config.ts`, `nuxt.config.ts`, `routes.ts`, EN and VI locales; spec `copy-trading.md` (CPY-51..53), `trading-admin.md` (XAD-1)

## Steps

1. Permission `exchange:copy_write` (admin role) and code `LEAD_APPLICATION_DECIDED` in core, the Rust mirror and the admin port table.
2. Eight staff operations under tag `admin-copytrading` (`pnpm gen rust:operation`): queues, approve through `infra::approve_application` (9.1), reject, suspend, restore, hide and show, staff cap; each in one transaction with its audit row; migration for `moderation_reason`.
3. Web console `/admin/copy-trading` (`pnpm gen web:admin-page`): applications and portfolios tabs with a reason dialog; EN and VI.
4. Spec CPY-51..53 and the XAD-1 permission note.

## Acceptance

- [x] Staff with `exchange:copy_write` approve or reject an application (reason stored and visible to the applicant) and suspend, restore, hide, show and cap a portfolio; each action is audited with its reason (CPY-50..52)
- [x] The console lists applications and portfolios with filters and paging, EN and VI (CPY-53)

## Gates

- [x] `pnpm gates:web`; also `pnpm check:rust`, `gates:core`, `lint:spec`, `check:docs`, `check:generated`. Merged the plan branch and ran them again.

## Notes

- Follow-up for 9.7 / the member app: `moderationReason` of a suspended portfolio is on the staff list only; `getMyLeadPortfolio` does not return it yet (it needs `moderation_reason` in `PortfolioRow` of 9.1).
- Suspension sets `copy_lead_portfolios.status = 'suspended'`; stopping the mirroring and keeping copier positions (CPY-14 `false`) is read from that status by 9.2 / 9.3, and the leaderboard of 9.5 must skip `hidden` portfolios.
- Staff path prefix is `/v1/admin/copytrading` (generator convention), not `/admin/copy`.
- Tests are in the test ticket (the `#[ignore]` stubs).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 12m: Admin lead trader moderation: 8 staff operations (admin-copytrading, exchange:copy_write) with audit, console /admin/copy-trading, spec CPY-51..53
