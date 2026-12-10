---
title: "OXB-15.30 Docs: missing paths, architecture doc, adapter names, brand names in task files"
id: OXB-15.30
kind: phase
plan: OXB-15
status: todo
area: docs
model: haiku
brainstorm: no
priority: P3
owner:
branch:
blocked_by: [OXB-15.26]
specs: [ENG-536, ENG-583, MKD-1]
created: 2026-12-10
updated: 2026-12-10
order: 30
---

# OXB-15.30 Docs: missing paths, architecture doc, adapter names, brand names in task files

Plan: [OXB-15](./plan)

## Goal

Every path the docs name exists, the architecture doc matches the code, and the reference exchange names appear only where MKD-1 allows.

## Spec

ENG-536, ENG-583, MKD-1; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P3** `apps/rust-api/CLAUDE.md` does not exist but is referenced from `CLAUDE.md:18`, `docs/codebase-summary.md:11`, `docs/workflow.md:207`; `docs/new-project.md:124,456` names `crates/app/src/adapters/auth_moderation.rs` (missing). `check:docs` checks only line anchors, not paths.
- **P3** `docs/rust-api-architecture.md:17` names a `check_contract` tool that does not exist, `:20` omits `kernel/money` and `engines/`, and its "Ports and wiring" section puts adapters in `app/src/modules/<consumer>.rs` (ENG-583: `app/src/adapters/<consumer>_<provider>.rs`). Adapter files `copytrading_mirror`, `copytrading_desk`, `copytrading_stats`, `paper_stakes`, `futures_risk_book` don't follow `<consumer>_<provider>`.
- **P3** Third-party exchange brand names appear in task files outside `crates/infra/feeds`: `apps/specs/specs/tasks/oxb-012-*/` (plan.md and phases 01-05, 07, 08) and `apps/specs/specs/tasks/oxb-004-*/phase-03-*.md`.

## Expected

Create `apps/rust-api/CLAUDE.md` (or fix the references); `check:docs` fails on a missing path; the architecture doc current; adapter files renamed (after OXB-15 structure work); brand names in task files replaced by a neutral term.

## Files owned

- Create: `apps/rust-api/CLAUDE.md`
- Modify: `CLAUDE.md`, `docs/{codebase-summary,workflow,new-project,rust-api-architecture}.md`, `scripts/check-docs*` (path check), `apps/specs/specs/tasks/oxb-012-*/**`, `apps/specs/specs/tasks/oxb-004-*/phase-03-*.md`, adapter file renames in `crates/app/src/adapters/` and `crates/app/src/modules/` imports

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
- [ ] `pnpm gates:rust`

## Notes

