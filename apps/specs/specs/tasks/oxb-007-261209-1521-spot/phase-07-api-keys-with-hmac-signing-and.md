---
title: OXB-7.7 API keys with HMAC signing and rate limits
id: OXB-7.7
kind: phase
plan: OXB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-7
blocked_by: [OXB-2.10]
specs: [XAP-3, XAP-4, XAP-6, XAP-7]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
finished: "2026-12-09"
minutes: 10
---

# OXB-7.7 API keys with HMAC signing and rate limits

Plan: [OXB-7](./plan)

## Goal

Members create API keys; signed requests work.

## Spec

XAP-3, XAP-4, XAP-6, XAP-7 (XAP-6 and XAP-7 written by this ticket; XAP-3 now says the secret is
stored encrypted, since an HMAC check needs the secret; XAP-4 names the fixed windows).

## Files owned

- Create: `apps/rust-api/crates/modules/apikeys/**` (`oxb_mod_apikeys`),
  `apps/rust-api/crates/modules/apikeys_port/**` (`oxb_mod_apikeys_port`),
  `apps/rust-api/crates/app/src/modules/apikeys.rs`,
  `apps/rust-api/migrations/20261209170604_apikeys_api_keys.sql`,
  `packages/core/src/enums/api-key.enum.ts`, `packages/core/src/constants/api-key.constant.ts`
- Modify: `apps/rust-api/crates/app/src/modules/mod.rs` and `apps/rust-api/crates/app/Cargo.toml`
  (one line each), `apps/rust-api/Cargo.lock`, `apps/rust-api/crates/kernel/core/src/{codes,enums}.rs`
  and `packages/core/src/{constants/error-code.constant.ts,constants/index.ts,enums/index.ts}` (appended
  blocks), `apps/rust-api/crates/modules/users/src/domain/registry.rs` (one `api_keys` entry, ENG-129),
  `apps/specs/specs/oxbourse/trading-api.md`

## Steps

1. `pnpm gen rust:module apikeys`, `pnpm gen core:enum ApiKeyScope --values READ,TRADE --area api-key`,
   `pnpm gen rust:operation apikeys createApiKey|listApiKeys|revokeApiKey`,
   `pnpm gen rust:migration apikeys api_keys`.
2. Spec: XAP-3 and XAP-4 refined, XAP-6 (operations, limits) and XAP-7 (signing, check order) added.
3. Table `api_keys` (secret only as AES-256-GCM ciphertext under `APP_ENCRYPTION_KEY`), the three
   member operations, the 20-key cap under an advisory lock.
4. `SignedRequests::verify` (key, allow-list, `recvWindow`, timestamp, HMAC, replay via `Cache::incr`,
   per-member and per-IP fixed windows on `Deps::ratelimit`, scope) and the port crate with
   `SignedRequest`, `ApiPrincipal`, `RateClass`, `native_payload`, `compat_payload`.
5. `users.deleted` revokes the member's keys, `users.purged` deletes them.

## Acceptance

- [x] A member creates, lists and revokes keys; the secret is returned once and stored encrypted.
- [x] A signed request (native headers or compat params) is verified in the XAP-7 order, a replayed
      signature is refused, limits answer 429 with `Retry-After`.
- [x] `WITHDRAW` is never grantable (422).

## Gates

- [x] `pnpm gates:rust`; also `check:enums`, `check:user-data`, `check:schema-names`,
      `check:migrations`, `lint:spec` (0 duplicates), `pnpm generate`, web `check-types`,
      `check:api:web`.

## Notes

- Signed requests are not yet wired to any route: OXB-7.8 (compat API) builds
  `oxb_mod_apikeys::SignedRequests::new(deps)` in an `oxb_app` adapter behind a trait it declares,
  reads `X-OXB-APIKEY` + `timestamp`/`recvWindow`/`signature` (or the native `X-OXB-*` headers),
  builds the payload with `oxb_mod_apikeys_port::{compat_payload, native_payload}`, and passes the
  `RateClass` and the scope of each operation.
- XAP-4 limits apply to signed requests only; native bearer (`/v1`) calls are not counted yet.
- Scope names follow XAP-3 (`READ`, `TRADE`); no staff permission was added, so the `exchange:<name>`
  permission style of OXB-3.9 has no use here.
- Each verify reads the key row from Postgres (unique index); a cache of the row is a later option.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 10m: apikeys module: create/list/revoke API keys (secret shown once, stored AES-GCM under APP_ENCRYPTION_KEY), SignedRequests::verify (HMAC-SHA256 native and compat payloads, recvWindow, replay refusal, per-member and per-IP limits, READ/TRADE scope), port crate, spec XAP-6/XAP-7; wiring to routes is OXB-7.8
