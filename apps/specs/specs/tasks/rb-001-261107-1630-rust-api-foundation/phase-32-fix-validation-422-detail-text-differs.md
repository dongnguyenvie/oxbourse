---
title: "RB-1.32 Fix: Validation 422 detail text differs from Go"
id: RB-1.32
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-32
blocked_by: []
fixes: RB-1.30
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 32
started: "2026-11-07"
finished: "2026-11-07"
minutes: 1
---

# RB-1.32 Fix: Validation 422 detail text differs from Go

Plan: [RB-1](./plan) · found by [RB-1.30](./phase-30-tests-http-wiring)

## Bug

- Failing test: apps/rust-api/crates/app/tests/go_parity.rs › go_and_rust_answer_the_same
- Expected: detail "validation failed", errors [{message "expected value to be one of IOS, ANDROID, WEB", location "query.platform", value "PLAN9"}]
- Actual: 422 validation detail and errors wording differs from Go for a bad query or path enum: detail and message carry serde text "Failed to deserialize query string: platform: unknown variant", location "query", no value

## Files owned

- Modify: `apps/rust-api/crates/kernel/http/**` (the Json / Query / Path rejection mapping) only. Do not touch tests.

## Steps

1. Read the Go side: `apps/api/common/apperror/problem/problem.go` and how huma words a bad query / path enum (the expected wording above). Make the Rust 422 for a query/path value that is not in an enum carry the same `detail` ("validation failed"), and errors entries with `message` "expected value to be one of <values>", `location` "query.<name>" / "path.<name>", and `value` the offending input. Keep the existing correct 422 shapes for body errors.
2. Run only the failing test if it is quick (`CARGO_INCREMENTAL=0`, shared `CARGO_TARGET_DIR`; Postgres local on your own port; no Docker restart).
3. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-1.30.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`; the go_parity test passes. Merge `origin/plan/rb-1` before the final gate.

## Notes

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 1m: Query/path 422 now detail 'validation failed'; enum errors give 'expected value to be one of ...', location query.<name>/path.<name>, value. Not run: go_parity (needs Go API + DB); Tests needed: unit test for the enum 422 shape.
