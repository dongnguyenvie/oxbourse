---
title: "OXB-3.8 Web: wallet balances and transfer dialog"
id: OXB-3.8
kind: phase
plan: OXB-3
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-8
blocked_by: [OXB-3.5]
specs: [XUI-6, XUI-7]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 3
---

# OXB-3.8 Web: wallet balances and transfer dialog

Plan: [OXB-3](./plan)

## Goal

Wallet page shows balances per wallet type and transfers with decimal-safe input.

## Spec

XUI-6, XUI-7; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/web/app/features/wallet/**`, `apps/web/app/pages/app/wallet.vue`, `apps/web/app/views/app/wallet/view.vue`
- Modify: `apps/web/orval.config.ts` (member tags `assets`, `ledger`), `core/navigation/{routes,nav-icons}.ts`, `nuxt.config.ts`, `i18n/locales/{en,vi}.json`

## Steps

1. `pnpm gen web:feature wallet`, `pnpm gen web:page /app/wallet`; add tags to Orval; composables `use-wallet` (assets + balance pages, `toDisplay` at the asset scale) and `use-wallet-transfer` (decimal text to minor units with `fromDisplay`, Idempotency-Key per dialog); balances card grid and transfer dialog; EN and VI keys; nav entry.

## Acceptance

- [x] /app/wallet shows balances per wallet type from decimal strings; the dialog transfers between own wallets without `Number`.

## Gates

- [x] `pnpm gates:web` passes <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

- Wallet types come from the generated `ListBalancesWalletType` const, not a `packages/core` enum (core is outside this ticket's files); move to core when a phase owns it.
- Deposit, withdraw and history of XUI-6 are not in this ticket.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 3m: Wallet page with balances per wallet type and transfer dialog, decimal-safe, EN/VI
