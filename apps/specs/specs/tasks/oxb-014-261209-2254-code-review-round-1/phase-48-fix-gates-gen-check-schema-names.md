---
title: "OXB-14.48 Fix: gates: gen:check schema names and task check review.md"
id: OXB-14.48
kind: phase
plan: OXB-14
status: done
area: infra
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-48
blocked_by: []
fixes: OXB-14.30
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-10
updated: "2026-12-10"
order: 48
started: "2026-12-10"
finished: "2026-12-10"
minutes: 4
---

# OXB-14.48 Fix: gates: gen:check schema names and task check review.md

Plan: [OXB-14](./plan) · found by [OXB-14.30](./phase-30-rule-citations-undefined-and-withdrawn-ids)

## Bug

- Failing test: `pnpm gen:check` (step "rust schema names") and `pnpm task check`
- Expected: both pass; generated bodies are `FooBarRequest` / `FooBarResponse` (ENG-58, ENG-592)
- Actual: the templates wrote `*InputBody` / `*OutputBody`; `task check` reported OXB-14's `review.md` as a stray file

## Files owned

- Modify: `scripts/gen/rust/templates.mjs`, `packages/repo-skills/scripts/lib/tasks.mjs`, `apps/specs/specs/oxbourse/engineering.md` (ENG-538)

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-14.30.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:infra` (gen:check 73/73, task check), `pnpm gates:rust`, `pnpm lint:spec`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 4m
