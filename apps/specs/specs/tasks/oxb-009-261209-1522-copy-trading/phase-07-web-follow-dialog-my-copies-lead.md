---
title: "OXB-9.7 Web: follow dialog, my copies, lead dashboard"
id: OXB-9.7
kind: phase
plan: OXB-9
status: done
area: web
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-7
blocked_by: [OXB-9.2, OXB-9.4]
specs: [CPY-41]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
finished: "2026-12-09"
minutes: 39
---

# OXB-9.7 Web: follow dialog, my copies, lead dashboard

Plan: [OXB-9](./plan)

## Goal

Copiers manage copies.

## Spec

CPY-41; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/web/app/features/copy-desk/**`, `apps/web/app/pages/app/copy/{me,lead}.vue`, `apps/web/app/views/app/copy/{me,lead}/view.vue`, rust-api `listMyCopyMirrors` and `listMyCopyProfitShares` (`copytrading` `app/`, `http/`, `infra/my_activity.rs`)
- Modify: `apps/web/app/core/navigation/routes.ts`, `apps/web/app/views/app/copy/{index,[portfolioId]}/view.vue`, `apps/web/i18n/locales/{en,vi}.json` (`copyDesk`), `apps/specs/specs/oxbourse/{copy-trading,trading-web}.md` (CPY-44, CPY-45, XUI-19..21)

## Steps

1. `pnpm gen rust:operation` for `listMyCopyMirrors` and `listMyCopyProfitShares`, then the reads; `pnpm generate`.
2. Feature `copy-desk`: follow dialog, my copies, lead dashboard on the Orval `copytrading` client; pages `/app/copy/me` and `/app/copy/lead`; Follow button on the lead trader page; EN and VI text.

## Acceptance

- [x] Follow dialog: mode, amount, controls, profit share rate, risk notice (XUI-19).
- [x] My copies: wallets, profit shares paid, copied orders, controls, unfollow (XUI-20).
- [x] Lead dashboard: application status and staff reason, funds transfer, orders, positions, copier count, earned shares (XUI-21).

## Gates

- [x] `pnpm gates:web` (and rust fmt, clippy, schema-names, lint-profile for the two reads)

## Notes

- Copy wallet view has no equity or PnL, so My copies shows invested, free funds and profit shares paid; a PnL figure needs a wallet equity field in the API (not added here).
- A suspended portfolio's `moderationReason` is staff-list only (CPY-52); the lead dashboard shows the application `reason`.
- The lead dashboard gives no "apply" form (no web for `applyLeadTrader` yet).
- Merged 9.4, 9.8 and 9.6 into this branch (conflicts in copytrading `lib.rs`, `app/mod.rs`, adapters resolved by union).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 39m: Follow dialog, My copies (/app/copy/me), lead dashboard (/app/copy/lead), Follow button on lead page; listMyCopyMirrors and listMyCopyProfitShares added (CPY-44, CPY-45, XUI-19..21); EN and VI text
