---
title: "OXB-15.20 Web wallet and faucet: address book, live balances, faucet limits, states and labels"
id: OXB-15.20
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-20
blocked_by: [OXB-15.19]
specs: [WAL-29, XUI-7, XUI-8, ENG-96, ENG-531]
created: 2026-12-10
updated: "2026-12-10"
order: 20
started: "2026-12-10"
finished: "2026-12-10"
minutes: 6
---

# OXB-15.20 Web wallet and faucet: address book, live balances, faucet limits, states and labels

Plan: [OXB-15](./plan)

## Goal

Members can manage the withdraw address book the whitelist error refers to, the wallet updates live, faucet limits display in coins, and wallet dialogs have linked labels and error states.

## Spec

WAL-29, XUI-7, XUI-8, ENG-96, ENG-531; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** `withdrawAddresses`, `setWithdrawWhitelist`, `addWithdrawAddress`, `removeWithdrawAddress` (WAL-29) have no UI and no XUI rule, but `wallet.errors.ADDRESS_NOT_WHITELISTED` tells members about a whitelist they cannot manage.
- **P2** `apps/web/app/views/app/wallet/view.vue` reloads only on mount; it does not use the `balances` frame the spot view uses (XUI-8). `FAUCET_LIMIT_EXCEEDED` shows its `{limit}`/`{remaining}` extras as raw minor units ("…(smallest units)" in `en.json` `faucet.errors`), and the dialog never checks the `perRequestMax` it already has.
- **P3** Selects with an unlinked label: `wallet-deposit-dialog.vue:66`, `wallet-transfer-dialog.vue:94,107,118`, `wallet-withdraw-dialog.vue:137,146`, `faucet-topup-dialog.vue:80`. The withdrawal history renders only once loaded, so a failed `myWithdrawals` or load-more shows nothing (`views/app/wallet/view.vue:82`).

## Expected

An address-book panel with step-up (XUI rule written); wallet refresh on the `balances` frame; faucet limits formatted with the asset scale and checked client-side; labels linked; loading/error states shown.

## Files owned

- Modify: `apps/web/app/features/wallet/**`, `apps/web/app/features/faucet/**`, `apps/web/app/views/app/wallet/view.vue`, `apps/web/i18n/locales/{en,vi}.json` (wallet, faucet keys), `apps/specs/specs/oxbourse/trading-web.md` (address book rule)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm --filter web check-types`
- [x] `pnpm check:api:web`
- [x] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 6m: Address book panel with step-up (XUI-24); wallet reloads on the balances frame, faucet limits in coins and checked client-side, labels linked, history loading/error states (XUI-25). tests/wallet-screen.test.mjs: 7 tests, all fail before, pass after.
