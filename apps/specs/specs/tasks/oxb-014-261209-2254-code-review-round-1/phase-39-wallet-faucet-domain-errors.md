---
title: OXB-14.39 wallet and faucet errors from domain/errors.rs
id: OXB-14.39
kind: phase
plan: OXB-14
status: todo
area: rust
model: haiku
brainstorm: no
priority: P3
owner:
branch:
blocked_by: []
specs: [ENG-80]
created: 2026-12-10
updated: 2026-12-10
order: 39
---

# OXB-14.39 wallet and faucet errors from domain/errors.rs

Plan: [OXB-14](./plan)

## Goal

wallet and faucet build every problem in `domain/errors.rs`, like the modules OXB-14.25 covered; `app/` and `http/` only call those functions.

## Spec

ENG-80 (OXB-14.25 pattern). Inline now: wallet `app/{fail_withdrawal,withdrawal_send_job,remove_withdraw_address,admin_reject_withdrawal,admin_approve_withdrawal}.rs` (`withdrawal not found`, `address not found`) and `app/mod.rs:360` (`PERMISSION_REQUIRED`); faucet `app/admin_grant_faucet.rs:60`, `app/create_faucet_topup.rs:89`, `app/mod.rs:178`, and its errors live in `domain/mod.rs` instead of `domain/errors.rs`.

## Files owned

- Create: `apps/rust-api/crates/modules/faucet/src/domain/errors.rs`
- Modify: `apps/rust-api/crates/modules/{wallet,faucet}/src/{app,domain}/**`

## Steps

1. Move the faucet errors to `domain/errors.rs`.
2. Add the missing functions and call them from `app/`.

## Acceptance

- [ ] no `AppError::` constructor outside `domain/errors.rs` in wallet and faucet except `internal`

## Gates

- [ ] `pnpm gates:rust`

## Notes

## Log
