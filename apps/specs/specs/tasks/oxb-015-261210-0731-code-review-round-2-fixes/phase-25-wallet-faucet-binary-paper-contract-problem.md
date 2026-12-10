---
title: "OXB-15.25 Wallet, faucet, binary, paper contract: problem responses and names; schema-names gate"
id: OXB-15.25
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-25
blocked_by: [OXB-15.23, OXB-15.24, OXB-15.9, OXB-15.12, OXB-15.13, OXB-15.20, OXB-15.22]
specs: [ENG-58, ENG-62, ENG-592, SEC-9, FCT-10, BIN-21]
created: 2026-12-10
updated: "2026-12-10"
order: 25
started: "2026-12-10"
finished: "2026-12-10"
minutes: 20
---

# OXB-15.25 Wallet, faucet, binary, paper contract: problem responses and names; schema-names gate

Plan: [OXB-15](./plan)

## Goal

Wallet, faucet, binary and paper operations list their refusals (step-up included), response names follow `FooBarResponse`, list operations follow `listFoo`, and the gate checks operation ids, admin paths and response names.

## Notes from integration (2026-12-10)

- `adminGetMmBot` answers `{ mmBot }`, but the start and stop operations answer a bare `MmBot`; wrap them the same way.
- Spot `admin_mm_bot.rs` (`adminGetMmBot`) pages every fill and counts an unparsable quantity as 0: read the position from one aggregate query and surface parse errors instead.

## Spec

ENG-58, ENG-62, ENG-592, SEC-9, FCT-10, BIN-21; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** `apps/rust-api/crates/modules/wallet/src/http/create_withdrawal.rs:51`, `add_withdraw_address.rs:44`, `set_withdraw_whitelist.rs:37`, `remove_withdraw_address.rs:29` list only 401/422: no 403 `STEP_UP_REQUIRED` / `WITHDRAWALS_DISABLED_DEMO`, 409 `IDEMPOTENCY_CONFLICT` / `ADDRESS_EXISTS`, 422 `WITHDRAW_LIMIT_EXCEEDED` / `INSUFFICIENT_FUNDS`; `apps/rust-api/crates/modules/faucet/src/http/create_faucet_topup.rs:35` no 403 `FAUCET_DISABLED`/`FAUCET_PAUSED`, 422 `FAUCET_LIMIT_EXCEEDED`, 429; `adminGrantFaucet`, `adminApprove/RejectWithdrawal` none; `apps/rust-api/crates/modules/binary/src/http/place_binary_order.rs:152` only 401/422 (missing 404, 409 `ROUND_NOT_OPEN`/`IDEMPOTENCY_CONFLICT`, 422 `STAKE_OUT_OF_LIMITS`/`BINARY_EXPOSURE_LIMIT`/`INSUFFICIENT_FUNDS`); `claimPaperFunds` no 429, `resetPaperAccount` no 409 `OPERATION_IN_PROGRESS`. `cancelSpotOrder` sends 409 `ORDER_NOT_OPEN` undeclared and `placeSpotOrder` documents `UNKNOWN_SYMBOL` as 409 but sends 404.
- **P2** `FaucetGrantOutput` (`apps/rust-api/crates/modules/faucet/src/http/schemas.rs:105`), `FaucetStats` bare; `check:schema-names` bans only `*InputBody`/`*OutputBody` and checks neither operation-id case, nor the admin prefix ↔ `/v1/admin` path, nor response names, nor that an operation lists its problem responses.
- **P3** List operations not named `listFoo` (owner decision): `myBinaryOrders`, `binaryRounds`, `myWithdrawals`, `withdrawAddresses`, `adminBinaryRounds`, `adminWithdrawals`, `adminLeadApplications`, `adminFuturesPositions`.

## Expected

Problem responses from the helper sets plus each operation's codes; `CreateFaucetTopupResponse`; list renames (with the web callers); `check-schema-names.mjs` checks camelCase ids, `admin*` ⇔ `/v1/admin`, `FooBarResponse` names and at least one 4xx per operation.

## Files owned

- Modify: `apps/rust-api/crates/modules/{wallet,faucet,binary,paper}/src/http/**`, `apps/rust-api/crates/modules/spot/src/http/{cancel_spot_order,place_spot_order}.rs` (responses only), `apps/rust-api/crates/modules/futures/src/http/admin_futures_positions.rs` and `apps/rust-api/crates/modules/copytrading/src/http/admin_lead_applications.rs` (rename only), `apps/rust-api/tools/check_schema_names/**`, web callers of renamed operations, `apps/specs/specs/oxbourse/{wallet,faucet,binary,paper,trading-api}.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`
- [x] `pnpm --filter web check-types`
- [x] `pnpm check:api:web`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 20m: Problem responses listed for wallet, faucet, binary, paper and spot place/cancel; faucet and MM-bot answers named FooBarResponse (adminGetFaucetStats and adminSetFaucetPaused now answer { stats }; start/stop answer { mmBot }); 8 list operations renamed with web callers; MM inventory from one aggregate query; check:schema-names checks operation ids, admin paths, response names and missing 4xx, and the operation generator lists them. Gates: gates:rust, gen:check, web check-types pass; cargo test of app + 7 modules with Postgres passes (app integration 174, module unit 97). Not from this ticket: node --test tools/checks.test.mjs has a failing check:enums fixture (no faucet.constant.ts).
