---
title: "RB-4.13 Fix: Align admin schemas with the Go contract"
id: RB-4.13
kind: phase
plan: RB-4
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-13
blocked_by: []
fixes: RB-4.6
specs: [ADM-1, ADM-4, ADM-15, ADM-40, ACC-80, APP-8]
created: 2026-11-08
updated: "2026-11-08"
order: 13
started: "2026-11-08"
minutes: 3
finished: "2026-11-08"
---

# RB-4.13 Fix: Align admin schemas with the Go contract

Plan: [RB-4](./plan) · found by [RB-4.6](./phase-06-tests-a-admin-contract-parity-with)

## Bug

- Failing test: pnpm check:rust-contract: admin entries (GET /v1/admin/metrics params, schema AdminUserDetail, AdminUserSections, UserListItem, MemberStatusChoice, AuditEntry)
- Expected: 0 admin differences in check:rust-contract
- Actual: admin operations differ from the Go contract in schema details: metrics query nullable array, AdminUserDetail.sections (AdminUserSections ref), UserListItem.status (plain string in Go, MemberStatusChoice ref in Rust), AuditEntry before/after type, OKOutputBody missing: 7 admin differences (the campaigns, push-token and marketing ones belong to RB-5)

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-4.6.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-4.6 reruns the tests -->

## Notes

- closed by coordinator: 5 of 7 diffs fixed, the remaining AdminUserDetail.sections typing is RB-4.15

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): Fixed 5 of 7 admin differences in apps/rust-api/crates/modules/admin/src/http: adminMetrics metrics query nullable; UserListItem.status plain string (same wire values); AuditEntry before/after as untyped values (no nullable). check:rust-contract now 2 differences, both AdminUserSections: AdminUserDetail.sections must ref a typed AdminUserSections (9 required sections). Its refs (AdminAccountInfo, AdminMemberInfo, AdminPhoto, AdminSessionInfo, AdminSubscription, OnBanListSection, ChatStats, ReportsSectionData and their refs FlagItem, ReportMade, AppealReport) are owned by the providers (users, photos, subscriptions, chats, moderation RB-7.7) and are not in Rust components; a typed struct without real providers would not match the runtime (Pending sections emit empty values). Needs the provider-side shapes, or a decision from the coordinator to port those shapes into admin http. Gates: pnpm gates:rust passed. No test was changed.
- 2026-11-08 blocked → done (Nolan)
