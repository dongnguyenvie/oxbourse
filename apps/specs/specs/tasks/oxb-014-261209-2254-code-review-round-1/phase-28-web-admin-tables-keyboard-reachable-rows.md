---
title: "OXB-14.28 Web admin tables: keyboard-reachable rows"
id: OXB-14.28
kind: phase
plan: OXB-14
status: done
area: web
model: haiku
brainstorm: no
priority: P3
owner: Dong Nguyen
branch: task/oxb-14-23
blocked_by: []
specs: [XUI-7]
created: 2026-12-09
updated: "2026-12-10"
order: 28
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-14.28 Web admin tables: keyboard-reachable rows

Plan: [OXB-14](./plan)

## Goal

Admin rows that open on click can be reached and opened by keyboard.

## Spec

XUI-7; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P3** `apps/web/app/views/admin/ledger/reconciliation-tab.vue:73` and `apps/web/app/views/admin/support/view.vue:109` use `<TableRow class="cursor-pointer" @click=...>` with no focus or key handler; `Card`s carry `aria-label` without a role.

## Expected

A link or button in the row (or `tabindex` + Enter/Space); a landmark role where a label is set. The spec has no accessibility rule at all: add one to web.md (keyboard reach, accessible names, state not by colour only) in the same commit.

## Files owned

- Modify: `apps/web/app/views/admin/ledger/reconciliation-tab.vue`, `apps/web/app/views/admin/support/view.vue`, `apps/specs/specs/oxbourse/web.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:web`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: Admin ledger reconciliation and support rows are Tab-reachable and open on Enter/Space (WEB-73); WEB-74 added to web.md.
