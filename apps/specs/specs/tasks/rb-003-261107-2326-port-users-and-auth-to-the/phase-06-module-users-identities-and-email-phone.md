---
title: "RB-3.6 Module users: identities and email / phone change"
id: RB-3.6
kind: phase
plan: RB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-6
blocked_by: [RB-3.4, RB-3.5, RB-3.7]
specs: [ACC-20, ACC-45]
created: 2026-11-07
updated: "2026-11-08"
order: 6
started: "2026-11-08"
finished: "2026-11-08"
minutes: 10
---

# RB-3.6 Module users: identities and email / phone change

Plan: [RB-3](./plan)

## Goal

`myIdentities`, `linkAppleIdentity`, `linkFacebookIdentity`, `linkGoogleIdentity`, `unlinkIdentity`, `requestEmailChange`, `confirmEmailChange`, `requestPhoneChange`, `confirmPhoneChange` are served through the auth `Accounts` provider with the Go rules (last identity cannot be unlinked, conflicts, OTP confirmation, phone-changed notice).

## Spec

ACC-20..23, ACC-45..48, ACC-150..160; ENG-567, ENG-583.

## Files owned

- Create: `apps/rust-api/crates/modules/users/src/app/{my_identities,link_identity,unlink_identity,request_email_change,confirm_email_change,request_phone_change,confirm_phone_change}.rs`
- Create: `apps/rust-api/crates/modules/users/src/http/{my_identities,link_apple_identity,link_facebook_identity,link_google_identity,unlink_identity,request_email_change,confirm_email_change,request_phone_change,confirm_phone_change}.rs`
- Modify: `apps/rust-api/crates/app/src/adapters/users_auth.rs` and `apps/rust-api/crates/modules/users/src/app/accounts.rs` (created by RB-3.7; add the identity and OTP methods)

## Go to mirror

- `apps/api/module/users/biz/{my_identities,link_identity,link_facebook_identity,identity_values,request_email_change,confirm_email_change,request_phone_change,confirm_phone_change,contact_change,deps}.go`
- `apps/api/module/users/transport/http/{my_identities,link_apple_identity,link_facebook_identity,link_google_identity,unlink_identity,request_email_change,confirm_email_change,request_phone_change,confirm_phone_change}.go`
- `apps/api/internal/app/adapters_users.go` (Accounts adapter)

## Operations, tables, jobs, events

- Ops: `myIdentities` GET /v1/me/identities, `linkAppleIdentity` POST /v1/me/identities/apple, `linkFacebookIdentity` POST /v1/me/identities/facebook, `linkGoogleIdentity` POST /v1/me/identities/google, `unlinkIdentity` DELETE /v1/me/identities/{id}, `requestEmailChange` POST /v1/me/email-change, `confirmEmailChange` POST /v1/me/email-change/confirm, `requestPhoneChange` POST /v1/me/phone-change, `confirmPhoneChange` POST /v1/me/phone-change/confirm.
- Tables: `identities` (through the auth provider or the users store as Go does), `users` (email, phone).

## Steps

1. Extend the `Accounts` consumer trait in `users/src/app/accounts.rs` (RB-3.7 created it) with only the methods these use cases call (users types); implement them in `adapters/users_auth.rs` over `rb_mod_auth::AccountsProvider`.
2. `pnpm gen rust:operation users <op> …` ×9; use cases one per file; transactions as ENG-586.
3. Errors and codes as Go (identity in use, last identity, OTP invalid / expired).

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The nine operations equal Go in `check:rust-contract`.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Shared one-line edits (RB-3.8 may run beside this phase): `mod` lines in `users/src/{app,http}/mod.rs`, route lines, error variants; list them here.
- Outside *Files owned* (needed so the identities table, owned by auth, is reached only through the provider, ENG-473): auth `app/ports.rs`, `infra/store.rs` (identity queries and the advisory lock `identities:<userId>`), `app/accounts.rs` (provider methods and `is_banned`); `rb_mod_auth_port` `UserIdentity`; users `Cargo.toml` (cache, tokio), `lib.rs`, `app/mod.rs` (cache component, re-exports), `app/ports.rs` + `infra/store.rs` (`email_taken`, `set_email`, `set_phone`, `set_contact_after_unlink`), `app/purge_account.rs` (`schedule_apple_revoke` is `pub(super)`), `domain/{mod,errors}.rs`, `http/schemas.rs`; `rb_kernel_http` `OkOutputBody` (one shared schema, `check:schema-names`; auth re-exports it).
- Adapter: `users_auth.rs` now implements every `Accounts` method over `AccountsProvider`; the RB-3.5 TODOs for `apple_grant_of`, `revoke_apple_grant` and `purge_member` are replaced by the real calls. Ban list: `is_banned` reaches `AuthModeration` (`TODO(RB-7.6)`, no-op until moderation exists).
- Pending changes live in the cache as in Go (`email-change:<id>`, `phone-change:<id>`, 10 minutes, `{challengeId, value}`), so either API confirms what the other requested.
- `check:rust-contract`: the nine operations are equal; the 9 remaining differences are `deleteAccount`, `requestDataExport`/`myDataExport` and `restoreAccount` (the RB-3 fix phase).
- Tests needed (all `#[ignore]` stubs next to the code): unit `contact_change.rs` (email / phone availability: ACCOUNT_BANNED, IDENTITY_IN_USE), `my_identities.rs`, `link_identity.rs` (as is, other member, ban list, Apple grant), `request_email_change.rs`, `request_phone_change.rs`; integration `unlink_identity.rs` (LAST_IDENTITY, users.email / phone follow-up, Apple revoke job), `confirm_email_change.rs`, `confirm_phone_change.rs`; http `http/*.rs` one per operation.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 10m: nine identity and email/phone change operations equal Go; gates pass; see Notes for outside-owned edits and tests needed
