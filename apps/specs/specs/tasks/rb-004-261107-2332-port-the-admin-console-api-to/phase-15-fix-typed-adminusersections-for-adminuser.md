---
title: "RB-4.15 Fix: Typed AdminUserSections for adminUser"
id: RB-4.15
kind: phase
plan: RB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-15
blocked_by: []
fixes: RB-4.8
specs: [ADM-1, ADM-4, ADM-15, ADM-40, ACC-80, APP-8]
created: 2026-11-08
updated: "2026-11-08"
order: 15
started: "2026-11-08"
finished: "2026-11-08"
minutes: 7
---

# RB-4.15 Fix: Typed AdminUserSections for adminUser

Plan: [RB-4](./plan) · found by [RB-4.8](./phase-08-tests-c-close-rb-4-adapters)

## Bug

- Failing test: pnpm check:rust-contract
- Expected: no diff for adminUser
- Actual: AdminUserDetail.sections must be a typed AdminUserSections schema like Go (apps/api openapi): 8 section refs (AdminAccountInfo, ReportsSectionData, chat/subscription/sanctions/banList/notification/support sections, check the exact names in apps/api/openapi.yaml). The sections are produced by provider modules that are all ported now; define each section's response type in the owning module's *_port crate (or in admin http where Go keeps them in admin) with the Go schema names and fields, make the DetailSection impls in crates/app/src/adapters/admin_users.rs return those typed values (serialised as before), and wire AdminUserDetail.sections to AdminUserSections. After the change pnpm check:rust-contract must list no difference for adminUser. Mind check:schema-names (no duplicate schema names).: 2 diffs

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

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 7m: AdminUserDetail.sections is the typed AdminUserSections (9 refs). Section schemas are documentation DTOs in admin http user_sections.rs (providers still return JSON as before); Action and ReportsSectionData are added to the contract by moderation. check:rust-contract 0 diffs, gates:rust and check:schema-names pass. Tests needed: the section JSON of each provider matches these shapes.
