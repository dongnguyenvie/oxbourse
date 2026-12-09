---
title: "OXB-6.9 Web: deposit and withdraw screens with OTP step-up"
id: OXB-6.9
kind: phase
plan: OXB-6
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-9
blocked_by: [OXB-6.3, OXB-6.5]
specs: [XUI-6]
created: 2026-12-09
updated: "2026-12-09"
order: 9
started: "2026-12-09"
finished: "2026-12-09"
minutes: 14
---

# OXB-6.9 Web: deposit and withdraw screens with OTP step-up

Plan: [OXB-6](./plan)

## Goal

Members deposit and withdraw on Sepolia.

## Spec

XUI-6; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/web/app/features/wallet/` deposit, withdraw, step-up, history components and composables
- Modify: `apps/web/app/views/app/wallet/view.vue`, `apps/web/app/features/wallet/index.ts`, `apps/web/i18n/locales/{en,vi}.json`, `apps/web/orval.config.ts`, `apps/specs/specs/oxbourse/trading-web.md` (XUI-10)

## Steps

1. Add the `wallet` tag to the member Orval outputs; build deposit dialog (QR, Sepolia warning), withdraw dialog (email step-up code, then `createWithdrawal`), withdrawal history; wire into the wallet view; EN and VI keys; spec XUI-10.

## Acceptance

- [x] Deposit address with QR and Sepolia warning; withdraw form with OTP step-up; history of withdrawals.

## Gates

- [x] <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

- Whitelist management (addWithdrawAddress, setWithdrawWhitelist) has no screen here; `ADDRESS_NOT_WHITELISTED` is shown as an error. Follow-up if wanted.
- The network fee is not shown: the registry's `withdrawFee` unit is ambiguous (chain vs ledger units).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 14m: Deposit (address, QR, Sepolia warning), withdraw with email step-up, withdrawal history on the wallet page; EN/VI; XUI-10
