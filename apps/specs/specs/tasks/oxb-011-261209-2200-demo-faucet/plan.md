---
title: OXB-11 Demo faucet
id: OXB-11
kind: plan
priority: P1
owner:
specs: [FCT-1, FCT-10, FCT-12, FCT-13, FCT-20]
mode: coordinated
planBranch: plan/oxb-11
created: 2026-12-09
order: 11
updated: "2026-12-09"
---

# OXB-11 Demo faucet

## Overview

A testnet demo faucet: members top up the real book's funding wallet from a `system:faucet` ledger account, behind `DEMO_FAUCET_ENABLED` (refused in production) and a staff pause switch, with per-asset caps and a rate limit; on-chain withdrawals are refused while it is on.

## Spec

[Demo faucet](/specs/oxbourse/faucet) FCT-1..24; LED-2 (kind `faucet`), XAD-1 (`exchange:faucet_grant`).

## Design

Owner-approved design: a new module `crates/modules/faucet` (generators `rust:module`, `rust:operation` x5, `rust:migration`, `core:enum FaucetGrantSource`). Member ops (tag `faucet`): `faucetStatus` (public flags), `createFaucetTopup` (Idempotency-Key). Staff ops (tag `admin-faucet`, `/v1/admin/faucet`): `adminGrantFaucet`, `adminGetFaucetStats`, `adminSetFaucetPaused`. Ledger: one balanced `faucet` entry from `system:faucet` (credit-normal, goes negative), so WAL-35 liabilities net faucet money out. Wallet: `createWithdrawal` refuses with `WITHDRAWALS_DISABLED_DEMO` while the flag is on. Migration `20261210000000_faucet_grants.sql` (later than every plan branch).

## Sizing

Backend (module, config, ledger kind, wallet refusal, permission): one opus phase. Web (top-up dialog, demo banner, admin page): one sonnet phase after it.

## Decisions

- Owner approved the design in the dispatch brief (2026-12-09).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-11.1](./phase-01-faucet-backend-flag-ledger-account-limits) | Faucet backend: flag, ledger account, limits, operations | rust | opus | no | — |
| [OXB-11.2](./phase-02-faucet-web-top-up-dialog-demo) | Faucet web: top-up dialog, demo banner, admin page | web | sonnet | no | OXB-11.1 |
<!-- phases:end -->

## Success criteria

- [ ] A member tops up USDT on a demo deploy and sees a `faucet` entry (FCT-10, FCT-11)
- [ ] Production refuses boot with the flag on (FCT-2); withdrawals refused in demo (FCT-12)

## Out of scope

-

## Open questions

-
