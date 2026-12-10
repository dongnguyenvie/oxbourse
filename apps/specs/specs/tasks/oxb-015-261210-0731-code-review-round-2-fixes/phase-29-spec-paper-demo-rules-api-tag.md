---
title: "OXB-15.29 Spec: paper demo rules, API tag list, binary price window settings"
id: OXB-15.29
kind: phase
plan: OXB-15
status: todo
area: spec
model: haiku
brainstorm: no
priority: P2
owner:
branch:
blocked_by: []
specs: [PAP-2, PAP-4, XAP-1, BIN-3, BIN-20]
created: 2026-12-10
updated: 2026-12-10
order: 29
---

# OXB-15.29 Spec: paper demo rules, API tag list, binary price window settings

Plan: [OXB-15](./plan)

## Goal

The spec describes the demo as built (faucet), lists every tag, and says where the binary price window lives.

## Owner decision (2026-12-10)

Withdraw PAP-2 and PAP-4 (paper shards, DEMO_MODE); the faucet is the demo design.

## Spec

PAP-2, PAP-4, XAP-1, BIN-3, BIN-20; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** PAP-2 (`apps/specs/specs/oxbourse/paper.md:14`, `*-PAPER` shards and symbols) and PAP-4 (`:16`, `DEMO_MODE=true` paper-only deploy) have no code; the demo deploy uses `DEMO_FAUCET_ENABLED` (FCT). Withdraw them or plan them.
- **P3** XAP-1's tag list leaves out `faucet` and `copytrading`.
- **P3** BIN-3/BIN-20 describe `BIN_PRICE_WINDOW_MS` and `BIN_PRICE_GRACE_MS` as settings with defaults, but `apps/rust-api/crates/modules/binary/src/domain/rounds.rs` uses constants.

## Expected

PAP-2/PAP-4 withdrawn (or rewritten to the faucet design) with citations updated; XAP-1 complete; BIN-3/20 say constants (or the code reads Config: then this phase is rust).

## Files owned

- Modify: `apps/specs/specs/oxbourse/{paper,trading-api,binary}.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm lint:spec` (0 duplicates)
- [ ] `pnpm check:docs`
- [ ] `pnpm format:check`

## Notes

