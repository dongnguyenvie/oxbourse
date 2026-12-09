---
title: "OXB-14.29 Test layout: shared fakes, DB tests in tests/, redundant lint allows"
id: OXB-14.29
kind: phase
plan: OXB-14
status: todo
area: test
model: sonnet
brainstorm: no
priority: P2
owner:
branch:
blocked_by: [OXB-14.25, OXB-14.26]
specs: [ENG-440, ENG-442, ENG-443]
created: 2026-12-09
updated: "2026-12-09"
order: 29
---

# OXB-14.29 Test layout: shared fakes, DB tests in tests/, redundant lint allows

Plan: [OXB-14](./plan)

## Goal

Modules use the shared test fakes, DB tests live under `tests/`, and test modules carry no redundant allows.

## Spec

ENG-440, ENG-442, ENG-443; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** five modules define their own `FixedClock` (`apps/rust-api/crates/modules/files/src/app/testing.rs:20`, `apps/rust-api/crates/modules/users/src/app/testing.rs:38`, auth, support, notifications) next to `oxb_kernel_core::FixedClock` (`apps/rust-api/crates/kernel/core/src/clock.rs:26`); queue fakes `RecQueue` / `RecordingQueue` / `OtpQueue` duplicated (ENG-442/443).
- **P2** DB tests inside `src/` read `TEST_DATABASE_URL`: `apps/rust-api/crates/modules/admin/src/app/metrics_tests.rs`, `apps/rust-api/crates/modules/auth/src/app/testing.rs:616`, `apps/rust-api/crates/modules/appconfig/src/infra/store.rs:222` (convention `modules/*/tests/store.rs`).
- **P3** ~50 test modules repeat `#[allow(clippy::unwrap_used, clippy::expect_used)]` that `clippy.toml` already allows (e.g. `apps/rust-api/crates/infra/push/src/lib.rs:53`); `apps/rust-api/crates/infra/realtime/src/lib.rs:177` `double_must_use` allow without the reason its siblings carry.

## Expected

One fake per concept in `oxb_kernel_testkit`; DB tests moved; allows removed or justified.

## Files owned

- Modify: `apps/rust-api/crates/modules/*/src/app/testing.rs`, `apps/rust-api/crates/kernel/testkit/src/**`, the files named above
- Create: `apps/rust-api/crates/modules/{admin,auth,appconfig}/tests/*.rs`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust` and `pnpm gates:web`; the new tests pass
- [ ] `pnpm format:check`
## Notes

## Log
