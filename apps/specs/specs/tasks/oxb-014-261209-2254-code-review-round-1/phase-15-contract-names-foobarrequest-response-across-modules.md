---
title: "OXB-14.15 Contract names FooBarRequest/Response across modules, shared paging helpers, gate"
id: OXB-14.15
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-15
blocked_by: [OXB-14.2, OXB-14.5, OXB-14.6, OXB-14.10, OXB-14.14, OXB-14.22, OXB-14.44]
specs: [ENG-58, ENG-61, ENG-592]
created: 2026-12-09
updated: "2026-12-10"
order: 15
started: "2026-12-10"
minutes: 66
rerun: yes
finished: "2026-12-10"
---

# OXB-14.15 Contract names FooBarRequest/Response across modules, shared paging helpers, gate

Plan: [OXB-14](./plan)

## Goal

Request and response schemas are named `FooBarRequest` / `FooBarResponse`, the paging/validation helpers live once in the kernel, and `check:schema-names` enforces the names.

## Spec

ENG-58, ENG-61, ENG-592; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** 63 structs are `*InputBody` / `*OutputBody` (e.g. `apps/rust-api/crates/modules/spot/src/http/place_spot_order.rs:21`, `apps/rust-api/crates/modules/ledger/src/http/create_transfer.rs:18` `CreateTransferBody`, `apps/rust-api/crates/modules/apikeys/src/http/create_api_key.rs:17`); zero `*Request` schemas in 190 (ENG-58). `check:schema-names` checks only uniqueness.
- **P3** `fn default_first()` ×13 (six in ledger, two returning 50) next to `apps/rust-api/crates/kernel/core/src/paging.rs:14` `DEFAULT_FIRST`; `pub fn invalid(location, message)` ×~10 (`apps/rust-api/crates/modules/ledger/src/http/schemas.rs:91`, `apps/rust-api/crates/modules/auth/src/http/schemas.rs:56`); `fn non_empty` ×6 (ENG-61).

## Expected

`#[schema(as = FooBarRequest)]` / `FooBarResponse` everywhere; helpers in `oxb_kernel_http` / `oxb_kernel_core`; the name rule in `tools/check_schema_names`; web imports follow.

## Files owned

- Modify: `apps/rust-api/crates/modules/*/src/http/**`, `apps/rust-api/crates/kernel/core/src/paging.rs`, `apps/rust-api/crates/kernel/http/src/` (validation helpers), `apps/rust-api/tools/check_schema_names/`, web imports of renamed generated types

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

- OXB-14.17 wrote ENG-58 as one tag per module (staff operations `admin-<owning module>`); 14.15 retags the admin operations (`admin-users`, `admin-accounts`, `admin-audit`, `admin-metrics`, `admin-auth`) in code and web to match.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 1h 6m: Request/Response contract names, kernel helpers, schema-names gate
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-14.44
- 2026-12-10 blocked → done (Dong Nguyen): tags follow ENG-58 after OXB-14.44
