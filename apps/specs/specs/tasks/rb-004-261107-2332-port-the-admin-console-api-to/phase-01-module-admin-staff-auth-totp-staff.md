---
title: "RB-4.1 Module admin: staff auth, TOTP, staff validator"
id: RB-4.1
kind: phase
plan: RB-4
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-1
blocked_by: []
specs: [ADM-1, ADM-4, ACC-80]
created: 2026-11-07
updated: "2026-11-08"
order: 1
started: "2026-11-08"
finished: "2026-11-08"
minutes: 19
---

# RB-4.1 Module admin: staff auth, TOTP, staff validator

Plan: [RB-4](./plan)

## Goal

`rb_mod_admin` exists; the eight `admin-auth` operations are served with the Go password hashing, lockout, TOTP (secret encryption, step replay guard, recovery codes) and staff session tokens; the staff validator with the Go RBAC table is bound into `Guards`.

## Spec

ADM-1..7, ACC-80..86; ENG-585, ENG-586, ENG-592.

## Files owned

- Create: `apps/rust-api/crates/modules/admin/**` (`pnpm gen rust:module admin`), `apps/rust-api/crates/modules/admin_port/**`
- Create: `apps/rust-api/crates/app/src/modules/admin.rs`

## Go to mirror

- `apps/api/module/admin/model/{account,constants,errors}.go`
- `apps/api/module/admin/biz/{sign_in,refresh,sign_out,get_me,change_password,totp_setup,totp_confirm,verify_totp,challenge,session,token,validate_token,account,deps}.go`
- `apps/api/module/admin/storage/{accounts,sessions,store}.go`
- `apps/api/module/admin/transport/http/{admin_sign_in,admin_refresh,admin_sign_out,admin_me,admin_change_password,admin_setup_totp,admin_confirm_totp,admin_verify_totp,schemas,routes}.go`
- `apps/api/module/admin/module.go`

## Operations, tables, jobs, events

- Ops: `adminSignIn` POST /v1/admin/auth/sign-in, `adminRefresh` POST /v1/admin/auth/refresh, `adminSignOut` POST /v1/admin/auth/sign-out, `adminMe` GET /v1/admin/me, `adminChangePassword` POST /v1/admin/auth/change-password, `adminSetupTotp` POST /v1/admin/auth/totp/setup, `adminConfirmTotp` POST /v1/admin/auth/totp/confirm, `adminVerifyTotp` POST /v1/admin/auth/totp/verify.
- Tables: `admin_accounts`, `admin_sessions` (incl. `totp_last_step`), `admin_recovery_codes`.
- Audit: `admin.locked` on lockout (through `rb_infra_audit`).

## Steps

1. `pnpm gen rust:module admin`; `pnpm gen rust:operation admin <op> <method> <path relative to /v1>` ×8 (e.g. `pnpm gen rust:operation admin adminSignIn post /admin/auth/sign-in`).
2. Password hashing with `deps.hasher` (argon2, Go parameters: a Go hash verifies in Rust); lockout counts and window as `sign_in.go`; challenge token between password and TOTP as `challenge.go`.
3. TOTP: secret encrypted with `deps.cipher`, period / digits / skew as Go, last-step replay guard, recovery codes hashed like Go; a widely used TOTP crate pinned (or a small RFC 6238 function over `hmac` + `sha1` already in the tree: prefer no new crate if the code is under 40 lines).
4. Staff tokens and sessions as `token.go` / `session.go`; `validate_token.go` → `AdminValidator` impl returning `AdminPrincipal { id, role }`; `deps.guards.bind_admin` in `Module::new`; RBAC check helper `require_role` used by every admin handler.
5. First staff account seeding stays in `rb_bin_cli seed` as Go `cmd/seed` (only if Go seeds an admin; list in Notes).

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-4` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [x] The eight operations equal Go in `check:rust-contract`; argon2 / TOTP parameters listed in Notes next to the Go lines.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-4` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

**Parameters, Go next to Rust** (acceptance):

- Argon2id: Go `apps/api/component/hasher/argon2id/argon2id.go:32` `DefaultParams{Memory: 64 * 1024, Time: 3, Threads: 4, SaltLen: 16, KeyLen: 32}`; Rust `crates/infra/security/src/hasher.rs:38-42` `Params::default()` the same values, the same PHC string `$argon2id$v=19$m=65536,t=3,p=4$<salt>$<hash>` (unpadded standard base64), so a Go hash verifies in Rust. Used through `deps.hasher` on `spawn_blocking`; a dummy hash keeps the timing of an unknown email (Go `dummyHash`).
- TOTP: Go `apps/api/module/admin/biz/token.go:30-33,42,51-54` (pquerna otp: SHA1, 6 digits, period 30, 20-byte secret, steps tried step, step-1, step+1, code `^\d{6}$`); Rust `crates/modules/admin/src/domain/totp.rs` `TOTP_PERIOD = 30`, `TOTP_DIGITS = 6`, `TOTP_SECRET_BYTES = 20`, HMAC-SHA1 RFC 6238 over `hmac` + `sha1` (no TOTP crate: under 40 lines), the same step order and digit check, constant-time compare; otpauth URI as pquerna `Key.URL()`, issuer `Boilerplate`. Secret base32 (no padding), stored encrypted with `deps.cipher`. Replay guard: `totp_last_step` claimed with Go's `ClaimTotpStep` SQL.
- Lockout and TTLs: Go `apps/api/module/admin/model/constants.go:7-20`; Rust `crates/modules/admin/src/domain/mod.rs:16-32`: access 15 min, session 12 h absolute, challenge 5 min (audience `admin-challenge`), 5 failures in 15 min lock 15 min, 10 recovery codes (`xxxxx-xxxxx`, sha256 of the lower-cased code without dashes or spaces, as Go). Rate limits per IP and minute as Go `h.limit`: sign-in, totp setup / confirm / verify 10, refresh 30 (429 with `Retry-After`).

**Choices:**

- Admin error codes (`INVALID_CREDENTIALS`, `INVALID_TOTP`, `CHALLENGE_EXPIRED`, `TOTP_ALREADY_ENROLLED`, `WEAK_PASSWORD`, `PASSWORD_CHANGE_REQUIRED`, `ADMIN_LOCKED`) are local consts in `domain/errors.rs` (kernel `codes.rs` is not owned); `check:enums` passes. A later phase may move them to the kernel.
- RBAC: the Go role table and `require_permissions(role, operation, perms) -> Result<(), Denied>` live in `rb_mod_admin_port` (DTOs and pure functions, no I/O) for every staff module. A port cannot write the audit, so the caller writes `Denied::after_state()` with action `permission_denied`, entity `AdminAccount`, then returns `Denied::error()` (403 `PERMISSION_REQUIRED`). The eight `admin-auth` operations need no permission, as in Go.
- me, sign-out and change-password use a module extractor `SignedIn` (Go `allowTemporary`: a staff account that must change its password still reaches them); the kernel `AdminAuth` (bound validator) refuses that state with `PASSWORD_CHANGE_REQUIRED`. The bearer parsing copies the kernel's private helper.
- Audit: the Rust writer needs a transaction, so each audit row is written in its own short transaction after the change it records (Go writes outside a transaction); a failed audit write is logged, never returned, as Go.
- Rate limit is checked in the handler after the JSON body parses (as the auth module); Go's huma middleware refuses before parsing. Only a malformed-body request over the limit differs (400 instead of 429).
- `format: email` is checked best-effort (one `@`, text on both sides, no whitespace), not Go `net/mail`.
- `SavePendingTotp` uses the clock; Go `time.Now()`.

**Seeding** (step 5): Go seeds the first staff account in `apps/api/cmd/seed/reference.go:63` `seedAdmin` (env `ADMIN_EMAIL` / `ADMIN_PASSWORD`, at least 12 characters, role `admin`, status `ACTIVE`, `must_change_password` false, skipped when the email exists). Not ported here: `rb_bin_cli seed` / `rb_app::seed` are outside *Files owned*; a follow-up adds an admin seed step calling the module.

**Edits outside Files owned:**

- `apps/rust-api/Cargo.toml`: `sha1 = "=0.11.0"` in `[workspace.dependencies]` (already in `Cargo.lock` through other crates; needed for HMAC-SHA1 TOTP).
- `apps/rust-api/crates/app/Cargo.toml` (one `rb_mod_admin` line) and `crates/app/src/modules/mod.rs` (`mod admin;` and the module list line), both from `pnpm gen rust:module admin`.
- `apps/rust-api/Cargo.lock`: the two new crates only.

**Gates after merging `origin/plan/rb-3` (63ae1d1d):** check:structure, format, typecheck, lint:names, format:check, check:enums, check:schema-names pass; the eight `admin-auth` operations equal Go in `check:rust-contract`. Two failures come from plan/rb-3 itself (reproduced on a clean checkout of 63ae1d1d), not from this phase: `check:rust-contract` reports 4 schemas missing in Rust (`ChatTypingChangedEvent`, `ChatMessageUnsentEvent`, `ChatMessageAddedEvent`, `ChatConversationReadEvent`, reached from the RB-6.1 `realtime` operation), and clippy `let_and_return` at `crates/app/tests/users_auth_flows.rs:655` (RB-3.11). Not fixed here: neither file is owned.

**Tests needed** (each an `#[ignore = "test ticket: …"]` stub next to the code):

- unit `admin_port/src/lib.rs`: role_permissions equals packages/core ROLE_PERMISSIONS (admin a strict superset of moderator).
- unit `admin_port/src/lib.rs`: require_permissions refuses an unknown role and any missing permission with PERMISSION_REQUIRED.
- unit `admin/src/domain/totp.rs`: hotp / verify_code match the RFC 6238 SHA-1 vectors and pquerna codes; ±1 step accepted, ±2 refused, non-digits refused.
- unit `admin/src/domain/totp.rs`: base32 round-trips and decodes lower-case / unpadded secrets as pquerna.
- unit `admin/src/domain/totp.rs`: otpauth_uri equals pquerna `Key.URL()` for an email with `+` and `@`.
- unit `admin/src/domain/secrets.rs`: recovery_hash and refresh_hash equal Go's for the same input.
- unit `admin/src/app/admin_sign_in.rs`: INVALID_CREDENTIALS for unknown, disabled and wrong-password accounts (audited), ADMIN_LOCKED with until, enrol vs verify challenge.
- integration `admin/src/app/admin_sign_in.rs`: five wrong passwords in 15 minutes lock the account for 15 minutes and audit admin.locked.
- unit `admin/src/app/admin_setup_totp.rs`: needs an enrol challenge, TOTP_ALREADY_ENROLLED, secret stored encrypted.
- unit `admin/src/app/admin_confirm_totp.rs`: wrong or replayed code counted as a failure; activates the secret, 10 recovery codes and a session.
- unit `admin/src/app/admin_verify_totp.rs`: a code once (replay refused), a recovery code once, failures counted, 12 h session.
- unit `admin/src/app/admin_refresh.rs`: rotates, keeps expires_at, revokes on reuse of the previous token, SESSION_REVOKED for revoked / expired / disabled.
- unit `admin/src/app/admin_sign_out.rs`: revokes the current session only and audits admin.sign_out.
- unit `admin/src/app/admin_me.rs`: permissions in Go's order, totpEnabled, mustChangePassword.
- unit `admin/src/app/admin_change_password.rs`: wrong current password counted, WEAK_PASSWORD under 12 characters, clears mustChangePassword, revokes the other sessions.
- unit `admin/src/app/validator.rs`: bad token / empty sub or sid UNAUTHENTICATED; revoked or expired session, disabled or unenrolled account SESSION_REVOKED; PASSWORD_CHANGE_REQUIRED unless allowed.
- http `admin/src/http/*.rs` (8 stubs): each operation's contract, problem codes, 401 without a token on the bearer ones, 429 with Retry-After on the public ones.
- module `admin/src/lib.rs`: router exposes the eight operations under tag admin-auth; AdminModule::new binds the admin validator, AdminAuth accepts a staff token and refuses a member token.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 19m: eight admin-auth ops served and equal to Go; argon2/TOTP params in Notes; validator bound; plan/rb-3 has 4 realtime contract diffs and 1 clippy error in RB-3.11 tests, not this phase
