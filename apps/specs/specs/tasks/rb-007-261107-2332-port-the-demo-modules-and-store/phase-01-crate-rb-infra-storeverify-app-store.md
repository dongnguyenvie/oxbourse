---
title: "RB-7.1 Crate rb_infra_storeverify: App Store and Google Play lookups, fake driver, contract suite"
id: RB-7.1
kind: phase
plan: RB-7
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-1
blocked_by: []
specs: [ENG-587, SUB-6]
created: 2026-11-07
updated: "2026-11-08"
order: 1
started: "2026-11-08"
finished: "2026-11-08"
minutes: 2
---

# RB-7.1 Crate rb_infra_storeverify: App Store and Google Play lookups, fake driver, contract suite

Plan: [RB-7](./plan)

## Goal

`crates/infra/storeverify` (`rb_infra_storeverify`) has the `StoreVerifier` trait as Go `component/storeverify`, the `appstore` and `googleplay` drivers behind features, a `fake` driver, the `contract` suite, and config with the Go env names; nothing uses it yet.

## Spec

ENG-587 (components), ENG-568 (outbound calls with bounds), ENG-597 (libraries); SUB-6..14.

## Files owned

- Create: `apps/rust-api/crates/infra/storeverify/**` (`pnpm gen rust:component storeverify appstore`, then `pnpm gen rust:component storeverify googleplay`, `… fake`)
- Modify: `apps/rust-api/Cargo.toml` (workspace member, generator)
- Modify: `apps/rust-api/crates/kernel/config/src/` (store env vars with the Go names)
- Modify: `apps/rust-api/.env.example` if it exists (same keys as `apps/api/.env.example`)

## Go to mirror

- `apps/api/component/storeverify/storeverify.go` (interface, types, errors)
- `apps/api/component/storeverify/appstore/{appstore,jws}.go`
- `apps/api/component/storeverify/googleplay/googleplay.go`
- `apps/api/.env.example` (`APP_STORE_*`, Google Play keys)
- `apps/api/internal/app` (driver selection)

## Operations, tables, jobs, events

- No operation, no table. Trait: `lookup(original_transaction_id, env) -> StoreTransaction` and the JWS decode used by the App Store webhook (as Go).

## Steps

1. Generator for the component and each driver; the trait and error enum mirror the Go types field by field.
2. App Store: ES256 JWT for the Server API (`jsonwebtoken`, pinned), JWS x5c chain verified to the Apple root (embedded PEM as Go), environment fallback (production → sandbox) as Go.
3. Google Play: service-account JWT → OAuth token (cached), `purchases.subscriptionsv2.get`; timeouts as Go.
4. `fake` driver returning configured transactions; the `contract` suite runs on `fake` by default (drivers with recorded payloads in tests B).

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-7` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [x] The trait and types match Go (table in Notes); the crate builds with each feature alone and together.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-7` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

**Go → Rust** (`crates/infra/storeverify`, `rb_infra_storeverify`):

| Go `component/storeverify` | Rust |
| --- | --- |
| `ErrInvalid` / `ErrUnavailable` | `StoreError::Invalid` / `StoreError::Unavailable` |
| `Subscription` (17 fields) | `Subscription`, same fields snake_case; `time.Time` → `DateTime<Utc>`, `*time.Time` → `Option`, `json.RawMessage` → `serde_json::Value`, `*enum.StoreOfferType` → `Option<StoreOfferType>` |
| `AppTransaction`, `AppNotification`, `PlayProduct` | same names and fields (`Type` → `r#type`, `OfferType int` → `i64`) |
| `AppStore` (`VerifyTransaction`, `VerifyNotification`, `CurrentState`, `Lookup`) | trait `AppStore` (`verify_transaction`, `verify_notification`, `current_state`, `lookup`) |
| `GooglePlay` (`PackageName`, `VerifyPush`, `Subscription`, `Product`, `Acknowledge`) | trait `GooglePlay`, same five |
| `Stores` | `Stores { app_store: Arc<dyn AppStore>, google_play: Arc<dyn GooglePlay> }` |
| `appstore.Config`, `appstore.New` | `appstore::Config`, `AppStoreVerifier::new` / `with_clock` / `with_hosts` |
| `googleplay.Config`, `googleplay.New` | `googleplay::Config`, `GooglePlayVerifier::new` / `with_clock` / `with_api_base` |

- The plan's `StoreVerifier::lookup` is Go's `AppStore::lookup`: the crate mirrors Go's two traits instead of one.
- Apple roots come from `APP_STORE_ROOT_CERTS` like Go (Go embeds no PEM); no production → sandbox lookup fallback exists in Go, so none here: `lookup` takes the env, signed data accepts Sandbox in Production only with `APP_STORE_ACCEPT_SANDBOX` as Go.
- Chain check mirrors Go `leaf.Verify` with `ExtKeyUsageAny`: names chain, issuers CA, validity at `now`, signatures leaf ← intermediate ← root, root DER equal to a configured root, Apple marker OIDs.
- Google Play: Go uses the `androidpublisher` client; here REST via `reqwest` (JWT bearer grant RS256, token cached until 60 s before expiry; Google ID token keys cached 1 h, refetch on unknown `kid` at most once a minute). Timeout 15 s for both drivers (Go Play has none explicit; ENG-568).
- Config and `.env.example` already had every `APP_STORE_*` / `GOOGLE_PLAY_*` key (`rb_kernel_config::Stores`): nothing changed there. Not wired into `Deps` / `rb_app` (nothing uses it yet; RB-7.8).
- Features: `appstore`, `googleplay`, `fake`, `contract`; each alone, none and all pass clippy. Default `appstore`, `googleplay`, `fake`.
- New library: `x509-parser =0.18.1` (rusticata, widely used, stable) with `verify-aws`, for the x5c chain on the aws-lc-rs provider `jsonwebtoken` already uses; JWS signature through `jsonwebtoken::crypto::verify`.
- Contract suite: `contract.rs` has the cases as `pub async fn` over `&dyn AppStore` / `&dyn GooglePlay`, run on `fake` by default.

- Outside *Files owned*, after `git merge origin/plan/rb-3` (63ae1d1d), so `pnpm gates:rust` passes: `cargo fmt` reordered `mod realtime;` in `crates/app/src/modules/mod.rs`, and clippy `let_and_return` fixed in `crates/app/tests/users_auth_flows.rs` (RB-3.11). `plan/rb-7` does not exist on origin; merged `plan/rb-3` instead.
- `pnpm check:rust-contract` on the merged base: 0 operation differences; 4 schemas missing (`ChatTypingChangedEvent`, `ChatMessageUnsentEvent`, `ChatMessageAddedEvent`, `ChatConversationReadEvent`), from the base (RB-6.1 / chats), not this phase, which has no operation.

**Tests needed** (all `#[ignore]` stubs next to the code):

- unit `appstore/jws.rs`: recorded Apple JWS verifies; foreign root, missing marker, wrong alg, tampered signature rejected; expired leaf rejected.
- unit `appstore.rs`: contract with recorded payloads; environment acceptance; derived state without API keys; lookup 404/400 Invalid, 5xx Unavailable, status 1..5; notification of another bundle / appAppleId Invalid.
- unit `googleplay.rs`: contract with recorded payloads; subscriptionsv2 state mapping (CANCELED keeps access, PENDING grants nothing); 400/404/410 Invalid; token cache; `verify_push` audience and verified email.
- unit `fake.rs`: contract; configured answers and `set_unavailable`.
- unit `contract.rs`: each case on fake, appstore, googleplay.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 2m: rb_infra_storeverify: AppStore and GooglePlay traits as Go, appstore (Apple x5c JWS, ES256 Server API), googleplay (service-account OAuth, subscriptionsv2, push JWT), fake driver, contract suite; not wired yet
