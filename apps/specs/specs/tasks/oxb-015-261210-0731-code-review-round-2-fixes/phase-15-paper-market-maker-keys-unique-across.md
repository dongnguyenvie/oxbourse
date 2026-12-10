---
title: "OXB-15.15 Paper market-maker: keys unique across restarts, hard inventory limit, running position"
id: OXB-15.15
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-15
blocked_by: [OXB-15.13]
specs: [PAP-10, PAP-11, LED-20]
created: 2026-12-10
updated: "2026-12-10"
order: 15
started: "2026-12-10"
finished: "2026-12-10"
minutes: 68
---

# OXB-15.15 Paper market-maker: keys unique across restarts, hard inventory limit, running position

Plan: [OXB-15](./plan)

## Goal

The market-maker quotes after a restart, never exceeds `MM_MAX_INVENTORY`, and does not re-read its whole fill history.

## Spec

PAP-10, PAP-11, LED-20; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/paper/src/app/mm_bot.rs:194` keys orders `mm:{symbol}:{round}:{side}:{level}` and `round` (`:34`) restarts at 0 each process, while the spot key is unique per member forever (`spot_orders_member_idempotency_key`). After a restart every ladder replays an old order (counted `placed`) or gets `IDEMPOTENCY_CONFLICT`: the bot quotes nothing until `round` passes the previous run's count.
- **P2** `apps/rust-api/crates/modules/paper/src/app/mm_bot_quote.rs:91` `may_buy = inventory < max_inventory` only decides whether to quote a side; a full ladder of `levels × size` can push the position well past `MM_MAX_INVENTORY` (PAP-11), and the position is cached 10 s.
- **P2** `mm_bot.rs:218` / `apps/rust-api/crates/app/src/adapters/paper_spot.rs:119` page every fill ever (100 per call) every 10 s; `paper_spot.rs:133` counts an unparsable quantity as 0 (`unwrap_or_default()`).

## Expected

A run id (or start time) in the key; the quoted size per side capped at the room left; the position kept running (or read from the balance) and parse errors surfaced.

## Files owned

- Modify: `apps/rust-api/crates/modules/paper/src/app/{mm_bot,mm_bot_quote}.rs`, `apps/rust-api/crates/app/src/adapters/paper_spot.rs`, `apps/specs/specs/oxbourse/paper.md` (PAP-10, PAP-11)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 1h 8m: Order keys carry a run id; each ladder side is capped at the room left; the position runs on from the newest counted fill and is read only after the cancelled ladder is closed; unparsable quantities fail the cycle (PAP-13). oxb_mod_paper + oxb_app with TEST_DATABASE_URL: 169 passed, 0 failed, 3 ignored. Not changed: adminGetMmBot (spot admin_mm_bot.rs) still pages every fill and reads an unparsable quantity as 0.
