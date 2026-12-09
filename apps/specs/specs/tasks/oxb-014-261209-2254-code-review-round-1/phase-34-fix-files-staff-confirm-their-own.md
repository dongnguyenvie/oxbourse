---
title: "OXB-14.34 Fix: files: staff confirm their own presigned upload"
id: OXB-14.34
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
fixes: OXB-14.23
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-10
updated: "2026-12-10"
order: 34
finished: "2026-12-10"
---

# OXB-14.34 Fix: files: staff confirm their own presigned upload

Plan: [OXB-14](./plan) · found by [OXB-14.23](./phase-23-exposure-internal-metrics-staff-only-generic)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: adminConfirmUpload (tag admin-files, /v1/admin/files/{id}/confirm) confirms a row the calling staff member presigned; the spec rule is written in the same ticket
- Actual: staff can presign a generic upload but cannot confirm it: confirmFileUpload is member-only and checks owner_user_id: no staff confirm exists; the flow tests hand the row to a member as a test seam

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-14.23.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-14.23 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → done: merged on plan/oxb-14: adminConfirmUpload, flow-test seam replaced
