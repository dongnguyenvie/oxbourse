---
title: "RB-7.19 Fix: gates:rust red: storeverify fixtures gitignored and pubsub dead code"
id: RB-7.19
kind: phase
plan: RB-7
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-19
blocked_by: []
fixes: RB-7.15
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 19
started: "2026-11-08"
minutes: 4
finished: "2026-11-08"
---

# RB-7.19 Fix: gates:rust red: storeverify fixtures gitignored and pubsub dead code

Plan: [RB-7](./plan) · found by [RB-7.15](./phase-15-tests-e-safety-and-photos-unit)

## Bug

- Failing test: pnpm gates:rust; cargo test -p rb_infra_storeverify
- Expected: green
- Actual: pnpm gates:rust is red on plan/rb-3 in other crates: (1) rb_infra_storeverify tests (RB-7.14) need fixture files that are gitignored (look for the fixture paths the tests include/read and the .gitignore entry; either commit them if they are test PKI fixtures without secrets or generate them in the test at runtime), (2) a dead-code warning in rb_infra_pubsub under clippy -D warnings. Make pnpm gates:rust and cargo test -p rb_infra_storeverify pass from a clean clone: red

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-7.15.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-7.15 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): Storeverify fixed: the four ignored test keys (tests/fixtures api.p8, leaf.p8, google_sa.pem, google_sa.pub.pem; ignored by *.p8/*.pem) were missing, so the crate did not compile. Regenerated the PKI with tests/fixtures/gen.sh (the keys behind the committed .der.b64 certs were never committed, so the set is regenerated as a whole: the five .der.b64 change) and committed the four keys with a narrow .gitignore exception (throwaway keys, per gen.sh). cargo test -p rb_infra_storeverify: 22 passed. Pubsub: the dead-code warning does not reproduce: clippy --workspace --all-targets -D warnings exits 0, and rb_infra_pubsub is clean with no features and with redis. STILL RED: pnpm gates:rust fails only at check:structure with 19 ENG-582 violations, all in rb_mod_users app layer (sqlx queries in crates/modules/users/src/app/{admin_directory,build_data_export,complete_onboarding,member_metrics,purge_account,restore_account,support_reads,testing,unlink_identity}.rs). That is a users-module layering refactor (SQL behind a port or infra), outside this ticket's Files owned; the coordinator must decide where it goes. Lint, typecheck, format:check and lint:names pass.
- 2026-11-08 blocked → done (Nolan)
