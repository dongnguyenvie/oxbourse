---
title: "OXB-15.27 Shared HTTP helpers once in the kernel; module error lists; paging bounds"
id: OXB-15.27
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-27
blocked_by: [OXB-15.25, OXB-15.26, OXB-15.2]
specs: [ENG-61, ENG-585]
created: 2026-12-10
updated: "2026-12-10"
order: 27
started: "2026-12-10"
finished: "2026-12-10"
minutes: 39
---

# OXB-15.27 Shared HTTP helpers once in the kernel; module error lists; paging bounds

Plan: [OXB-15](./plan)

## Goal

Paging, idempotency-header, validation and member-id helpers exist once in the kernel, copytrading/futures/paper build refusals from `domain/errors.rs`, and every list refuses an out-of-range `first` the same way.

## Spec

ENG-61, ENG-585; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** `fn default_first` ×11 (eight in copytrading e.g. `apps/rust-api/crates/modules/copytrading/src/http/list_leaderboard.rs:38`, `admin_schemas.rs:18`; `apps/rust-api/crates/modules/futures/src/http/schemas.rs:28`; `apps/rust-api/crates/modules/wallet/src/http/my_withdrawals.rs:27`, `admin_withdrawals.rs:32`) though `oxb_kernel_core::paging::default_first` exists; `fn invalid` (`futures/src/http/schemas.rs:598`, `copytrading/src/http/schemas.rs:185`); `fn non_empty` (`futures/src/app/audit.rs:20`, `copytrading/src/app/audit.rs:35`); the `first` page-size check ×4 (apikeys, spot, futures, copytrading); the `Idempotency-Key` header parser ×4 (ledger `schemas.rs:116`, futures `:658`, faucet `:21`, spot `:356`) plus a variant in `copytrading/src/http/lead_desk_schemas.rs:368`; `member_id(auth)` ×6.
- **P2** copytrading, futures and paper have no `domain/errors.rs`: ~35 inline `AppError::not_found/conflict/forbidden` in copytrading `app/`, 28 in futures (e.g. `futures/src/app/risk_engine.rs:26-39`), `paper/src/app/claim_paper_funds.rs:26` (ENG-585).
- **P2** `adminBinaryRounds` (`apps/rust-api/crates/modules/binary/src/http/admin_binary_rounds.rs:54-80`) clamps an out-of-range `first` through `PageInput::size`; every other list answers 422.

## Expected

Helpers in `oxb_kernel_core` / `oxb_kernel_http`, call sites switched; `domain/errors.rs` per module with the codes the contract lists; `adminBinaryRounds` answers 422.

## Files owned

- Modify: `apps/rust-api/crates/kernel/{core,http}/src/**`, `apps/rust-api/crates/modules/{copytrading,futures,wallet,ledger,faucet,spot,apikeys,binary,paper}/src/http/**` (helper call sites only), `apps/rust-api/crates/modules/{copytrading,futures,paper}/src/domain/errors.rs` (create) and their `app/` refusal sites

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 39m: Kernel helpers paging::first, idempotency_key, member_id; errors.rs for copytrading, futures, paper; adminListBinaryRounds answers 422 (ENG-61). Workspace tests with TEST_DATABASE_URL on Windows: 1053 passed, 4 failed (kill/uuidgen missing, clock precision, socket reset), 167 ignored.
