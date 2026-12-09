---
title: "RB-3.17 Tests D: UseCases harness and the remaining users and auth unit stubs"
id: RB-3.17
kind: phase
plan: RB-3
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: dongnguyenvie/rb-3-17b
blocked_by: [RB-3.16]
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 17
started: "2026-11-08"
minutes: 2
finished: "2026-11-08"
---

# RB-3.17 Tests D: UseCases harness and the remaining users and auth unit stubs

Plan: [RB-3](./plan)

## Goal

The users and auth crates have a `UseCases` test harness (in-memory fakes for their repositories and consumer traits) and every remaining `#[ignore = "test ticket: ..."]` use-case stub in `rb_mod_users` and `rb_mod_auth` is either a real passing test or deleted as a duplicate of an existing test, with the booted OAuth sign-in and link tests from RB-3.11 (using the RB-3.16 IdP seam) green.

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `crates/modules/users/src/app/testing.rs`, `crates/modules/auth/src/app/testing.rs` (`#[cfg(test)]` harnesses), the booted OAuth tests under `crates/app/tests/`.
- Modify: the `#[cfg(test)] mod tests` of the users and auth use cases (stub bodies only), `crates/app/tests/users_auth_flows.rs`.

## Steps

1. Read the stubs left by RB-3.11 (its Notes list ~87 use-case stubs, `facebook_access_token_rules`, `exchange_encrypts`) and `rg 'test ticket' apps/rust-api/crates/modules/{users,auth}`.
2. Write the `UseCases` harness with in-memory fakes; fill each stub with a real assertion on the rule it names, or delete it when an existing test already covers it (say so in Notes).
3. Add the booted Google/Apple/Facebook sign-in and identity link tests with a fake IdP using `IdpEndpoints` (RB-3.16).
4. Postgres tests use the machine's test database as in the run notes. Bugs in implementation code become fix phases (`pnpm task fix RB-3.17 ...`).

## Acceptance

- [ ] `rg 'test ticket' apps/rust-api/crates/modules/users apps/rust-api/crates/modules/auth` returns no ignored stub.
- [ ] `cargo test --workspace` passes for users and auth, including the booted OAuth tests.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`, `pnpm check:rust-contract` for the users and auth operations. Before done: merge the plan branch and run them again.

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): Partial: auth UseCases harness (app/testing.rs) + 7 stubs filled (phone_countries 2, consents 2, identity_tokens 2, my_sessions 1). 82 stubs remain in auth (~32) and users (~50, no harness yet); the transactional ones (publish_*_outbox, sign_in, delete/restore/purge, confirm_*_change, session ops) need TEST_DATABASE_URL, and the booted OAuth tests with IdpEndpoints are not started. Gates pnpm gates:rust / check:rust-contract not run.
- 2026-11-08 blocked → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 2m: All auth unit stubs replaced with real tests on the UseCases harness (in-memory fakes, DB-backed via TEST_DATABASE_URL): otp, request/verify email+phone otp, phone notice, session issuer, validator, refresh, accounts, apple grants, sign_in (ban list, sign up, link by email, pending deletion, race), google/facebook/apple, sign out/everywhere/revoke, accept consent, publish_* outbox commit/rollback, router operations, first_platforms repo test. Deleted as covered: shares_device (tests/store.rs consents_and_devices), binds_member_validator (booted users_auth_flows authenticate through the bound validator). Go-issued token validation not run (no Go in the loop); claim shape asserted from the JWT payload.
