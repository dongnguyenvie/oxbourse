---
title: "OXB-15.31 Style: lint allows, dead fields, duplicate enums, log fields, stale docs"
id: OXB-15.31
kind: phase
plan: OXB-15
status: todo
area: rust
model: haiku
brainstorm: no
priority: P3
owner:
branch:
blocked_by: [OXB-15.2, OXB-15.4, OXB-15.5, OXB-15.7, OXB-15.10, OXB-15.11, OXB-15.13, OXB-15.26, OXB-15.27]
specs: [ENG-530, ENG-594]
created: 2026-12-10
updated: 2026-12-10
order: 31
---

# OXB-15.31 Style: lint allows, dead fields, duplicate enums, log fields, stale docs

Plan: [OXB-15](./plan)

## Goal

Every `#[allow]` says why, no struct-wide `dead_code` hides unused fields, and log messages and fields follow one style.

## Spec

ENG-530, ENG-594; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P3** `#[allow(clippy::too_many_arguments)]` with no reason: `apps/rust-api/crates/modules/futures/src/infra/mod.rs:723,750,849`, `apps/rust-api/crates/modules/futures/src/app/projector.rs:105,333,441,495,643,727`, `apps/rust-api/crates/modules/futures/src/app/mod.rs:465`, `apps/rust-api/crates/modules/futures/src/app/risk_service_adl.rs:188`, `apps/rust-api/crates/modules/copytrading/src/lib.rs:49`, `apps/rust-api/crates/modules/copytrading/src/app/{mod.rs:257,lead_desk.rs:136}`, `apps/rust-api/crates/modules/wallet/src/app/chain_watch_job.rs:336`, `apps/rust-api/crates/modules/binary/src/app/mod.rs:450`.
- **P3** `#[allow(dead_code)]` on `UseCases` hides never-read `jobs`/`events` fields with "later phases" comments and no ticket: `apps/rust-api/crates/modules/paper/src/app/mod.rs:113`, `apps/rust-api/crates/modules/binary/src/app/mod.rs:427`, `apps/rust-api/crates/modules/spot/src/app/mod.rs:272`, `apps/rust-api/crates/modules/ledger/src/app/mod.rs:44`. Binary: `RoundStatus` is used only in tests while `place_binary_order` compares `round.status != "open"`; `domain::orders::Side` and `domain::settlement::OrderSide` are the same enum; `#[ignore = "test ticket: …"]` stubs in paper and marketdata carry no ticket id.
- **P3** Log style is mixed: wallet and copytrading log snake_case event ids (`"wallet_withdrawal_send_step_failed"`, `withdrawal_send_job.rs:233`; `"copytrading_compute_stats_failed"`), the rest `"module: prose"`; the member field is `member_id`, `member`, `account` or `wallet`. `apps/rust-api/crates/modules/binary/src/app/admin_binary.rs:277` writes an audit row with no actor when the admin id doesn't parse (`.ok()`).
- **P3** Stale docs: `apps/rust-api/crates/modules/futures/src/app/risk_service_hedge.rs` module doc says hedge positions hold no conditional orders; `FillSettlement::is_shortfall` cites the removed `ShortfallPolicy::PauseReduceOnly`; `apps/rust-api/crates/app/src/adapters/noop.rs:43` `TODO(WAL-26)` cites a rule, not a ticket.

## Expected

A reason on every allow (or a params struct); dead fields removed; `RoundStatus` used, one `Side`; ignore stubs cite their ticket; one log style (`module: prose`, `member_id`); the audit actor required; docs current.

## Files owned

- Modify: the files listed in the findings (attributes, doc comments and log calls only)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

