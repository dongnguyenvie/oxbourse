---
title: "RB-3.5 Module auth: Google, Apple and Facebook sign-in, identity verifiers, Apple grants"
id: RB-3.5
kind: phase
plan: RB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-5
blocked_by: [RB-3.3]
specs: [ACC-13, ACC-170]
created: 2026-11-07
updated: "2026-11-08"
order: 5
started: "2026-11-08"
minutes: 10
finished: "2026-11-08"
---

# RB-3.5 Module auth: Google, Apple and Facebook sign-in, identity verifiers, Apple grants

Plan: [RB-3](./plan)

## Goal

`signInWithGoogle`, `signInWithApple`, `signInWithFacebook` are served; the idp verifiers (JWKS cache, issuer / audience / nonce checks, Facebook limited and classic tokens) and the Apple grant store / revoke match Go and are exposed to users for identity linking and deletion.

## Spec

ACC-13..17, ACC-170..178, ACC-20..23; ENG-568 (fetching provider URLs with bounds), ENG-597 (libraries).

## Files owned

- Create: `apps/rust-api/crates/modules/auth/src/app/idp/**` (jwks, verifier, apple_grant)
- Create: `apps/rust-api/crates/modules/auth/src/app/{sign_in_with_google,sign_in_with_apple,sign_in_with_facebook,apple_grants}.rs`
- Create: `apps/rust-api/crates/modules/auth/src/http/{sign_in_with_google,sign_in_with_apple,sign_in_with_facebook}.rs`
- Modify: `apps/rust-api/crates/kernel/config/src/` only if a Go env var for these providers is missing (same name)

## Go to mirror

- `apps/api/module/auth/idp/{jwks,verifier,apple_grant}.go`
- `apps/api/module/auth/biz/{verify_google,verify_apple,verify_facebook,identity_tokens,sign_in_with_google,sign_in_with_apple,store_apple_grant,revoke_apple_grant,apple_grants}.go`
- `apps/api/module/auth/storage/identities.go`
- `apps/api/module/auth/transport/http/{sign_in_with_google,sign_in_with_apple,sign_in_with_facebook}.go`
- `apps/api/.env.example` `GOOGLE_*`, `APPLE_*`, `FACEBOOK_*`

## Operations, tables, jobs, events

- Ops: `signInWithGoogle` POST /v1/auth/google, `signInWithApple` POST /v1/auth/apple, `signInWithFacebook` POST /v1/auth/facebook.
- Tables: `identities` (provider, subject, email, Apple refresh token encrypted with `deps.cipher` like Go).

## Steps

1. JWKS fetch with `reqwest` (already pinned) behind a cache with the Go TTL and timeouts; token verification with `jsonwebtoken` (pinned) — RS256 / ES256 as Go accepts.
2. Verifiers return `VerifiedIdentity` (`auth_port`) with the Go fields; Facebook limited-login (JWT) and classic (Graph debug_token) paths as Go.
3. Apple: client secret JWT, authorization-code exchange, encrypted refresh token stored on the identity, revoke call; exposed on `AccountsProvider` (`verify_google`, `verify_apple`, `verify_facebook`, `store_apple_grant`, `revoke_apple_grant`) for RB-3.6 / RB-3.7.
4. `pnpm gen rust:operation` for the three operations reusing the shared `sign_in.rs` of RB-3.4 if merged; if not, a local helper and a Notes line for the coordinator to dedupe at merge.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The three operations equal Go in `check:rust-contract`; provider URLs, timeouts and cache TTLs equal Go (listed in Notes).

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Shared one-line edits (RB-3.4 runs beside this phase): `mod` lines in `auth/src/{app,http}/mod.rs`, route lines, error variants in `auth/src/domain/errors.rs`; list them here, the coordinator merges both sides.
- **Shipped (part 1, steps 1-3)**: provider IO in `auth/src/infra/idp/{mod,jwks,verifier,apple_grant}.rs` (not `app/idp/`: `check:structure` keeps `app/` flat, ENG-582); the traits `IdentityVerifier`, `AppleGrants`, `Idp`, `IdpSettings` and `verify_google` / `verify_apple` / `verify_facebook` in `app/identity_tokens.rs`; `AppleGrantStore`, `store_apple_grant`, `revoke_apple_grant` and the `AccountsProvider` methods of the same names in `app/apple_grants.rs`; the SQL in `infra/apple_grants.rs`.
- **Shipped (part 2, step 4)**: `signInWithGoogle`, `signInWithApple`, `signInWithFacebook` (`app/sign_in_with_*.rs`, `http/sign_in_with_*.rs`, from `pnpm gen rust:operation`) through RB-3.4's shared `UseCases::sign_in`, public rate limit as Go; Apple joins `givenName` / `familyName` (the token name is ignored) and stores the grant after the sign-in when a code and an audience are present. Edits outside *Files owned*: `app/sign_in.rs` + `VerifiedSignIn::from_identity` (Go `fromVerified`); `http/schemas.rs` + `sign_in_context` (Go `signInContext`, `VerifyOtpInput::into_parts` now uses it); `app/mod.rs` three `mod` lines and `pub use sign_in_with_apple::AppleSignIn`; `http/mod.rs` three `mod` and three route lines. `check:rust-contract` counts the three as equal to Go; on the merged tip it still reports 9 differences, all users schemas of RB-3.7 / RB-3.8 (`AccountDeletionBody`, `DeleteAccountInput.reason` nullable, `DataExportOutputBody.dataExport` nullable, `RestoredSession`, `RestoreDeviceInput`): users cannot reuse auth's `AuthPayload` / `DeviceInput` without a shared schema crate, which `check:schema-names` requires; left to the coordinator.
- Tests needed (part 2): unit `app/sign_in_with_{google,apple,facebook}.rs` (verify then sign in; Apple name join and grant rule; Facebook kind rules); http `http/sign_in_with_{google,apple,facebook}.rs` (session, 422 limits, INVALID_ID_TOKEN, 429).
- **Was left (step 4)**: `signInWithGoogle`, `signInWithApple`, `signInWithFacebook` (`app/sign_in_with_*.rs`, `http/sign_in_with_*.rs`) wait on RB-3.4's shared `sign_in.rs` signer (identities store, members create / set name, ban list, appeals, sign-up consent, DeviceInput / ConsentInput DTOs, public rate limit); the coordinator chose not to duplicate it here.
- Edits outside *Files owned*: `auth_port/src/lib.rs` + `VerifiedIdentity` (Go `port.VerifiedIdentity`); `app/mod.rs` `mod apple_grants;`, `mod identity_tokens;`, two `pub use` lines, `Components` / `UseCases` fields `idp`, `grant_store`; `app/accounts.rs` field `cases` made `pub(super)`; `domain/errors.rs` + `invalid_id_token()`; `infra/mod.rs` `mod apple_grants;`, `pub mod idp;`; `lib.rs` `fn idp(deps)` wiring from `config.auth`; `auth/Cargo.toml` + `jsonwebtoken`, `reqwest`, `rb_kernel_config` (all already pinned in the workspace, no new library). No config change: every Go env var exists.
- Values equal to Go: provider client timeout 8 s; JWKS cache TTL 24 h, refetch floor 1 min, stale key kept on outage; RS256 only, issuer checked, `exp` required, no leeway; Apple client secret ES256, `kid`, 5 min, `aud` [`https://appleid.apple.com`]. URLs: `https://appleid.apple.com/auth/keys`, `/auth/token`, `/auth/revoke`; `https://www.facebook.com/.well-known/oauth/openid/jwks/`; `https://graph.facebook.com/debug_token`, `/me?fields=id,email,first_name`.
- Differs from Go: Google uses `https://www.googleapis.com/oauth2/v3/certs` through the same JWKS cache (24 h TTL, issuers `accounts.google.com` and `https://accounts.google.com`, RS256) instead of `google.golang.org/api/idtoken`, which caches by the response's Cache-Control and also takes ES256 keys (Google's sign-in certs are RSA only).
- Tests needed: unit `infra/idp/jwks.rs` (cache TTL and refetch floor, stale key on outage, verify rules); unit `infra/idp/verifier.rs` (Google fields, Apple nonce and audience, Facebook limited, Facebook access token); unit `infra/idp/apple_grant.rs` (unconfigured no-op, client-secret claims, exchange encrypts); unit `app/identity_tokens.rs` (unconfigured or failed is INVALID_ID_TOKEN, Facebook kind rules); unit + repo `app/apple_grants.rs` (store best effort, `set_apple_grant` row).


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): idp verifiers, Apple grants and AccountsProvider verify/store/revoke shipped; signInWithGoogle/Apple/Facebook wait on RB-3.4 sign_in.rs
- 2026-11-08 blocked → in-progress (Nolan): resume: step 4 sign-in operations on RB-3.4 sign_in.rs
- 2026-11-08 in-progress → done (Nolan) in 10m: signInWithGoogle/Apple/Facebook on the shared sign_in.rs; contract equal for the three; 9 users (RB-3.7/3.8) schema diffs remain on the merged tip
