---
title: OXB-14.5 API keys stop working when the member is banned or suspended
id: OXB-14.5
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
specs: [ACC-72, XAP-7]
created: 2026-12-09
updated: "2026-12-09"
order: 5
finished: "2026-12-09"
---

# OXB-14.5 API keys stop working when the member is banned or suspended

Plan: [OXB-14](./plan)

## Goal

A banned or suspended member cannot place or cancel orders with an API key.

## Spec

ACC-72, XAP-7; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/apikeys/src/infra/mod.rs:142` looks a key up with `WHERE api_key = $1 AND revoked_at IS NULL` and never checks the member; `apps/rust-api/crates/modules/apikeys/src/app/listeners.rs` handles only `users.deleted` / `users.purged`. The status check `member_refused` exists only in the session validator (`apps/rust-api/crates/modules/auth/src/app/validator.rs:55,74`). A banned member keeps trading through `/api/v3/order`.

## Expected

Either revoke keys on the ban/suspend event, or have `verify_signed` / `verify_key` check member status through `users_port`; write the rule into trading-api.md (XAP-7).

## Files owned

- Modify: `apps/rust-api/crates/modules/apikeys/src/app/{listeners,verify}.rs`, `apps/rust-api/crates/modules/apikeys/src/app/ports.rs` (consumer trait), `apps/rust-api/crates/app/src/modules/apikeys.rs` (adapter), `apps/specs/specs/oxbourse/trading-api.md`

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

- 2026-12-09 todo → done: member status checked through a Members consumer trait on every key check; unit test member_refused; XAP-7 updated
