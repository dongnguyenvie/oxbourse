---
title: "OXB-14.31 Test: regressions for the P0 and P1 fixes"
id: OXB-14.31
kind: phase
plan: OXB-14
status: todo
area: test
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-14.1, OXB-14.2, OXB-14.3, OXB-14.4, OXB-14.5, OXB-14.6, OXB-14.7, OXB-14.8, OXB-14.9, OXB-14.10, OXB-14.11, OXB-14.12, OXB-14.13]
specs: [SPT-14, SEC-9, LED-20, LED-21, XAP-4, ACC-72]
created: 2026-12-09
updated: "2026-12-09"
order: 31
---

# OXB-14.31 Test: regressions for the P0 and P1 fixes

Plan: [OXB-14](./plan)

## Goal

Each P0/P1 finding of this plan has a test that fails on the old code.

## Spec

SPT-14, SEC-9, LED-20, LED-21, XAP-4, ACC-72; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- Lost append ack keeps the hold and settles; crash after commit is swept (OXB-14.1).
- createApiKey / email change / unlink without step-up → `STEP_UP_REQUIRED` (OXB-14.2).
- Writer batch vs concurrent `place_hold` on the same member: no deadlock; concurrent duplicate transfer → replay (OXB-14.4).
- Banned member's API key refused (OXB-14.5); native order rate limit (OXB-14.6); market-data service publishes index and candles (OXB-14.7).
- Web: idempotency key renewed on edit, depth resync on symbol switch, load-more survives poll, trade side, ticker header (OXB-14.8, .11, .12).

## Expected

Tests in `crates/app/tests`, module `tests/` and web unit tests; a failure becomes a fix phase (`pnpm task fix`).

## Files owned

- Create: `apps/rust-api/crates/app/tests/review_round_1.rs`, module `tests/` files, web `*.spec.ts` next to the composables

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).
- [ ] Finding 5 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust` and `pnpm gates:web`; the new tests pass
- [ ] `pnpm format:check`
## Notes

## Log
