---
title: "RB-3.4 Module auth: email OTP and phone OTP sign-in"
id: RB-3.4
kind: phase
plan: RB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-4
blocked_by: [RB-3.3]
specs: [ACC-1, ACC-150]
created: 2026-11-07
updated: "2026-11-08"
order: 4
started: "2026-11-08"
finished: "2026-11-08"
minutes: 16
---

# RB-3.4 Module auth: email OTP and phone OTP sign-in

Plan: [RB-3](./plan)

## Goal

`requestEmailOtp`, `verifyEmailOtp`, `phoneCountries`, `requestPhoneOtp`, `verifyPhoneOtp` are served with the Go OTP rules (code hash, attempts, expiry, rate limits, sign-up on first verify, ban-list check), mail through `deps.mail` and SMS through `deps.sms`, and the OTP provider methods users needs for contact change.

## Spec

ACC-1..11 (email OTP), ACC-70..74 (ban list on sign-in), ACC-150..160 (phone sign-in); ENG-568 if a URL is fetched; ENG-587.

## Files owned

- Create: `apps/rust-api/crates/modules/auth/src/app/{otp,sign_in,request_email_otp,verify_email_otp,phone_countries,request_phone_otp,verify_phone_otp,send_phone_changed_notice}.rs`
- Create: `apps/rust-api/crates/modules/auth/src/http/{request_email_otp,verify_email_otp,phone_countries,request_phone_otp,verify_phone_otp}.rs`

## Go to mirror

- `apps/api/module/auth/biz/{otp,request_email_otp,verify_email_otp,request_phone_otp,verify_phone_otp,phone_countries,sign_in,send_phone_changed_notice}.go`
- `apps/api/module/auth/transport/http/{request_email_otp,verify_email_otp,phone_countries,request_phone_otp,verify_phone_otp}.go`
- `apps/api/component/ratelimit` keys used by OTP
- mail templates the OTP sends (`packages/email`, exported for Rust by `pnpm --filter @repo/email export:rust`)

## Operations, tables, jobs, events

- Ops: `requestEmailOtp` POST /v1/auth/email-otp, `verifyEmailOtp` POST /v1/auth/email-otp/verify, `phoneCountries` GET /v1/auth/phone-countries, `requestPhoneOtp` POST /v1/auth/phone-otp, `verifyPhoneOtp` POST /v1/auth/phone-otp/verify.
- Tables: OTP challenge storage as Go (cache or table: read `otp.go`), `identities`, `sessions`; sign-up creates the `users` row through the `AuthMember` provider and publishes `auth.signedUp`.

## Steps

1. Read `otp.go` and `sign_in.go`: challenge id, code length, hashing (`deps.hasher`, Go parameters), attempts, TTL, resend rules, ratelimit keys and windows; port them one-to-one.
2. `pnpm gen rust:operation auth <op> …` for the five operations; use cases one per file; shared `sign_in.rs` (find-or-create member, ban list, appeal offer, start session).
3. Phone parsing and the country list as Go (same data source; a crate only if Go uses a library, e.g. libphonenumber → the widely used Rust port, pinned, reason in Notes).
4. Expose `request_email_otp`, `verify_email_otp`, `request_phone_otp`, `verify_phone_otp`, `send_phone_changed_notice` on the `AccountsProvider` for RB-3.6.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The five operations equal Go in `check:rust-contract`; ratelimit keys and mail template ids equal the Go ones (listed in Notes).

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Shared one-line edits (RB-3.5 runs beside this phase): `mod` lines in `auth/src/{app,http}/mod.rs`, route lines, error variants in `auth/src/domain/errors.rs`; list them here, the coordinator merges both sides.
- Shared lines with RB-3.5 written here: 8 `mod` lines in `auth/src/app/mod.rs`, 5 `mod` lines and 5 route lines in `auth/src/http/mod.rs` (generator); error functions in `auth/src/domain/errors.rs`: `invalid_email`, `invalid_phone`, `phone_country_not_allowed`, `otp_expired`, `otp_invalid`, `otp_locked`, `otp_cooldown`, `otp_rate_limited`, `invalid_id_token`, `identity_in_use`, `account_banned`, `account_pending_deletion`.
- Edits outside *Files owned*:
  - `apps/rust-api/Cargo.toml` + `Cargo.lock`: `phonenumber = "=0.3.10"` (`default-features = false`) in `[workspace.dependencies]`. Reason: Go parses phones with `nyaruka/phonenumbers` (a libphonenumber port); `phonenumber` is the widely used Rust libphonenumber port, stable, so region, validity and E.164 match Go.
  - `auth/Cargo.toml`: deps `rb_infra_mailer`, `rb_infra_sms`, `rb_infra_observability`, `phonenumber`.
  - `auth_port/src/lib.rs`: `OtpChallenge`, `ParsedPhone`; `AccountsProvider` gains `request_email_otp`, `verify_email_otp`, `parse_phone`, `request_phone_otp`, `verify_phone_otp`, `send_phone_changed_notice` (for RB-3.6), implemented in `auth/src/app/accounts.rs`.
  - `auth/src/domain/mod.rs`: `Identity`, `phone_user_email`, `canonical_email`.
  - `auth/src/app/ports.rs` + `auth/src/infra/store.rs`: identity queries (`find_identity`, `find_identity_by_verified_email`, `create_identity`, ban-list lookup); `Members` port gains `create` and `set_name`.
  - `auth/src/app/mod.rs`: `Settings.otp_secret`, `Settings.allowed_countries`; mail, sms and analytics components on `Deps`.
  - `auth/src/http/schemas.rs`: shared wire types `OtpLocale`, `OtpChallenge`, `DeviceInput`, `DevicePlatformInput`, `ConsentInput`, `VerifyOtpInput`, `RequestOtpOutputBody` and helpers `rate_limited`, `check_max`, `check_uuid`.
  - `auth/src/lib.rs`: wiring and `pub use rb_mod_users_port::{AuthMember, CreateAuthMemberError}`.
  - `crates/app/src/adapters/auth_users.rs`: `Members::create` / `set_name` delegate to the users `AuthMembersProvider`.
- Keys and templates equal to Go: public limit `rl:member.<operationId>:ip:<sha256(ip)>` 10 per 10 min, fail open, 429 + Retry-After (all OTP ops except `phoneCountries`); OTP caps `otp-ip:` 30/h, `otp-email:` 10/day and the six `sms-*` caps with the `sms_spike` alert at half; cache keys `otp:ch:`, `otp:att:`, `otp:burn:`, `otp:active:`, `otp:cd:`, `otp:cdat:`; TTL 10 min, 5 attempts, 60 s cooldown, 6-digit code, hash HMAC-SHA256(`OTP_SECRET`, challengeId+code). Mail template `otp-code` (data `code`, `expiresInMinutes`, `locale`); SMS bodies EN/VI as Go.
- After merging `plan/rb-3` (RB-3.7): `check:schema-names` found `DeviceInput` declared twice (auth `http/schemas.rs` and users `http/restore_account.rs`). One-line edit outside *Files owned*: `#[schema(as = RestoreDeviceInput)]` on the users struct, so auth keeps the Go name. `check:rust-contract` (on a freshly generated `apps/rust-api/openapi.yaml`) shows the five operations of this phase equal to Go; its 8 remaining differences are the users `deleteAccount` / `restoreAccount` schemas from RB-3.7 (`AccountDeletionBody` vs `AccountDeletion`, nullable `reason`, `RestoredSession` vs `AuthPayload`, `RestoreDeviceInput` vs `DeviceInput`). Suggested fix (fix phase or RB-3.7 owner): one shared wire `DeviceInput` / `AuthPayload` in `rb_mod_auth_port` (ports may use utoipa) used by both auth and users http.
- `PUBLIC_RATE_LIMIT` lives in `app/otp.rs` (owned) rather than `domain/mod.rs` to avoid a clash with RB-3.5.
- Tests needed (each an `#[ignore]` stub next to the code):
  - unit `app/otp.rs`: issue_otp cooldown with retryAfterSeconds kills the earlier challenge (ACC-8); verify_otp attempts, lock at 5, burn once, other kind is OTP_EXPIRED; hash equals Go, a Go-issued challenge verifies; consume_limit fails open, RATE_LIMITED, sms_spike at half.
  - integration `app/sign_in.rs`: ban list ACCOUNT_BANNED with appeal fields; first verify creates ONBOARDING member, identity, consents, auth.signedUp; verified email links (ACC-15), Facebook never (ACC-174); deleted member ACCOUNT_PENDING_DELETION with restore token; lost race retries once then IDENTITY_IN_USE.
  - unit `app/request_email_otp.rs`: INVALID_EMAIL, otp-ip/otp-email limits, otp-code mail data.
  - integration `app/verify_email_otp.rs`: sign up then sign in; phone challenge is OTP_EXPIRED.
  - unit `app/phone_countries.rs`: list (VN when empty) with dial codes; parse_phone equals Go (INVALID_PHONE, PHONE_COUNTRY_NOT_ALLOWED, prefix).
  - unit `app/request_phone_otp.rs`: six sms-* caps, EN/VI bodies, sms_failed is RATE_LIMITED.
  - integration `app/verify_phone_otp.rs`: phone-only member sign up then sign in.
  - unit `app/send_phone_changed_notice.rs`: EN/VI body with last 2 digits; failure only logs.
  - unit `domain/mod.rs`: canonical_email.
  - repo `infra/store.rs`: create_identity unique violation; find_identity_by_verified_email skips unverified.
  - http `http/{request_email_otp,verify_email_otp,phone_countries,request_phone_otp,verify_phone_otp}.rs`: success shapes, 422 on bad input, OTP_* problems, 429 with Retry-After past 10 calls; countries never null.


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 16m: Five OTP operations served and equal to Go; gates:rust, enums, schema-names pass. check:rust-contract's remaining 8 diffs are RB-3.7 users deleteAccount/restoreAccount schemas (see Notes).
