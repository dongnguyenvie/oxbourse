---
title: "OXB-14.20 Decide the scope of oxb_app: services, money rules and adapters"
id: OXB-14.20
kind: phase
plan: OXB-14
status: todo
area: spec
model: opus
brainstorm: yes
priority: P2
owner:
branch:
blocked_by: [OXB-14.1, OXB-14.7, OXB-14.14, OXB-14.18]
specs: [ENG-580, ENG-583]
created: 2026-12-09
updated: "2026-12-09"
order: 20
---

# OXB-14.20 Decide the scope of oxb_app: services, money rules and adapters

Plan: [OXB-14](./plan)

## Goal

ENG-580/583 and the code agree on where the exchange services and the trade posting rules live.

## Spec

ENG-580, ENG-583; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Brainstorm

Options and the one chosen, before any edit.

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** `oxb_app` (wiring only, ENG-580) holds the shard runner (`apps/rust-api/crates/app/src/matching/shard.rs`, 477 lines), `marketdata/` (depth, ticker), `mm_bot/` and `apps/rust-api/crates/app/src/matching/ledger.rs:83` `pub fn trade_entry` (fee and posting rules); `apps/rust-api/crates/app/src/adapters/spot_depth.rs:80-85` starts feeds although ENG-583 limits an adapter to type mapping. Money rules in `app` bypass the module layer checks.

## Expected

Either amend ENG-580/583 (a `services` group, what an adapter may do) or open follow-up phases that move `trade_entry` into ledger/spot and the services into modules/engines. Record the decision with `pnpm task decide OXB-14`.

## Files owned

- Modify: `apps/specs/specs/oxbourse/engineering.md` (ENG-580, ENG-583), this plan (follow-up phases)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:spec` (`pnpm lint:spec` 0 duplicates)
- [ ] `pnpm format:check`
## Notes

## Log
