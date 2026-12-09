---
title: "RB-1.1 Fork setup: names, product line, task system for the Rust port"
id: RB-1.1
kind: phase
plan: RB-1
status: done
area: infra
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-1
blocked_by: []
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 1
started: "2026-11-07"
finished: "2026-11-07"
minutes: 2
---

# RB-1.1 Fork setup: names, product line, task system for the Rust port

Plan: [RB-1](./plan)

## Goal

The fork reads as the Rust + TypeScript boilerplate: names, product line, task system, and a `rust` area, without touching code.

## Spec

`docs/new-project.md` §3.2, §3.3 (names only); ENG-533, ENG-538.

## Files owned

- Modify: root `package.json` (`name` `rust-ts-boilerplate`, `description`), `CLAUDE.md` first paragraph (product line: "Rust + TypeScript boilerplate ...; API being ported from Go (`apps/api`) to Rust (`apps/rust-api`): RB-1"), `SUMMARY.md` product paragraph, `README.md` title and intro, `AGENTS.md` if it names the product, `apps/specs/specs/tasks/_index.md` and ENG-533 / ENG-538 examples `BP-` → `RB-`, `scripts/strip-terms.mjs` `names` group (`go-ts-boilerplate` stays a term to find), `.github/workflows/api-image.yml` image name.
- Do not rename `apps/specs/specs/boilerplate` (the spec stays Boilerplate's), Go code, containers or env names.

## Steps

1. Names: kebab `rust-ts-boilerplate`, display `Rust Boilerplate`, prefix `RB` (already set in `tasks.config.json` by the plan commit).
2. Product line as in *Files owned*; say the Go API stays until the port ends.
3. `git grep -n 'BP-[0-9]'` outside `apps/specs/specs/tasks/` and spec rule history: examples become `RB-`; real history citations in code comments stay.
4. `pnpm install && pnpm generate` once to prove nothing broke.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-1` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] `CLAUDE.md`, `SUMMARY.md`, `README.md` describe the Rust boilerplate; `pnpm task check` passes with prefix `RB`.

## Gates

- [ ] `pnpm gates:infra`, `pnpm lint:spec`, `pnpm check:docs`, `pnpm format:check`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.1 blocked`, never done.

## Notes

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 2m: Names (rust-ts-boilerplate, RB), product line in CLAUDE/SUMMARY/README, BP- examples to RB- in ENG-533/538, tasks _index, docs/workflow, repo-skills README/tasks.mjs, specs tasks.ts/vite.config.ts (outside owned list, additive); strip-terms gains rust-ts-boilerplate; image name rust-ts-boilerplate-api. No tests needed.
