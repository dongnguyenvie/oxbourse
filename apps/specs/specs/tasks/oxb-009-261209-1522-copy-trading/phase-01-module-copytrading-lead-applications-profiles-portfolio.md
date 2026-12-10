---
title: "OXB-9.1 Module copytrading: lead applications, profiles, portfolio settings"
id: OXB-9.1
kind: phase
plan: OXB-9
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-1
blocked_by: [OXB-8.7]
specs: [CPY-1, CPY-2, CPY-3]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 13
---

# OXB-9.1 Module copytrading: lead applications, profiles, portfolio settings

Plan: [OXB-9](./plan)

## Goal

Members apply and configure portfolios.

## Spec

CPY-1, CPY-2, CPY-3; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/copytrading/` (domain, app, infra, http), `apps/rust-api/crates/app/src/adapters/copytrading_users_eligibility.rs`, `apps/rust-api/crates/app/src/modules/copytrading.rs`, migration `20261210180000_copytrading_lead_applications_and_portfolios.sql`
- Modify: `apps/rust-api/crates/app/{Cargo.toml,src/adapters/mod.rs,src/modules/mod.rs}`, `crates/kernel/core/src/codes.rs` and `packages/core/src/constants/error-code.constant.ts` (4 `LEAD_*` codes), `crates/modules/users/src/domain/registry.rs` (2 tables, Keep), `apps/specs/specs/oxbourse/copy-trading.md` (CPY-5..7), `Cargo.lock`

## Steps

1. `pnpm gen rust:module copytrading`, `rust:migration`, four `rust:operation` (applyLeadTrader, getMyLeadApplication, getMyLeadPortfolio, updateMyLeadPortfolio), then hand edits.
2. Eligibility (CPY-1) behind the `LeadEligibility` trait declared in `app/`, adapter in `oxb_app`.
3. Spec rows CPY-5..7, codes, user-data registry.

## Acceptance

- [x] A member applies with nickname, bio, avatar id; requirements checked (CPY-1, CPY-6).
- [x] A lead portfolio row holds profile and settings, editable by its owner (CPY-2, CPY-3, CPY-7).

## Gates

- [x] `pnpm gates:rust`, `check:schema-names`, `check:user-data`, `check:migrations`, `lint:spec`, `check:api:web`, `format:check`; plan branch merged (already up to date).

## Notes

- Staff approve / reject (CPY-50, OXB-9.8) calls `infra::approve_application` (creates the portfolio with defaults in one statement); nothing else creates a portfolio yet.
- `avatarFileId` is stored as an opaque uuid; it is not checked against the `files` module (no ownership check yet).
- `LEAD_MIN_BALANCE` is a constant (100 USDT) in `domain`, not an app setting. Closed trades count fills with non-zero realized PnL.
- The portfolio invoice-side invariants (copier count vs `maxCopiers`) arrive with OXB-9.2.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 13m: copytrading module: applications, lead portfolio, settings, eligibility adapter, CPY-5..7
