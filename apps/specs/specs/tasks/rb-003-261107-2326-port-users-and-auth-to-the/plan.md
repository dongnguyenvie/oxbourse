---
title: RB-3 Port users and auth to the Rust API
id: RB-3
kind: plan
priority: P1
owner:
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
mode: coordinated
planBranch: plan/rb-3
created: 2026-11-07
order: 3
updated: "2026-11-07"
---

# RB-3 Port users and auth to the Rust API

## Overview

Port the member identity core of the Go API to `apps/rust-api`: the `users` module (account, onboarding,
locale, member directory, identities, contact change, deletion, restore, purge, data export) and the
`auth` module (sessions, email and phone OTP, Google / Apple / Facebook sign-in, consent, the member
token check). Every later port plan (RB-4 admin, RB-5 files/support/notifications, RB-6 realtime,
RB-7 demo modules) needs the member guard and the users and auth providers built here.

## Spec

- Business rules: `apps/specs/specs/boilerplate/accounts.md`: Email OTP (ACC-1..11), Google and Apple
  (ACC-13..17), Facebook (ACC-170..178), Identities (ACC-20..23), Consent (ACC-25..27), Sessions
  (ACC-30..), Onboarding (ACC-180..183), Member directory (ACC-190..195), Recovery and change email
  (ACC-45..48), Delete account (ACC-60..64), Ban list (ACC-70..74), Phone sign-in (ACC-150..160), API
  contracts (ACC-90..96 auth, ACC-100..108 users), Data export (ACC-140..145), Error codes.
- Engineering: Rust API rules ENG-580..599 (layout, ports, errors, transactions, jobs, events, contract
  ENG-592, schema ENG-593), upward reads ENG-567, no-op adapters ENG-570, user data registry ENG-129,
  REST contract ENG-51 / ENG-58..66, tests last ENG-441.
- No spec phase: the Go behaviour is specified. A gap a worker finds is written into the spec in the
  same commit (ENG-531) and listed in the phase Notes.

## Design

**Crates** (`pnpm gen rust:module users`, `pnpm gen rust:module auth`; layout of ENG-582):

```
apps/rust-api/crates/
  kernel/http/src/guard.rs     MemberAuth / AdminAuth extractors, Guards (validators bound late), security schemes
  modules/users/               rb_mod_users        domain / app / infra / http
  modules/users_port/          rb_mod_users_port   DTOs others read (AuthMember, SupportMember, ChatsMember, ...),
                                                    topics users.deleted|purged|restored|onboarded + payloads
  modules/auth/                rb_mod_auth         domain / app (session issuer, OTP, idp verifiers) / infra / http
  modules/auth_port/           rb_mod_auth_port    DTOs (VerifiedIdentity, OtpChallenge, AuthPayload, DeviceInput,
                                                    ClientMeta, BanListQuery, AppealOffer), topics auth.signedUp|
                                                    signedOut|signedOutEverywhere + payloads
  app/src/modules/{users,auth}.rs, app/src/adapters/{auth_users,users_auth,...}.rs
```

**Guards.** Go binds a `MemberValidator` (auth) and an `AdminValidator` (admin) into
`middleware.Guards` after the modules are built (`apps/api/middleware/auth.go`). Rust: `rb_kernel_http::guard`
holds `Guards` (two `OnceLock<Arc<dyn …Validator>>`, one instance in `Deps`, no global), axum extractors
`MemberAuth` and `AdminAuth` that read the bearer token and call the bound validator (a missing validator is
401 like Go before binding), and the OpenAPI security schemes with the Go names. RB-3.1 builds both so RB-4
(admin) and RB-5 (admin ops of support / notifications) only bind or use them.

**Ports used.** auth ← users (`AuthMember` find / create / set name / touch last active: ENG-567 upward read);
users ← auth (`Accounts`: verify Google / Apple / Facebook, OTP request / verify, start session, revoke all
sessions, restore token, consent, Apple grant); users ← photos (first photo URLs, RB-7.3), safety (blocked
ids, RB-7.2), moderation (ban list, RB-7.6), each module's exporter (data export, RB-7.x and RB-5.x); auth ←
moderation (ban list, sanction appeals, RB-7.6), subscriptions reads (RB-7.8), appconfig legal versions
(`LegalProvider`, on master). Providers not ported yet are no-op adapters naming the phase that replaces them
(ENG-570).

**Tables written** (goose owns them, ENG-593): users: `users`, `identities` (shared with auth through the
port), `data_exports`; auth: `sessions`, `consents`, `identities`. Registry `apps/api/module/users/registry.go`
stays the source of the user-data list until RB-2.

**Wire parity.** Tokens and hashes are Go-compatible already (`rb_infra_security`: RS256 JWT with the Go
claims, argon2 parameters, AES-GCM cipher): a session issued by Go validates in Rust and back; OTP codes,
refresh tokens and restore tokens are stored with the Go hashing; problem codes are the Go ones
(`packages/core` ErrorCode, `check:enums`). Job names and payloads equal Go (`users.purge-account`,
`users.purge-sweep` hourly, `users.revoke-apple-grant`, `users.build-data-export`, `users.export-expiry`
hourly), so a job enqueued by either API runs on either worker.

**Alternatives considered for the guard:** (a) a tower layer per router with the validator injected at
build time: needs auth built before every module, breaks the module order; (b) extractors over late-bound
validators (chosen: same as Go, module order free, compile-time typed principal).

## Sizing

| Unit | Go size | Ops | Tables | Jobs / events | Phase |
|---|---|---|---|---|---|
| Member / admin guards in kernel http | ~150 lines (middleware/auth.go) | — | — | — | RB-3.1 |
| users core: me, onboarding, locale, directory, AuthMember provider | ~1.4k | 6 (me, updateOnboarding, completeOnboarding, updateLocale, members, member) | users | users.onboarded | RB-3.2 |
| auth sessions, consent, member token check | ~1.6k | 6 (mySessions, refreshSession, revokeSession, signOut, signOutEverywhere, acceptConsent) | sessions, consents | auth.signedUp, signedOut, signedOutEverywhere | RB-3.3 |
| auth email + phone OTP | ~1.1k | 5 (requestEmailOtp, verifyEmailOtp, phoneCountries, requestPhoneOtp, verifyPhoneOtp) | sessions, identities | — | RB-3.4 |
| auth OAuth (idp verifiers, Apple grants) | ~1.2k | 3 (signInWithGoogle, signInWithApple, signInWithFacebook) | identities | — | RB-3.5 |
| users identities + email / phone change | ~1k | 8 (myIdentities, link{Apple,Facebook,Google}Identity, unlinkIdentity, request/confirm EmailChange, request/confirm PhoneChange) | identities, users | — | RB-3.6 |
| users lifecycle: delete, restore, purge | ~0.9k | 2 (deleteAccount, restoreAccount) | users (+ fan-out) | users.purge-account, purge-sweep, revoke-apple-grant; users.deleted, purged, restored | RB-3.7 |
| users data export | ~0.8k | 3 (requestDataExport, myDataExport, downloadDataExport) | data_exports | users.build-data-export, export-expiry | RB-3.8 |
| users read providers for later modules | ~0.5k | — | users | — | RB-3.9 |
| Tests A / B / C | — | 34 ops | 5 tables | 5 jobs, 7 topics | RB-3.10..12 |

Waves: RB-3.1 → RB-3.2 → RB-3.3, RB-3.9 → RB-3.4, RB-3.5, RB-3.7 → RB-3.6, RB-3.8 → RB-3.10, RB-3.11 → RB-3.12.
The `accounts.rs` consumer trait in users is created by RB-3.7 and extended by RB-3.6.

## Decisions

- 2026-11-07 (owner brief): one plan for users + auth, users and auth in separate phases, users first; mode
  coordinated on `plan/rb-3`; RB-4, RB-5, RB-6 start after RB-3.12, RB-7 after RB-3.12 and RB-5.8.
- 2026-11-07: the brief named register / login / password reset / email verification; the Go API (the
  contract source, ENG-592) has no passwords for members: sign-in is email OTP, phone OTP and Google /
  Apple / Facebook, and email verification is the OTP itself. RB-3 ports what Go serves; staff passwords
  and TOTP are RB-4.1.
- 2026-11-07: device (push) tokens are the notifications module in Go (`registerPushToken`,
  `unregisterPushToken`, table `push_tokens`): RB-5.3, not auth.
- 2026-11-07: `MemberAuth` and `AdminAuth` extractors with late-bound validators live in `rb_kernel_http`
  (RB-3.1); auth binds the member validator (RB-3.3), admin the staff one (RB-4.1).
- 2026-11-07: adapters across plans: a consumer phase writes the real adapter when the provider is on its
  base, else a no-op with `// TODO(<provider phase>)`; a provider phase replaces every `TODO(<own id>)`
  it finds; each plan's close phase greps `TODO(RB-` and replaces (or opens a fix phase for) every no-op
  whose provider is merged. The phase ids named here: photos RB-7.3, safety RB-7.2, moderation RB-7.6,
  subscriptions RB-7.8, chats RB-7.4, files RB-5.1, notifications RB-5.3, admin RB-4.1 / RB-4.2.
- 2026-11-07: parallel phases of one module (RB-3.4 / RB-3.5 on auth; RB-3.6 / RB-3.8 on users) add their
  own files and one line each in the module's `app/mod.rs`, `http/mod.rs` (routes) and
  `domain/errors.rs`; the coordinator merges those lines.
- 2026-11-07: test phases come after every implementation phase of the plan; three per plan: A
  (contract parity with Go + repositories on Postgres), B (flows, jobs, events), C (close: stubs, success
  criteria, adapters, boot). RB-2.1 / RB-2.2 wait on the C phase.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [RB-3.1](./phase-01-kernel-http-member-and-admin-guards) | Kernel http: member and admin guards with late-bound validators | rust | opus | no | — |
| [RB-3.2](./phase-02-module-users-core-account-onboarding-locale) | Module users core: account, onboarding, locale, directory, AuthMember provider | rust | sonnet | no | RB-3.1 |
| [RB-3.3](./phase-03-module-auth-core-sessions-consent-member) | Module auth core: sessions, consent, member token validator, auth events | rust | opus | no | RB-3.2 |
| [RB-3.4](./phase-04-module-auth-email-otp-and-phone) | Module auth: email OTP and phone OTP sign-in | rust | opus | no | RB-3.3 |
| [RB-3.5](./phase-05-module-auth-google-apple-and-facebook) | Module auth: Google, Apple and Facebook sign-in, identity verifiers, Apple grants | rust | opus | no | RB-3.3 |
| [RB-3.6](./phase-06-module-users-identities-and-email-phone) | Module users: identities and email / phone change | rust | sonnet | no | RB-3.4, RB-3.5, RB-3.7 |
| [RB-3.7](./phase-07-module-users-lifecycle-delete-restore-purge) | Module users lifecycle: delete, restore, purge jobs and users events | rust | sonnet | no | RB-3.3 |
| [RB-3.8](./phase-08-module-users-data-export-jobs-and) | Module users: data export jobs and operations | rust | sonnet | no | RB-3.7 |
| [RB-3.9](./phase-09-module-users-read-providers-for-later) | Module users: read providers for later modules (users_port DTOs) | rust | haiku | no | RB-3.2 |
| [RB-3.10](./phase-10-tests-a-users-and-auth-contract) | Tests A: users and auth contract parity with Go, repositories on Postgres | test | sonnet | no | RB-3.2, RB-3.3, RB-3.4, RB-3.5, RB-3.6, RB-3.7, RB-3.8, RB-3.9, RB-3.13, RB-3.14 |
| [RB-3.11](./phase-11-tests-b-auth-flows-users-jobs) | Tests B: auth flows, users jobs and events | test | sonnet | no | RB-3.2, RB-3.3, RB-3.4, RB-3.5, RB-3.6, RB-3.7, RB-3.8, RB-3.9, RB-3.16 |
| [RB-3.12](./phase-12-tests-c-close-rb-3-adapters) | Tests C: close RB-3, adapters, boot, success criteria | test | sonnet | no | RB-3.10, RB-3.11, RB-3.15, RB-3.16, RB-3.18, RB-3.19, RB-3.20 |
| [RB-3.13](./phase-13-fix-users-contract-diffs-vs-go) | Fix: Users contract diffs vs Go (deleteAccount, restoreAccount, data export) | rust | sonnet | no | — |
| [RB-3.14](./phase-14-fix-throwaway-jwt-pair-outside-production) | Fix: throwaway JWT pair outside production | rust | haiku | no | — |
| [RB-3.15](./phase-15-fix-check-structure-and-rust-gate) | Fix: check_structure and rust gate scripts fail on Windows path separators | infra | haiku | no | — |
| [RB-3.16](./phase-16-fix-idp-injection-seam-for-oauth) | Fix: IdP injection seam for OAuth tests | rust | haiku | no | — |
| [RB-3.17](./phase-17-tests-d-usecases-harness-and-the) | Tests D: UseCases harness and the remaining users and auth unit stubs | test | sonnet | no | RB-3.16 |
| [RB-3.18](./phase-18-fix-accounts-provider-helper-in-rb) | Fix: accounts_provider helper in rb_mod_auth removes the double auth build | rust | sonnet | no | — |
| [RB-3.19](./phase-19-fix-users-member-metrics-provider-for) | Fix: Users member-metrics provider for admin metrics | rust | sonnet | no | — |
| [RB-3.20](./phase-20-fix-smtp-mailer-plaintext-opportunistic-when) | Fix: SMTP mailer: plaintext/opportunistic when SMTP_SECURE=false | rust | sonnet | no | — |
| [RB-3.21](./phase-21-tests-e-users-module-usecases-harness) | Tests E: users module UseCases harness and the remaining users unit stubs | test | sonnet | no | RB-3.16 |
| [RB-3.22](./phase-22-tests-f-users-stubs-that-need) | Tests F: users stubs that need Postgres (transactional use cases, outbox publishers, restore/purge/confirm/delete/unlink, data export job, repository reads) | test | sonnet | no | RB-3.21, RB-3.23 |
| [RB-3.23](./phase-23-fix-check-structure-sqlx-in-users) | Fix: check:structure: sqlx in users app layer (ENG-582) | rust | sonnet | no | — |
<!-- phases:end -->

## Success criteria

- [x] The 34 operations of tags `users` and `auth` are served by `rb_bin_api` and equal Go (RB-3.12: `check:rust-contract` lists 6 differences, all admin metrics / AdminUser / UserListItem / AuditEntry schemas = RB-4.x, none on users, auth or realtime):
      `pnpm check:rust-contract` counts them served with no difference; `go_parity` answers the same on
      the same data (ACC-90..96, ACC-100..108, ENG-592).
- [ ] A session issued by the Go API is accepted by the Rust API and back (shared keys, ENG-592). (RB-3.12: open, no Go process was run in the test stack.)
- [x] The member guard refuses a missing, expired, revoked or banned-member token with the Go codes.
- [x] The five users jobs run on the Rust worker with the Go names and schedules; the seven topics are
      published to `outbox_events` in the use case's transaction (ENG-588, ENG-589).
- [ ] Repositories pass on a goose-migrated Postgres (ENG-593); `pnpm gates:rust`, `pnpm typecheck:all`
      green. (RB-3.12: repositories pass and `gates:rust` is green; `typecheck:all` stops at `check:rust-contract` on the RB-4 admin differences, its other steps pass; open until RB-4 lands.)

## Out of scope

- Admin operations of users (`adminUsers`, `adminUser`): RB-4.4. Push tokens: RB-5.3. The realtime socket
  closing on sign-out: RB-6.1 (listener of the auth topics).
- Switching clients to the Rust contract, sqlx migrations, deleting Go: RB-2.

## Open questions

- None at dispatch.
