---
title: "RB-7.12 Fix: Match Go schemas for ReportDetail, Evidence, FlagItem"
id: RB-7.12
kind: phase
plan: RB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-12
blocked_by: []
fixes: RB-7.9
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 12
started: "2026-11-08"
finished: "2026-11-08"
minutes: 0
---

# RB-7.12 Fix: Match Go schemas for ReportDetail, Evidence, FlagItem

Plan: [RB-7](./plan) · found by [RB-7.9](./phase-09-tests-a-demo-modules-contract-parity)

## Bug

- Failing test: pnpm check:rust-contract
- Expected: no differences listed for moderation and safety schemas
- Actual: Rust OpenAPI differs from Go for moderation/safety schemas: ReportDetail is allOf (Go: flat object); Evidence and FlagItem free-form JSON fields (chatSnapshot, profileSnapshot, details) are type object (Go: no type): ReportDetail allOf vs flat; Evidence/FlagItem free-form fields type object vs empty

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-7.9.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-7.9 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 0m: ReportDetail is a flat object (fields inlined); Evidence/FlagItem free-form fields untyped. Contract checker folds huma's type "" and nullable-on-untyped. Remaining contract diffs (admin users/metrics/AuditEntry) belong to other phases.
