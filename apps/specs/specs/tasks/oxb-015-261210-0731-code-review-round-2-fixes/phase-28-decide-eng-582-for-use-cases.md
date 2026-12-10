---
title: OXB-15.28 Decide ENG-582 for use cases that call infra directly
id: OXB-15.28
kind: phase
plan: OXB-15
status: done
area: spec
model: opus
brainstorm: yes
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-28
blocked_by: [OXB-15.26]
specs: [ENG-582]
created: 2026-12-10
updated: "2026-12-10"
order: 28
started: "2026-12-10"
finished: "2026-12-10"
minutes: 18
---

# OXB-15.28 Decide ENG-582 for use cases that call infra directly

Plan: [OXB-15](./plan)

## Goal

The spec and the gate agree on whether `app/` may call `crate::infra` functions, and the modules follow.

## Owner decision (2026-12-10)

Amend ENG-582 to allow infra free functions to be called inside a use-case transaction, instead of moving about 80 files.

## Spec

ENG-582; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Brainstorm

<!-- Before any code: 2–3 options with trade-offs, the one chosen and why. -->

1. **Keep the rule**: extract a repository trait per module (copytrading, futures, spot, ledger; about 80 `app/` files) and add an `app → crate::infra` gate. Use cases take fakes, but it is a large move across four money modules late in the plan, with a high conflict and regression risk for little behaviour gain.
2. **Amend ENG-582** (chosen, owner decision 2026-12-10): `app/` may call its own module's `infra` free functions inside the use case's transaction. The boundary that still matters is kept and now checked: an `infra` function `app/` may call names no sqlx type, so `app` stays sqlx-free; tests of those use cases run in the module's database suite and pure steps live in `domain/` (ENG-442).
3. **Allow it without a gate**: cheapest, but leaves the spec silent on what `app/` may receive from `infra`, the gap the review found.

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** Files under `app/` importing `crate::infra`: copytrading 28, futures 27, spot 16, ledger 11 (e.g. `apps/rust-api/crates/modules/copytrading/src/app/admin_lead_applications.rs:7`); ENG-582 asks for a repository trait; `check:structure` does not catch an `app → infra` import, so use cases are bound to sqlx and cannot take fakes.

## Expected

Brainstorm: keep the rule (then plan the trait extraction per module as phases and add the gate) or amend ENG-582 to allow infra free functions in a transaction (then document the test approach). Record the owner's choice in the plan Decisions.

## Files owned

- Modify: `apps/specs/specs/oxbourse/engineering.md` (ENG-582), `apps/rust-api/tools/check_structure/check-structure.mjs` (if the rule stays), `docs/rust-api-architecture.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm lint:spec` (0 duplicates)
- [ ] `pnpm check:docs`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 18m: ENG-582 amended (owner decision): app/ may call its own infra free functions inside its transaction; check:structure now fails an infra pub fn naming a sqlx type; ENG-442 test approach: DB suite plus pure steps in domain.
