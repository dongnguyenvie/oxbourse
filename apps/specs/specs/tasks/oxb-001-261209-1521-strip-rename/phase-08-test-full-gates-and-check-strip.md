---
title: "OXB-1.8 Test: full gates and check:strip on the plan branch"
id: OXB-1.8
kind: phase
plan: OXB-1
status: done
area: test
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-1-8
blocked_by: [OXB-1.1, OXB-1.2, OXB-1.3, OXB-1.4, OXB-1.5, OXB-1.6, OXB-1.7]
specs: [ENG-561]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 36
---

# OXB-1.8 Test: full gates and check:strip on the plan branch

Plan: [OXB-1](./plan)

## Goal

Every gate (§3.11) is green and `pnpm check:strip` reports no hit.

## Spec

ENG-561; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: none
- Modify: leftovers of removed modules across packages/core, crates (kernel/core, users, admin, auth, files, app, infra), apps/web, packages/email, scripts, docs

## Steps

1. Run every gate and `pnpm check:strip`; fix what the earlier phases left (dead enums, codes, ports, filters, copy, i18n keys).
2. Fix three stale Rust tests (config example env, OpenAPI title, mailer template count and sender).
3. Allow-list with a reason what stays: the notifications push pipeline, profile photo, generic pub/sub, stock-photo mockup URLs.

## Acceptance

- [x] `pnpm check:strip` reports no leftovers in the failing groups
- [x] `check:enums`, `check:user-data`, `check:i18n`, `check:errors`, `check:deps`, `check:docs`, `check:generated` pass
- [x] `cargo test --workspace`: 517 passed, 0 failed

## Gates

- [x] `pnpm gates:rust`, `pnpm typecheck:all`, `pnpm --filter web check-types`, `pnpm check:api:web`, `pnpm format:check`, `pnpm lint:names`, `pnpm lint:spec`

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 36m: All gates and check:strip green; cleaned dead enums, codes, ports, filters, copy and i18n left by earlier phases; fixed 3 stale Rust tests; cargo test 517 passed
