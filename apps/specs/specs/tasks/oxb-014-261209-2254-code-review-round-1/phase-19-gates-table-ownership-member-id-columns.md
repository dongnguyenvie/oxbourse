---
title: "OXB-14.19 Gates: table ownership, member_id columns, foreign keys"
id: OXB-14.19
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-19
blocked_by: [OXB-14.10, OXB-14.18]
specs: [ENG-129, ENG-567, ENG-593]
created: 2026-12-09
updated: "2026-12-10"
order: 19
started: "2026-12-10"
finished: "2026-12-10"
minutes: 2
---

# OXB-14.19 Gates: table ownership, member_id columns, foreign keys

Plan: [OXB-14](./plan)

## Goal

The structure, user-data and migration checks catch what this review found by hand.

## Spec

ENG-129, ENG-567, ENG-593; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** ENG-567 says `check:structure` "also checks table ownership"; `apps/rust-api/tools/check_structure/check-structure.mjs` has no table check (so `users` reading `identities` passed).
- **P2** `apps/rust-api/tools/check_user_data/check-user-data.mjs:22-23` matches `user_id|…|swiper|blocker…_id` but not `member_id`; `spot_orders.member_id`, `api_keys.member_id`, `spot_listen_keys.member_id`, `spot_trades.{maker,taker}_member_id` pass only because they were listed by hand; the regex still names the removed demo's columns.
- **P2** `check:migrations` accepts a `REFERENCES` to another module's table (see OXB-14.18).

## Expected

Each check fails on the cases above with a clear message.

## Files owned

- Modify: `apps/rust-api/tools/check_structure/`, `apps/rust-api/tools/check_user_data/`, `apps/rust-api/tools/check_migrations/`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 2m: check:structure checks table ownership (tools/table-owners.mjs), check:user-data matches member_id columns, check:migrations fails on cross-module REFERENCES; ledger->assets read is a listed TABLE_EXCEPTION. gates:rust: clippy fails on pre-existing unused var in crates/app/tests/files_support_notifications_flows.rs (on plan/oxb-14)
