---
title: "RB-3.3 Module auth core: sessions, consent, member token validator, auth events"
id: RB-3.3
kind: phase
plan: RB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-3
blocked_by: [RB-3.2]
specs: [ACC-25, ACC-30, ACC-90]
created: 2026-11-07
updated: "2026-11-08"
order: 3
started: "2026-11-07"
finished: "2026-11-08"
minutes: 19
---

# RB-3.3 Module auth core: sessions, consent, member token validator, auth events

Plan: [RB-3](./plan)

## Goal

`rb_mod_auth` and `rb_mod_auth_port` exist, the session issuer (access + refresh with the Go token format), `mySessions`, `refreshSession`, `revokeSession`, `signOut`, `signOutEverywhere`, `acceptConsent` are served, the member validator is bound into `Guards`, and `auth.signedUp`, `auth.signedOut`, `auth.signedOutEverywhere` are published like Go.

## Spec

ACC-25..27 (consent), ACC-30.. (sessions), ACC-90..96; ENG-567, ENG-585, ENG-586, ENG-589.

## Files owned

- Create: `apps/rust-api/crates/modules/auth/**`, `apps/rust-api/crates/modules/auth_port/**` (`pnpm gen rust:module auth`; the port crate by the first `pnpm gen rust:event auth …`)
- Create: `apps/rust-api/crates/app/src/modules/auth.rs`
- Create: `apps/rust-api/crates/app/src/adapters/auth_users.rs`, `apps/rust-api/crates/app/src/adapters/auth_appconfig.rs`, `apps/rust-api/crates/app/src/adapters/auth_moderation.rs` (no-op TODO(RB-7.6)), `apps/rust-api/crates/app/src/adapters/auth_subscriptions.rs` (no-op TODO(RB-7.8))

## Go to mirror

- `apps/api/module/auth/model/{session,consent,constants,events,errors}.go`
- `apps/api/module/auth/biz/{session_issuer,start_session,refresh_session,revoke_session,revoke_all_sessions,sign_out,sign_out_everywhere,my_sessions,validate_member_token,member_rules,consents,accept_consent,has_current_consent,restore_token,members,users_reads,subscriptions_reads,deps}.go`
- `apps/api/module/auth/storage/{sessions,consents,store,users_reads,subscriptions_reads}.go`
- `apps/api/module/auth/transport/http/{my_sessions,refresh_session,revoke_session,sign_out,sign_out_everywhere,accept_consent,schemas,routes}.go`
- `apps/api/module/auth/port/*`
- `apps/api/internal/app/adapters_auth.go`

## Operations, tables, jobs, events

- Ops: `mySessions` GET /v1/auth/sessions, `refreshSession` POST /v1/auth/sessions/refresh, `revokeSession` DELETE /v1/auth/sessions/{id}, `signOut` POST /v1/auth/sign-out, `signOutEverywhere` POST /v1/auth/sign-out-everywhere, `acceptConsent` POST /v1/auth/consent.
- Tables: `sessions`, `consents`.
- Events: `auth.signedUp`, `auth.signedOut`, `auth.signedOutEverywhere` (topics + payloads in `auth_port`, Go field names).
- Providers for users (RB-3.6 / RB-3.7 adapt): start session, revoke all sessions, has current consent, redeem restore token.

## Steps

1. `pnpm gen rust:module auth`; `pnpm gen rust:operation` for the six operations; `pnpm gen rust:event auth signedUp|signedOut|signedOutEverywhere`.
2. Session issuer on `deps.tokens` (RS256, Go claims, TTLs from config like Go); refresh token rotation and reuse detection exactly as `refresh_session.go`; device and client meta columns as Go.
3. Member validator (`validate_member_token.go`): token, session row, member status rules (`member_rules.go`), last-active throttle through the users `AuthMember` provider; bind it with `deps.guards.bind_member` in `Module::new`.
4. Consent: legal versions through a consumer trait adapted to `rb_mod_appconfig::LegalProvider` (`adapters/auth_appconfig.rs`), `acceptConsent` and the consent check other modules use.
5. Consumer traits `BanListChecker`, `SanctionAppeals` (moderation) and the subscriptions read as no-op adapters naming RB-7.6 / RB-7.8.
6. Expose the users-facing provider (`AccountsProvider`: start session, revoke all, consent, restore token) for RB-3.6 / RB-3.7.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] A token minted by the Go issuer validates in the Rust validator by reading the code paths (same keys, claims, session lookup); the six operations equal Go in `check:rust-contract`.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

Edits outside the owned files:

- `crates/app/Cargo.toml`: the `rb_mod_auth` dependency (from the generator).
- `crates/app/src/modules/mod.rs`: `mod auth;` and its line (generator), plus
  `pub(crate) use users::consumers as users_consumers;`.
- `crates/app/src/modules/users.rs`: the users consumers factored into
  `pub(crate) fn consumers(deps)`, which `adapters::AuthUsers` reuses.
- `crates/app/src/adapters/mod.rs`: the `mod` and `pub use` lines of the four auth adapters.
- `crates/app/src/adapters/users_auth.rs`: the `TODO(RB-3.3)` is gone. `UsersAuth::new(deps)` now
  holds `rb_mod_auth::consent_provider` (on `AuthAppConfig`) and answers `has`.
- `Cargo.lock`.

Wiring:

- The adapters rebuild their providers from `Deps`. The constructors only wire structs, so this is
  cheap.
- The users module gets the standalone `ConsentProvider`, which has no members and no guards. The
  auth module is therefore built once, and `bind_member` runs only in `AuthModule::new`.
- If RB-3.7 adds the auth `AccountsProvider` to the users consumers, that adapter must be lazy,
  because `AuthUsers` builds a users module.
- `check:structure` classifies an app → `*_port` edge as `other-port`, which the app rule does not
  allow. So `rb_mod_auth` re-exports `port` (`rb_mod_auth_port`) and `AuthMember` for the adapters,
  and `rb_app` does not depend on the port crates.
- `auth_subscriptions.rs` has no code. RB-7.8 adapts `AuthModule::subscriptions_reads()` there.
- `auth_moderation.rs` has no-op stubs marked `TODO(RB-7.6)`:
  - the ban list answers `false`;
  - an appeal answers `UNAVAILABLE`.
- `AuthModule::accounts()` is the provider for RB-3.6 and RB-3.7. It offers:
  - `start_session`
  - `has_current_consent`
  - `revoke_all_sessions`
  - the restore token (issue and redeem)

refreshSession:

- It is rate limited in the handler, with Go's key
  `rl:member.refreshSession:ip:<sha256(ip)>`. The limit is 100 per 10 minutes. A limiter error lets
  the call through (fail open). A refusal answers 429 with `Retry-After`.
- The JSON extractor runs first, so a malformed body answers 422 without counting toward the limit.
  Go counts it.
- `deviceId` (format uuid) is checked by hand, as huma does.

The `OkOutputBody` schema is now declared by auth. If another module declares its own,
`check:schema-names` reports the collision.

### Tests needed

- repo: create_session replaces the same device and revokes the oldest beyond max_sessions
- repo: rotate_session moves the hash once; a second rotation with the old hash changes nothing
- repo: revoke_own_session ignores another member's session; revoke_all_sessions returns the live ids
- repo: has_consent per document and version; shares_device across two members
- integration: acceptConsent writes a TERMS and a PRIVACY row; a stale pair is CONSENT_OUTDATED
- unit: refreshSession with a previous token revokes the session (reuse) and answers SESSION_REVOKED
- unit: refreshSession refuses a revoked, expired or other-device session and a banned member
- integration: publish_signed_out writes one outbox row that rolls back with the transaction
- integration: signOutEverywhere revokes every live session and publishes auth.signedOutEverywhere
- integration: revokeSession answers ok false for another member's session and publishes only on a revoke
- unit: redeem_restore_token answers the member once, then None
- integration: start_session answers SESSION_REVOKED for an unknown member and a payload with needsConsent
- unit: mySessions marks only the caller's session current
- unit: sign_access issues sub, sid, aud member, jti and iat that the Go provider parses
- integration: create_session drops the cached checks of replaced and revoked sessions after commit
- unit: a token minted by the Go issuer validates; a bad token, empty sub or sid is UNAUTHENTICATED
- unit: a revoked or foreign session and a suspended, banned or deleted member end the session
- unit: last active is stamped once per window and the claim is released when the write fails
- integration: signOut revokes the session, drops its cached check and publishes auth.signedOut
- integration: publish_signed_out_everywhere writes one outbox row that rolls back with the transaction
- integration: publish_signed_up writes one outbox row that rolls back with the transaction
- repo: shares_device is true only when both members used one device id
- unit: assert_current answers CONSENT_REQUIRED without a pair and CONSENT_OUTDATED on a stale one
- unit: has caches a yes for 5 minutes under the versions and never caches a no
- router exposes the operations of the module under tag auth
- AuthModule::new binds the member validator into Guards
- http: POST /v1/auth/consent stores the current pair, 403 CONSENT_OUTDATED on a stale one, 422 past 32 characters
- http: POST /v1/auth/sessions/refresh rotates the token, 422 on a bad deviceId, 429 with Retry-After past 100 calls
- http: POST /v1/auth/sign-out-everywhere revokes every session and publishes auth.signedOutEverywhere
- http: DELETE /v1/auth/sessions/{id} revokes an own session (ok true) and answers ok false otherwise
- http: GET /v1/auth/sessions lists live sessions with the caller's marked current
- http: POST /v1/auth/sign-out revokes the caller's session and publishes auth.signedOut
- unit: assert_sign_in_allowed refuses banned, suspended (with until), deleted (with purgeAt) like Go
- unit: to_auth_user hides an @phone.invalid email

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 19m: rb_mod_auth + port: session issuer, 6 operations matching Go, member validator bound, auth events, consent provider wired into users; moderation/subscriptions no-op adapters (RB-7.6/RB-7.8); test stubs listed in Notes
