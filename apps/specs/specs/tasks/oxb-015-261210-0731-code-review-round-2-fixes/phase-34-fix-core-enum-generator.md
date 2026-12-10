---
title: "OXB-15.34 Generators: fix the core:enum generator"
id: OXB-15.34
kind: phase
plan: OXB-15
status: done
area: core
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-34
blocked_by: []
specs: [ENG-510, ENG-104]
created: 2026-12-10
updated: "2026-12-10"
order: 34
started: "2026-12-10"
finished: "2026-12-10"
minutes: 6
---

# OXB-15.34 Generators: fix the core:enum generator

Plan: [OXB-15](./plan)

## Goal

`pnpm gen core:enum` produces an enum in `packages/core` that passes the gates without hand edits, as found while adding the copy-trading enums in OXB-15.19.

The defect (`scripts/gen/targets/core.mjs`):

- a value that starts with a digit became the member name: `--values 7d` wrote `7D = '7D'`, which is not a valid TypeScript or Rust identifier;
- every value was upper-cased, so the wire value changed: `7d` became `7D`, `winRate` became `WIN_RATE`, `fixed_amount` became `FIXED_AMOUNT`. The copy enums had to be written by hand.

## Spec

ENG-512 (the naming rule is written there), ENG-104, ENG-510.

## Files owned

- Create: `scripts/gen/tests/core-enum.test.mjs`
- Modify: `scripts/gen/{index,check}.mjs`, `scripts/gen/lib/names.mjs`, `scripts/gen/targets/core.mjs`, `package.json` (`gen:test`, `gates:infra`), `engineering.md` (ENG-512), the copy enums of `packages/core` and `kernel/core`

## Steps

1. A `--values` item is written as it is; the member name is derived from it (`7d` → `D7`, `winRate` → `WIN_RATE`, `2fa` → `V2FA`); two values with one name are refused.
2. Tests under `scripts/gen/tests`; `gen:check` also generates a sample with such values.
3. Regenerate `LeaderboardPeriod`, `LeaderboardSort` and `CopyMode` with the generator.

## Acceptance

- [x] Wire values are unchanged and every member name is a valid identifier.
- [x] The copy enums are the generator's output; the TypeScript file is identical to the hand-written one, and in Rust only `AllTime` became `All` (nothing used it).

## Gates

- [x] `pnpm gates:infra` (`gen:test` 3/3, `gen:check` 75/75), `check:enums`, `pnpm gates:web`, `pnpm gates:rust`, `pnpm lint:spec`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 6m
