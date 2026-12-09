---
title: "RB-3.11 Tests B: auth flows, users jobs and events"
id: RB-3.11
kind: phase
plan: RB-3
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-11
blocked_by: [RB-3.2, RB-3.3, RB-3.4, RB-3.5, RB-3.6, RB-3.7, RB-3.8, RB-3.9, RB-3.16]
specs: [ACC-1, ACC-30, ACC-60, ENG-588]
created: 2026-11-07
updated: "2026-11-08"
order: 11
started: "2026-11-08"
minutes: 2
rerun: yes
finished: "2026-11-08"
---

# RB-3.11 Tests B: auth flows, users jobs and events

Plan: [RB-3](./plan)

## Goal

The auth flows (OTP sign-up / sign-in, refresh rotation and reuse, revoke, sign out everywhere, OAuth with stub IdPs, consent) and the users jobs and events behave like Go end to end on the Rust app.

## Spec

ACC-1..11, ACC-13..17, ACC-30.., ACC-60..64, ACC-140..145, ACC-150..160; ENG-588, ENG-589.

## Files owned

- Create: `apps/rust-api/crates/app/tests/users_auth_flows.rs`
- Modify: test stubs in `crates/modules/{users,auth}/**`
- Modify: `apps/rust-api/crates/kernel/testkit` (fake IdP JWKS server, fake mail / sms capture: additive)

## Operations, tables, jobs, events

- Jobs: `users.purge-account`, `users.purge-sweep`, `users.revoke-apple-grant`, `users.build-data-export`, `users.export-expiry`.
- Events: `auth.signedUp`, `auth.signedOut`, `auth.signedOutEverywhere`, `users.onboarded`, `users.deleted`, `users.restored`, `users.purged`.

## Steps

1. Flows on the booted app (memory drivers, Postgres): email OTP sign-up (mail captured, code from the fake mailer), phone OTP (sms captured), ratelimit refusals, refresh rotation and reuse detection, revoke one / all, consent required then accepted.
2. OAuth with a local JWKS server and signed test tokens: Google, Apple (with grant exchange stubbed), Facebook limited token; identity link / unlink rules; email and phone change.
3. Jobs: run each handler through `rb_infra_queue` memory driver; purge removes exactly the registry rows; export archive layout equals Go; expiry removes it.
4. Events: each use case writes its `outbox_events` row in the same transaction (rollback leaves none); payload JSON equals the Go payload.

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-3-11-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-3.11 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-3.11`; merge `plan/rb-3` (never rebase) before the final gate.

## Acceptance

- [ ] Every flow, job and topic above has a test or a fix phase.

## Gates

- [ ] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [ ] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [ ] Before done: merge `plan/rb-3` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes

- Done: users_auth_flows.rs on the booted app with a fake S3 (build-data-export READY, zip, download URL, expiry deletes the object), restore + users.restored, identity unlink (LAST_IDENTITY is 409, phone cleared, Apple identity removed) and users.revoke-apple-grant (Apple unconfigured, no-op). Unit tests against a local fake JWKS (auth infra/idp testidp.rs): jwks cache/stale/refetch floor, google/apple/facebook-limited verifier rules, apple client-secret claims, auth domain rules, first_name, go_time_format.
- Deleted as duplicates of users_auth_http.rs: 34 `test ticket: http:` stubs in users and auth src/http/*.rs.
- Fix phase RB-3.16: AuthModule::new hard-codes the IdP endpoints (JWKS URLs, Graph, Apple issuer and token endpoint), so booted OAuth sign-in/link and the verifier facebook_access_token_rules and apple_grant exchange_encrypts stubs cannot run; they stay ignored with that reason.
- Left (87 `test ticket:` stubs, use-case/repo level in modules/users/src/app and modules/auth/src/app): they need a UseCases/Deps harness; the behaviours are covered end to end by the booted-app tests above, but the stubs are not filled one by one. Ticket stays blocked on RB-3.16 and this leftover.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): Disk full on the machine (129Mi free, ENOSPC building aws-sdk-s3), so nothing compiled or ran. Written, not compiled: crates/app/tests/users_auth_flows.rs (email OTP sign-up/sign-in, refresh rotation + reuse, phone OTP, cooldown, sign-out / everywhere + outbox rows; skipped without TEST_DATABASE_URL). Left: compile and run it; OAuth with fake JWKS, identity link/unlink, email/phone change, consent, the 5 users jobs, users events and outbox rollback, the ~149 test-ticket stubs in modules/{users,auth}; testkit fake IdP.
- 2026-11-08 blocked → blocked (Nolan): Disk freed by coordinator; users_auth_flows.rs compiled and passes on Postgres (email OTP sign-up/sign-in, refresh rotation+reuse, phone OTP, ACC-8 cooldown, sign-out / everywhere, outbox rows auth.signedUp/signedOut/signedOutEverywhere). Left: OAuth with fake JWKS (testkit), identity link/unlink, email/phone change, consent, users jobs, users events + outbox rollback, the ~149 test-ticket stubs in modules/{users,auth}. No bugs found so far (no fix phases).
- 2026-11-08 blocked → blocked (Nolan): Added to users_auth_flows.rs: users.onboarded/deleted/purged outbox rows (payload equals Go), delete -> early purge no-op -> overdue purge via users.purge-sweep -> users.purged once, purge idempotent, export request + EXPORT_RATE_LIMITED, users.export-expiry, relay drains outbox. Postgres: no Laradock container running, used Homebrew on 55711. Gaps: app storage is always S3 so users.build-data-export cannot finish in tests (needs a fake S3/MinIO; row stays PENDING, job retries); NOT done: OAuth with fake JWKS, revoke-apple-grant, restore flow event, identity link/unlink, and the ~140 test-ticket stubs in modules/users, auth.
- 2026-11-08 blocked → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): waiting for RB-3.16
- 2026-11-08 blocked → done (Nolan): Part 4: booted Google/Apple/Facebook sign-in and identity link tests on the RB-3.16 IdpEndpoints seam with a local fake IdP (new user, ACC-15 link by verified email, unverified email IDENTITY_IN_USE, ACC-174 Facebook never links, nonce/audience refusals, Facebook access token via Graph, Apple code exchange stored encrypted, link conflicts, unlink revokes the grant at Apple); unit stubs facebook_access_token_rules and exchange_encrypts filled. The ~87 use-case stubs moved to RB-3.17. Not mine and failing on the plan base: rb_mod_appconfig router_operations, and check:rust-contract diffs (admin, campaigns).
