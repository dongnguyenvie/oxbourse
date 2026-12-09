---
title: OXB-14.39 wallet and faucet errors from domain/errors.rs
id: OXB-14.39
kind: phase
plan: OXB-14
status: done
area: rust
model: haiku
brainstorm: no
priority: P3
owner: Dong Nguyen
branch: task/oxb-14-39
blocked_by: []
specs: [ENG-80]
created: 2026-12-10
updated: "2026-12-10"
order: 39
started: "2026-12-10"
finished: "2026-12-10"
minutes: 4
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

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 4m: wallet and faucet inline AppError builds moved to domain/errors.rs; faucet errors moved out of domain/mod.rs; gates:rust, module tests, format:check, lint:spec pass
