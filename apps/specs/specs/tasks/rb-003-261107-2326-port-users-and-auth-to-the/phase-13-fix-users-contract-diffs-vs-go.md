---
title: "RB-3.13 Fix: Users contract diffs vs Go (deleteAccount, restoreAccount, data export)"
id: RB-3.13
kind: phase
plan: RB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-13
blocked_by: []
fixes: RB-3.10
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 13
started: "2026-11-08"
finished: "2026-11-08"
minutes: 2
---

# RB-3.13 Fix: Users contract diffs vs Go (deleteAccount, restoreAccount, data export)

Plan: [RB-3](./plan) · found by [RB-3.10](./phase-10-tests-a-users-and-auth-contract)

## Bug

- Failing test: pnpm check:rust-contract
- Expected: 0 diffs, check:schema-names green
- Actual: check:rust-contract fails with 9 diffs on users schemas (AccountDeletionBody, DeleteAccountInput.reason nullable, DataExportOutputBody.dataExport nullable, RestoredSession/RestoreDeviceInput names): users deleteAccount/restoreAccount/data export must match Go openapi byte for byte; users cannot reuse auth AuthPayload/DeviceInput because check:schema-names forbids duplicates, so put the shared DTO types in one place (rb_mod_auth_port or kernel http) and use the Go schema names: 9 diffs

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-3.10.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-3.10 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 2m: users deleteAccount/restoreAccount/data export match Go; AuthPayload/DeviceInput/AuthUser schemas shared via rb_mod_auth_port::schemas; check:rust-contract 0 diffs, gates:rust green
