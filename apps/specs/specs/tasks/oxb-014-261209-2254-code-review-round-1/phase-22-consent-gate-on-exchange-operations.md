---
title: OXB-14.22 Consent gate on exchange operations
id: OXB-14.22
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-22
blocked_by: [OXB-14.2, OXB-14.6]
specs: [ACC-27, ACC-92, ENG-68]
created: 2026-12-09
updated: "2026-12-10"
order: 22
started: "2026-12-10"
finished: "2026-12-10"
minutes: 7
---

# OXB-14.22 Consent gate on exchange operations

Plan: [OXB-14](./plan)

## Goal

A member with stale consent gets `CONSENT_REQUIRED` from trading, transfer and API key operations.

## Spec

ACC-27, ACC-92, ENG-68; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** spot, ledger and apikeys handlers take raw `MemberAuth` (`apps/rust-api/crates/modules/spot/src/http/place_spot_order.rs:68`, `apps/rust-api/crates/modules/ledger/src/http/create_transfer.rs:64`, `apps/rust-api/crates/modules/apikeys/src/http/create_api_key.rs:51`); only `ConsentedMember` (`apps/rust-api/crates/modules/users/src/http/schemas.rs:31-32`) calls `require_consent`. ACC-92 says `MemberAuth` itself refuses, the skip-consent variant being the exception.

## Expected

The consent check moves into the shared member extractor (kernel/http) with an explicit skip variant for the ACC-27 list, so new modules cannot forget it.

## Files owned

- Modify: `apps/rust-api/crates/kernel/http/src/guard.rs`, `apps/rust-api/crates/modules/users/src/http/schemas.rs`, the ACC-27 exempt handlers

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 7m: MemberAuth runs the consent check via a ConsentChecker bound by auth; MemberAuthSkipConsent for acceptConsent, signOut, deleteAccount
