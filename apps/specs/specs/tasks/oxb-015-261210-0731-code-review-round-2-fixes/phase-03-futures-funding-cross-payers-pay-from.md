---
title: "OXB-15.3 Futures funding: cross payers pay from available; a late mark step never skips funding"
id: OXB-15.3
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-3
blocked_by: [OXB-15.2]
specs: [RSK-8, RSK-31, RSK-33, RSK-34, RSK-51]
created: 2026-12-10
updated: "2026-12-10"
order: 3
started: "2026-12-10"
finished: "2026-12-10"
minutes: 3
---

# OXB-15.3 Futures funding: cross payers pay from available; a late mark step never skips funding

Plan: [OXB-15](./plan)

## Goal

Every funding interval is applied once with the payments RSK-31/RSK-34/RSK-51 describe, including after a late tick or downtime.

## Spec

RSK-8, RSK-31, RSK-33, RSK-34, RSK-51; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/engines/risk/src/funding.rs:382` caps every payer: `let paid = due.min(iso.margin.minor().max(0));`. `FundingApplication` (`apps/rust-api/crates/modules/futures/src/domain/risk_loop.rs:68`) does not carry `due`, so `cross_funding_effect` (`apps/rust-api/crates/modules/futures/src/domain/cross.rs:83-86`) computes `rest = owed − margin_paid` ≈ 0 and never charges `available`. RSK-34: a cross payer "pays the rest from its `available`"; today the fund pays it.
- **P1** `apps/rust-api/crates/modules/futures/src/app/mark_feed.rs:358`: `at = grid_floor(now_ms(), tick_ms).max(next)` skips missed grid times and a failed `step_one` is only logged; `funding_feed.rs:294` closes an interval only when `at == funding_ms`, otherwise records `SkipReason::NoMark` (`:336`). One late 250 ms step at 08:00:00 skips 8 h of funding; RSK-8/RSK-33 allow `noMark` only when there is no fresh index.
- **P2** `funding_feed.rs` `follow` catch-up after downtime computes past funding times on today's positions (`positions.positions(..)`): members who opened after 08:00 pay for 08:00, members who closed are skipped. RSK-33 says "as held then".
- **P2** `funding_feed.rs:449` `impl EventDecoder for FundingDecoder` is unused and the module doc (`:4`) still says the ledger-writer posts funding; wired, it would post twice and its per-member reference collides for hedge sides (RSK-34). Remove it.

## Expected

Carry `due` to the application so a cross payer pays margin then `available` then the fund; the funding grid point is always stepped (or the interval closes on the first tick after it); catch-up either uses positions as of the funding time or the spec bounds and states it; the dead decoder goes.

## Files owned

- Modify: `apps/rust-api/crates/engines/risk/src/funding.rs`, `apps/rust-api/crates/modules/futures/src/domain/{risk_loop,cross}.rs` (funding parts), `apps/rust-api/crates/modules/futures/src/app/{mark_feed,funding_feed}.rs`, `apps/specs/specs/oxbourse/futures.md` (RSK-33, RSK-34)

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

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 3m: cross funding payer pays due past margin from available (due carried to FundingPayment); interval closes on first mark tick within FUNDING_SAMPLE_MS after the funding time; catch-up past FUNDING_SETTLE_MAX_DELAY_MS skipped late; FundingDecoder removed; unknown liquidation close of a flat position not re-appended, second close refused reduce-only at settlement (RSK-25, RSK-28)
