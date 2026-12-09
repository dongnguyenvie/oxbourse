---
title: "RB-4.17 Fix: adminAccounts totpEnabled follows totp_enabled_at only"
id: RB-4.17
kind: phase
plan: RB-4
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
fixes: RB-4.8
specs: [ADM-1, ADM-4, ADM-15, ADM-40, ACC-80, APP-8]
created: 2026-11-08
updated: "2026-11-08"
order: 17
finished: "2026-11-08"
---

# RB-4.17 Fix: adminAccounts totpEnabled follows totp_enabled_at only

Plan: [RB-4](./plan) · found by [RB-4.8](./phase-08-tests-c-close-rb-4-adapters)

## Bug

- Failing test: crates/app/tests/go_parity.rs › go_and_rust_admin_answer_the_same
- Expected: /v1/admin/accounts totpEnabled true when totp_enabled_at is set (Go biz/account.go)
- Actual: adminAccounts reports totpEnabled false for an account with totp_enabled_at set but no secret; Go answers true (TotpEnabledAt != nil): false: staff_schemas.rs uses Account::totp_enrolled() (needs totp_secret_enc too)

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-4.8.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-4.8 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → done
