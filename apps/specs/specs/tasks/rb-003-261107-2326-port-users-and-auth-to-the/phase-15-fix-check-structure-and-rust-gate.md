---
title: "RB-3.15 Fix: check_structure and rust gate scripts fail on Windows path separators"
id: RB-3.15
kind: phase
plan: RB-3
status: done
area: infra
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-15
blocked_by: []
fixes: RB-3.12
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 15
started: "2026-11-08"
minutes: 15
finished: "2026-11-08"
---

# RB-3.15 Fix: check_structure and rust gate scripts fail on Windows path separators

Plan: [RB-3](./plan) · found by [RB-3.12](./phase-12-tests-c-close-rb-3-adapters)

## Bug

- Failing test: pnpm gates:rust on Windows (02 geekom)
- Expected: gates pass
- Actual: pnpm gates:rust fails on Windows at apps/rust-api/tools/check_structure/check-structure.mjs: it splits paths on '/' so every file under crates\ is flagged as breaking the snake_case rule ENG-595; make all repo check scripts under apps/rust-api/tools and scripts portable (normalise path separators with path.posix / replace backslashes) and list any *.sh gate that cannot run on Windows: check:structure flags all crates paths

## Files owned

- Modify: `apps/rust-api/tools/check_structure/check-structure.mjs`, `scripts/check-doc-anchors.mjs`, `packages/repo-skills/scripts/task.mjs`

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-3.12.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] fast checks only (`pnpm gates:infra`); RB-3.12 reruns the tests

## Notes

- Root cause: `check-structure.mjs` split `path.relative()` output on `'/'` and took `basename` with `split('/')`. On Windows `path.relative` returns `\`, so each crate path and each file name came out as one segment and failed the snake_case and crate-layout rules. Fixed with `path.sep` and `basename`; violation paths print with `/` on every OS.
- Same bug class fixed in two more scripts: `scripts/check-doc-anchors.mjs` (the git-diff set compared `\` paths to `/` names; the historical-basename exemption split on `/`) and `packages/repo-skills/scripts/task.mjs` (`renumber` argument split on `/` only). Other `apps/rust-api/tools` and `scripts/check-*` files already use `path.sep`, `posix` helpers, or git output.
- Not portable to Windows (none is in a gate): `scripts/worker-sync.sh`, `apps/api/scripts/test-stack.sh`, `apps/rust-api/scripts/test-stack.sh`, `apps/rust-api/scripts/cluster-smoke.sh`. They are bash-only; run them under Git Bash or WSL.
- No failing test was changed. `apps/rust-api/tools/check_structure/check-structure.test.mjs` was not run (no tests in this phase); its sandbox writes use `join`, so it should be fine on Windows.
- Environment: Go on this machine is 1.25.5, below the 1.27 of `apps/api/go.mod`. GOTOOLCHAIN=auto handles it; the gates ran.
- Tests needed: none new. RB-3.12 reruns the structure tests on Windows.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): Fix done and committed (328ff612): check-structure, doc-anchors and task renumber now split paths on path.sep; pnpm check:structure passes. pnpm gates:infra is blocked by rust format on plan/rb-3 tip 162f2937, not by this ticket: cargo fmt --all --check flags apps/rust-api/crates/modules/admin/src/app/mod.rs (4 hunks) and admin/src/infra/mod.rs (1 hunk). Fix: run cargo fmt on the plan (admin owner), then rerun gates:infra here. Gate also hit 'No space left on device' once on the shared cargo target (~4.4 GiB free on /System/Volumes/Data).
- 2026-11-08 blocked → done (Nolan): Path separators fixed in check-structure, check-doc-anchors and task renumber; pnpm gates:infra passes on the merged plan tip; four bash-only scripts listed in Notes.
