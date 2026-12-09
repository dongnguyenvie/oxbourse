---
title: "OXB-14.16 Contract: per-operation problem responses with their codes"
id: OXB-14.16
kind: phase
plan: OXB-14
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P2
owner:
branch:
blocked_by: [OXB-14.15]
specs: [ENG-592]
created: 2026-12-09
updated: "2026-12-09"
order: 16
---

# OXB-14.16 Contract: per-operation problem responses with their codes

Plan: [OXB-14](./plan)

## Goal

Every operation lists its 4xx/5xx problem responses and codes in the contract.

## Spec

ENG-592; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** `apps/rust-api/crates/kernel/http/src/openapi.rs:115-117` only adds a `default` problem to every operation; just `apps/rust-api/crates/modules/realtime/src/http/realtime.rs:30` declares a 4xx. ENG-592: every operation keeps "the problem responses with their codes" (e.g. `placeSpotOrder` 409/422/503, `adminCreateSpotMarket` 409 `MARKET_EXISTS`, staff 403 `PERMISSION_REQUIRED`).

## Expected

Each `#[utoipa::path]` declares its statuses and codes (a helper for the common 401/403/422 sets).

## Files owned

- Modify: `apps/rust-api/crates/kernel/http/src/openapi.rs`, `apps/rust-api/crates/modules/*/src/http/**` (path annotations only)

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
