---
title: "OXB-15.12 Staff access: one audited permission check; one step-up path; ports without logic"
id: OXB-15.12
kind: phase
plan: OXB-15
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-15.9, OXB-15.7]
specs: [ADM-6, ENG-71, ENG-583, SEC-9]
created: 2026-12-10
updated: 2026-12-10
order: 12
---

# OXB-15.12 Staff access: one audited permission check; one step-up path; ports without logic

Plan: [OXB-15](./plan)

## Goal

Every staff operation in every module goes through one permission check that writes the `permission_denied` audit row, member step-up goes through one path, and ports hold only DTOs and traits.

## Spec

ADM-6, ENG-71, ENG-583, SEC-9; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/wallet/src/app/mod.rs:361-371` and `apps/rust-api/crates/modules/faucet/src/app/mod.rs:179-189` define a synchronous `require` that returns 403 and writes no `permission_denied` row (support does the same). Called from `wallet/src/http/admin_{approve_withdrawal,reject_withdrawal,withdrawals}.rs`, `faucet/src/http/admin_{grant_faucet,set_faucet_paused,get_faucet_stats}.rs`, `support/src/http/admin_*`. A staff account trying to approve withdrawals or grant faucet money without the permission leaves no trace; spot, futures, binary, copytrading, ledger, assets and appconfig audit it (ADM-6).
- **P2** `apps/rust-api/crates/modules/admin_port/src/lib.rs:58-120` holds the role-to-permission table, `grants` and `require_permissions`; `apps/rust-api/crates/modules/apikeys_port/src/lib.rs:79,88` builds signing payloads; eight modules copy the same "require, then audit" block (`spot/src/app/audit.rs:27`, futures, `copytrading/src/app/audit.rs:62`, ledger, assets, appconfig, `binary/src/app/admin_binary.rs:230`). ENG-583: a port holds DTOs and topics, no logic.
- **P2** Wallet step-up uses its own `StepUp` port and `apps/rust-api/crates/app/src/adapters/wallet_auth.rs` (`apps/rust-api/crates/modules/wallet/src/app/mod.rs:376`) while apikeys and users call `guards().require_step_up` (`apikeys/src/http/create_api_key.rs:56`): two SEC-9 paths to keep in step.
- **P2** Copytrading checks the permission in `http/` for `admin_lead_applications` / `admin_lead_portfolios` and in `app/` for approve/reject/moderate (`apps/rust-api/crates/modules/copytrading/src/app/moderate_portfolio.rs:50`).

## Expected

One audited staff check (in the admin module behind a consumer trait each module declares, or a kernel helper) used by every module; the permission table moves out of `admin_port` into the admin module; wallet uses the guards step-up; one placement for the check (use case).

## Files owned

- Modify: `apps/rust-api/crates/modules/admin_port/src/lib.rs`, `apps/rust-api/crates/modules/admin/src/`, `apps/rust-api/crates/modules/apikeys_port/src/lib.rs`, `apps/rust-api/crates/modules/{wallet,faucet,support,spot,futures,copytrading,ledger,assets,appconfig,binary}/src/app/audit.rs` or `app/mod.rs` (the `require` helper only), the `http/admin_*.rs` call sites of wallet, faucet, support, copytrading, `apps/rust-api/crates/app/src/adapters/wallet_auth.rs`, `apps/rust-api/crates/app/src/modules/*.rs` (wiring)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

