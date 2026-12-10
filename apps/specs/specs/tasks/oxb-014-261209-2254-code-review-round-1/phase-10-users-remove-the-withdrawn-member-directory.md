---
title: "OXB-14.10 Users: remove the withdrawn member directory; data export through the auth port"
id: OXB-14.10
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-10
blocked_by: []
specs: [ENG-581, ENG-567]
created: 2026-12-09
updated: "2026-12-10"
order: 10
started: "2026-12-09"
finished: "2026-12-10"
minutes: 23
---

# OXB-14.10 Users: remove the withdrawn member directory; data export through the auth port

Plan: [OXB-14](./plan)

## Goal

The withdrawn directory operations are gone, and `users` no longer reads tables owned by `auth`.

## Spec

ACC-190 (now withdrawn), ENG-581, ENG-567; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/users/src/http/mod.rs:36-37` still registers `members::members` and `member::member`, although ACC-190..195 are withdrawn by OXB-1 (`apps/specs/specs/oxbourse/accounts.md:128-136`). Any member pages through every active member's id and first name (phishing; the ids LED-31 transfers use).
- **P2** `apps/rust-api/crates/modules/users/src/infra/data_exports.rs:221` (`SELECT … FROM identities`) and `:245` (`FROM consents`) read auth's tables (written at `apps/rust-api/crates/modules/auth/src/infra/store.rs:356,422`), breaking ENG-581 / ENG-567.

## Expected

Delete both operations (and their schemas/tests); the export reads identities and consents through an `auth_port` call declared as a consumer trait in `users/src/app`.

## Files owned

- Delete: `apps/rust-api/crates/modules/users/src/http/{members,member}.rs` and their app use cases
- Modify: `apps/rust-api/crates/modules/users/src/http/mod.rs`, `apps/rust-api/crates/modules/users/src/infra/data_exports.rs`, `apps/rust-api/crates/modules/users/src/app/ports.rs`, `apps/rust-api/crates/modules/auth_port/src/lib.rs`, `apps/rust-api/crates/modules/auth/src/infra/store.rs`, `apps/rust-api/crates/app/src/modules/users.rs`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 23m: Removed members/member operations, use cases and directory repo port; data export reads identities and consents through Accounts (auth_port UserConsent).
