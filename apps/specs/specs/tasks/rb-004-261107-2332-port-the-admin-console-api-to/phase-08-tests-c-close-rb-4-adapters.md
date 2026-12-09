---
title: "RB-4.8 Tests C: close RB-4, adapters, boot, success criteria"
id: RB-4.8
kind: phase
plan: RB-4
status: done
area: test
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-8
blocked_by: [RB-4.6, RB-4.7, RB-4.15, RB-4.16, RB-4.17]
specs: [ENG-441, ENG-570]
created: 2026-11-07
updated: "2026-11-08"
order: 8
started: "2026-11-08"
rerun: yes
minutes: 50
finished: "2026-11-08"
---

# RB-4.8 Tests C: close RB-4, adapters, boot, success criteria

Plan: [RB-4](./plan)

## Goal

RB-4 is closed: tests and fix phases merged, no unexplained ignored test, every no-op adapter names a phase not done, staff sign-in works end to end on the booted Rust app, success criteria ticked.

## Spec

ENG-441, ENG-570; plan *Success criteria*.

## Files owned

- Modify: test files only; plan *Success criteria* checkboxes

## Steps

1. `grep -rn 'test ticket:' apps/rust-api/crates/modules/{admin,appconfig}*`: each left has a reason or becomes a fix phase.
2. `grep -rn 'TODO(RB-' apps/rust-api/crates/app/src/adapters`: a TODO naming a done phase becomes a fix phase (including `TODO(RB-4.*)` left by RB-5 modules).
3. Boot `rb_bin_api`, sign in as staff with curl (password + TOTP), call `adminMetrics` and `adminUsers`.
4. Tick the success criteria that hold; list the others with the reason.

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-4-8-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-4.8 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-4.8`; merge `plan/rb-4` (never rebase) before the final gate.

## Acceptance

- [x] Every success criterion is ticked or listed in Notes as open with the reason.

## Gates

- [x] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [x] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [x] `pnpm typecheck:all`, `pnpm gen:check`, `pnpm task check`.
- [ ] Before done: merge `plan/rb-4` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes

- Tests run after merging `origin/plan/rb-3`: `cargo test --workspace --no-fail-fast` with `TEST_DATABASE_URL` on a goose-migrated Postgres: 658 passed, 0 failed, 164 ignored. Admin ignored stubs each name a live test (`admin_http.rs`, `files_support_notifications_flows.rs`). The `test ticket` stubs left in `rb_kernel_http` `guard` (second bind, no validator) are RB-3 scope. The `unimplemented!` in the appconfig unit-test fake repository is covered by the Postgres and HTTP tests of the admin writes.
- Wrong tests fixed here (2 in this branch; the third came in with the merge): `admin_http.rs` `metrics_report_contract_and_refusals` (Go huma reads only the first `metrics` key, so the test uses `metrics=SIGN_UPS,DAU`); `subscriptions/tests/repository.rs` `metrics_best_plan_per_member_and_production_revenue` (currency code from a UUID v7 head collided across runs; now the random tail). `chats/tests/repository.rs` `list_conversations_orders_by_activity_and_pages` was wrong too (open conversations have no `last_message_at`, as Go lists only messaged ones); plan/rb-3 fixed it by sending a real message, so the merge kept the upstream version.
- Adapters: `support_admin.rs` `TODO(RB-4.1)` names a done phase: fix phase **RB-4.16** filed (this ticket is blocked by it). The `TODO(RB-7.x)` markers name phases not done, so they stay.
- Boot: `rb_bin_api` boots (`/readyz` 200). Staff sign-in with password returns the TOTP enrolment challenge, setup returns the secret, confirm with a computed code returns a session with 10 recovery codes. `GET /v1/admin/metrics` and `GET /v1/admin/users` answer 200 with the staff token. Boot warning: `admin: staff validator not bound, guards: the admin validator is already bound` (the RB-7.6 TODO double build, harmless but noisy).
- Environment: the podman test stack's fixed port 55432 was held by another session's Postgres, so the test database ran on a Homebrew Postgres on port 55408 (own data dir, removed after). The API needs `APP_ENCRYPTION_KEY` (TOTP setup 500 without it).
- Success criteria: ticked: RBAC (ADM-4..7), Repositories on goose-migrated Postgres with gates green. Open, with reasons: (1) 22 ops equal to Go: contract check green, but `go_parity` is skipped (no Go API run here); (2) Go-issued session accepted by Rust and back, TOTP and recovery codes on both: not run cross-system; (3) `admin.metrics.daily` / `backfill` Go names and audit-row equality: the job tests pass, but no Go comparison was run.
- Gates: `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`, `pnpm typecheck:all`, `pnpm gen:check`, `pnpm task check` all exit 0. `pnpm task fix` filed RB-4.16.
- Final run (after RB-4.16, `plan/rb-3` merged, `pnpm generate` run; earlier 21 failures were a missing generated mail template set, environment): `cargo test --workspace --no-fail-fast` on a Homebrew Postgres 55484: 661 passed, 0 failed, 164 ignored. Added `SupportAdmin` tests (moderator, admin, unknown role) in `adapters/support_admin.rs`.
- Boot: single (Go and Rust APIs on one DB) and cluster (`rb_bin_api --worker=false` + `rb_bin_worker`, local Redis 56484) both boot, `/readyz` 200, no errors besides the known `admin validator already bound` warning.
- Live `go_parity` (Go `TZ=UTC` PORT 7481, Rust 7482, one JWT pair): users/auth, socket token and `go_and_rust_answer_the_same` pass. `go_and_rust_admin_answer_the_same` fails on one real difference: `/v1/admin/accounts` `totpEnabled` (Go true when `totp_enabled_at` is set, Rust also needs a secret): fix phase **RB-4.17** filed. Two non-admin failures, not RB-4: photos (Go has no S3 credentials here, 500 on the Go side) and `/v1/push-tokens` (Go answers 405 where Rust answers 200 to a method Go does not route; RB-5 scope, not filed).
- Gates exit 0: `gates:rust`, `check:rust-contract` (127 match, 0 not ported), `check:enums`, `check:schema-names`, `format:check`, `gen:check`, `task check`.
- Success criteria still open: (1) waits RB-4.17 for a green admin `go_parity`; (2) and (3) not run across Go and Rust sessions or audit rows. RB-4.8 stays blocked on RB-4.17; rerun `go_and_rust_admin_answer_the_same` after it.

## Log

- 2026-11-08 waiting for RB-4.15 too
- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): waiting for RB-4.16
- 2026-11-08 waiting for RB-4.17 too
- 2026-11-08 blocked → done (Nolan)
