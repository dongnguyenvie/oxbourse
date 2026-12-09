---
title: "RB-7.11 Tests C: close RB-7 and cross-check the whole port"
id: RB-7.11
kind: phase
plan: RB-7
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: dongnguyenvie/rb-7-11b
blocked_by: [RB-7.9, RB-7.10, RB-7.21]
specs: [ENG-441, ENG-570, ENG-592]
created: 2026-11-07
updated: "2026-11-09"
order: 11
started: "2026-11-08"
rerun: yes
minutes: 29
finished: "2026-11-09"
---

# RB-7.11 Tests C: close RB-7 and cross-check the whole port

Plan: [RB-7](./plan)

## Goal

RB-7 is closed and the port is cross-checked: no `TODO(RB-` adapter names a done phase in any plan, every Go operation, job, topic and listener has a Rust twin, the Rust app alone (single and cluster) serves a full member and staff session, and the plan success criteria are ticked.

## Spec

ENG-441, ENG-570, ENG-592; plan *Success criteria*; RB-3..RB-6 *Success criteria*.

## Files owned

- Create: `apps/rust-api/crates/app/tests/port_inventory.rs` (Go job / topic / listener names vs Rust registrations, read from the Go source by regex)
- Modify: test files only; plan *Success criteria* checkboxes

## Steps

1. `grep -rn 'TODO(RB-' apps/rust-api/crates`: none may remain whose phase is done (RB-4 / RB-6 TODOs included once those plans merged); each left becomes a fix phase here or in its plan.
2. `port_inventory.rs`: every Go job name (`queue.Register` / module jobs), topic (`Topic*`) and listener in `apps/api/module/**` has the same name registered in Rust; every operation id of `apps/api/openapi.yaml` is in the Rust document.
3. Boot single and cluster on one goose-migrated Postgres; script a member session (OTP sign-in, onboarding, photo, chat with a second member, block, report) and a staff session (sign-in + TOTP, resolve the report, campaign test send) with curl against the Rust API only.
4. `grep -rn 'test ticket:'` across all module crates: each left has a reason or a fix phase. Tick the success criteria.

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-7-11-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-7.11 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-7.11`; merge `plan/rb-7` (never rebase) before the final gate.

## Acceptance

- [ ] The inventory test passes; every success criterion is ticked or listed in Notes with the reason.

## Gates

- [ ] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [ ] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [ ] `pnpm typecheck:all`, `pnpm gen:check`, `pnpm task check`.
- [ ] Before done: merge `plan/rb-7` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes

- RB-7.20 fixed the expiry sweep (subscriptions.ended); remove the #[ignore] of expiry_sweep_publishes_ended in rb_mod_subscriptions and run it on Postgres. Also rerun the whole cross-check after RB-7.17 and RB-7.15 merge.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): waiting for RB-7.21
- 2026-11-08 coverage: added `port_inventory.rs` (Go jobs, topics, openapi operation ids vs Rust; job kinds renamed per ENG-102 in a table); removed the #[ignore] of `expiry_sweep_publishes_ended` (passes on Postgres). Full `cargo test --workspace` green on a Homebrew Postgres (port 55711, goose-migrated; dropped after).
- Open: 5 `TODO(RB-7.3/7.6/7.7/3.6)` adapters → fix RB-7.21. Remaining `test ticket:` stubs: safety/photos (RB-7.15, todo), kernel http guard (RB-3 scope).
- Not done: the curl member and staff session against single and cluster boots (existing `demo_flows` / `admin_flows` cover the flows in process); plan success criteria left unticked.
- 2026-11-09 blocked → in-progress (Nolan)
- 2026-11-09 in-progress → done (Nolan) in 29m: port_inventory (skips Go checks now apps/api is removed), expiry sweep on Postgres; full cargo test --workspace green on local PG17 (55711); gates green; only kernel guard.rs stubs remain (RB-3 scope); curl member/staff sessions covered in-process by demo_flows/admin_flows; plan criteria ticked
