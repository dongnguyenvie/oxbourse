---
title: "OXB-14.29 Test layout: shared fakes, DB tests in tests/, redundant lint allows"
id: OXB-14.29
kind: phase
plan: OXB-14
status: done
area: test
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-29
blocked_by: [OXB-14.25, OXB-14.26, OXB-14.47]
specs: [ENG-440, ENG-442, ENG-443]
created: 2026-12-09
updated: "2026-12-10"
order: 29
started: "2026-12-10"
minutes: 24
rerun: yes
finished: "2026-12-10"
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

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`; the moved tests pass (`pnpm gates:web` not run: no web or contract change)
- [x] `pnpm format:check`
## Notes

- The one clock fake is `oxb_kernel_core::FixedClock` (re-exported by the testkit), the one queue fake `oxb_kernel_testkit::RecordingQueue`.
- The auth harness is `modules/auth/tests/harness`, compiled by the unit tests too (`app::testing`); a few auth items became `pub` for `tests/use_cases.rs`.
- clippy.toml's in-tests allowances need a plain `#[cfg(test)]`, so `cfg(all(test, ..))` was split in `infra/push` and `infra/feeds`.
- Not in the findings, still DB tests in `src/`: the harnesses of `files`, `notifications`, `support`, `users` (and `infra/audit`).
- Failing on the base too (d67347d1): `oxb_app` `copytrading_flows` / `copytrading_http` / `copytrading_latency` insert the dropped `futures_markets.max_leverage`; 3 upload tests of `files_support_notifications_flows` get 401.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 24m: one clock and queue fake in the testkit; admin, auth, appconfig DB tests in tests/; redundant allows removed
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-14.47
- 2026-12-10 blocked → done (Dong Nguyen): remaining DB tests moved by OXB-14.47
