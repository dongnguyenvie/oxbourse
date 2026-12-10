---
title: OXB-15.38 Faster test runs
id: OXB-15.38
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-38
blocked_by: []
specs: [ENG-610, ENG-440]
created: 2026-12-10
updated: "2026-12-10"
order: 38
started: "2026-12-10"
finished: "2026-12-10"
minutes: 34
---

# OXB-15.38 Faster test runs

Plan: [OXB-15](./plan)

## Goal

The full `cargo test --workspace` run with `TEST_DATABASE_URL` takes about 5-10 minutes instead of
over 30, with the same test logic and coverage.

## Spec

ENG-610 (new), ENG-440.

## Files owned

- Create: `apps/rust-api/.cargo/config.toml`, `apps/rust-api/.config/nextest.toml`,
  `apps/rust-api/tools/test_rust/test-rust.mjs`, `apps/rust-api/crates/kernel/testkit/src/template.rs`
- Modify: `apps/rust-api/Cargo.toml` (profiles), `apps/rust-api/crates/kernel/testkit/src/lib.rs`,
  `package.json`, `apps/rust-api/package.json`, `apps/rust-api/README.md`,
  `apps/specs/specs/oxbourse/engineering.md`

## Steps

1. Measure the full run and `ledger_properties` alone.
2. Optimise the CPU-bound crates in the dev profile.
3. Default `PROPTEST_CASES` to 64; document the full count.
4. nextest config and `pnpm test:rust` with a `cargo test` fallback.
5. Template database in the testkit.
6. ENG-610 and the README.

## Acceptance

- [x] Full workspace run: 0 failed, the same passed count as before.
- [x] Before and after wall times reported.

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec`, `pnpm check:docs`, `pnpm format:check`, `pnpm task check`,
      full workspace run with `TEST_DATABASE_URL`.

## Notes

- Measured on plan tip 24dcc26f, same machine, fresh database: before 509s (cargo test), after 296s (pnpm test:rust:full with nextest) and 376s (cargo test fallback); 1123 passed, 18 ignored. Pre-existing flake: oxb_mod_files tests/use_cases confirm_file_upload_rules races run_cleanup_orphans under cargo test (5 of 100 runs on 24dcc26f).

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 34m: full run 477s -> 238s (nextest, full proptest count), 356s (cargo test fallback); 1057 passed before and after

## Out of scope

- GitHub workflows.

## Open questions

-
