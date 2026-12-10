---
title: "OXB-15.30 Docs: missing paths, architecture doc, adapter names, brand names in task files"
id: OXB-15.30
kind: phase
plan: OXB-15
status: done
area: docs
model: haiku
brainstorm: no
priority: P3
owner: Dong Nguyen
branch: task/oxb-15-30
blocked_by: [OXB-15.26]
specs: [ENG-536, ENG-583, MKD-1]
created: 2026-12-10
updated: "2026-12-10"
order: 30
started: "2026-12-10"
finished: "2026-12-10"
minutes: 11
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

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm lint:spec` (0 duplicates)
- [x] `pnpm check:docs`
- [x] `pnpm format:check`
- [x] `pnpm gates:rust`

## Notes

- `check:docs` now also fails on a missing path (`scripts/doc-paths.mjs`, ENG-536); `pnpm test:docs` covers it, the architecture doc, the five renames and the source names in task files.
- Renamed: `copytrading_{mirror,desk,stats}` → `copytrading_futures_{mirror,desk,stats}`, `paper_stakes` → `paper_binary`, `futures_risk_book` → `futures_ledger_book`; ENG-583 allows the `_<what>` suffix.
- Not in the finding, still not `<consumer>_<provider>` by name: `admin_metrics`, `copytrading_accounts`, `copytrading_audit`, `copytrading_eligibility`, `futures_signer`, `spot_signer`, `spot_depth`, `spot_notify`, `noop`.
- Task files call the price sources by number; the feed-adapter table of `market-data.md` names them.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 11m: agent docs paths checked by check:docs; architecture doc current; five adapters renamed; source names out of task files
