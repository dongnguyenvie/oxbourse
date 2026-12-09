---
title: "RB-7.8 Module subscriptions: purchases, store notifications, entitlements, reconcile"
id: RB-7.8
kind: phase
plan: RB-7
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-8
blocked_by: [RB-7.1]
specs: [SUB-6, SUB-12, SUB-15]
created: 2026-11-07
updated: "2026-11-08"
order: 8
started: "2026-11-08"
finished: "2026-11-08"
minutes: 24
---

# RB-7.8 Module subscriptions: purchases, store notifications, entitlements, reconcile

Plan: [RB-7](./plan)

## Goal

`rb_mod_subscriptions` serves the five operations and the App Store / Google Play webhooks over `rb_infra_storeverify`, applies transactions to entitlements as Go, publishes `subscriptions.started` / `subscriptions.ended`, runs `subscriptions.expiry-sweep` and `subscriptions.reconcile`, listens to `users.purged`, and replaces the auth / users / admin subscription no-ops.

## Spec

SUB-6..18; SUMMARY.md principle 7; ENG-587, ENG-588, ENG-589.

## Files owned

- Create: `apps/rust-api/crates/modules/subscriptions/**`, `apps/rust-api/crates/modules/subscriptions_port/**`
- Create: `apps/rust-api/crates/app/src/modules/subscriptions.rs`
- Create: `apps/rust-api/crates/app/src/adapters/{subscriptions_users,subscriptions_admin}.rs`
- Modify: `apps/rust-api/crates/app/src/adapters/{auth_subscriptions,users_exports,admin_metrics,admin_users}.rs` (replace TODO(RB-7.8))
- Modify: `apps/rust-api/crates/app/src/lib.rs` or the Deps builder (build the store verifier from config, as Go `internal/app`)

## Go to mirror

- `apps/api/module/subscriptions/model/*.go`
- `apps/api/module/subscriptions/biz/{app_store,google_play,providers,apply_subscription,entitlements,subscriptions,store_notifications,expire_subscriptions,reconcile_subscriptions,on_user_purged,users_reads,metrics,admin_section,export,deps}.go`
- `apps/api/module/subscriptions/storage/*.go`
- `apps/api/module/subscriptions/transport/http/{verify_app_store_purchase,verify_play_purchase,my_subscription,subscription_products,restore_purchases,webhooks,schemas,routes}.go`
- `apps/api/module/subscriptions/{users_reads,export,module}.go`
- `apps/api/module/subscriptions/port/*.go`

## Operations, tables, jobs, events

- Ops: `verifyAppStorePurchase` POST /v1/subscriptions/app-store/purchases, `verifyPlayPurchase` POST /v1/subscriptions/play/purchases, `mySubscription` GET /v1/subscriptions/me, `subscriptionProducts` GET /v1/subscriptions/products, `restorePurchases` POST /v1/subscriptions/restore.
- Webhooks (not in OpenAPI): `POST /webhooks/app-store`, `POST /webhooks/google-play`.
- Tables: `store_transactions`, `entitlements`, `store_notifications`.
- Jobs: `subscriptions.expiry-sweep`, `subscriptions.reconcile` (crons as Go).
- Events: `subscriptions.started`, `subscriptions.ended`; listener `users.purged`.

## Steps

1. `pnpm gen rust:module subscriptions`; operations ×5; webhooks as plain routes; jobs ×2; events ×2; `pnpm gen rust:event users purged --listen subscriptions`.
2. Product catalog (`model/catalog.go`) and entitlement rules as Go; idempotent apply keyed by store transaction id; store notification dedupe as Go.
3. Webhook verification: App Store JWS through `rb_infra_storeverify`, Google Play Pub/Sub push token check as Go.
4. Replace every `TODO(RB-7.8)` slot (auth subscription reads, users export, admin metrics / detail).

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-7` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [x] The five operations equal Go; webhook verification and catalog listed in Notes next to Go.

## Gates

- [x] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [x] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [x] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [x] Before done: merge `plan/rb-7` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

Webhook verification next to Go (`transport/http/webhooks.go`, `biz/app_store.go`, `biz/google_play.go`):

- `POST /v1/webhooks/app-store`: body `{ signedPayload }`; bad JSON or an empty payload is 401; `AppStore::verify_notification` (JWS chain to the Apple roots and the bundle id, `rb_infra_storeverify` `appstore`) failing with INVALID_PURCHASE is 401; then the notification is claimed once per `(store, notificationUUID)` and applied; `{}`.
- `POST /v1/webhooks/google-play`: `GooglePlay::verify_push` on the `Authorization` header (Google-signed Pub/Sub JWT for `pubsubAudience` and `pubsubServiceEmail`), else 401; a bad envelope, base64 or JSON is 400 `BAD_REQUEST` "malformed message" as Go; a replayed `messageId` is a no-op; another package is recorded and ignored; `{}`.
- Drivers built in `crates/app/src/modules/subscriptions.rs` from `config.stores` like Go `internal/app` (no credentials: `StoreError::Unavailable`).

Catalog next to Go (`model/catalog.go`): `bp_premium_1m`, `bp_premium_6m`, `bp_premium_12m`, all plan PREMIUM, 1 / 6 / 12 months; any other product is UNKNOWN_PRODUCT. Entitlement status from the transaction: ACTIVE→ACTIVE, GRACE→GRACE, ON_HOLD / EXPIRED→EXPIRED, REVOKED→REVOKED. Jobs `subscriptions.expiry-sweep` and `subscriptions.reconcile` with Go's schedules; events `subscriptions.started` / `subscriptions.ended`; listener `users.purged`.

Adapters: `subscriptions_users.rs` (accounts exists), `admin_metrics.rs` (ACTIVE_SUBSCRIPTIONS, REVENUE), `admin_users.rs` (`subscription` section), `users_exports.rs` (`subscriptions` file), `users_admin_index.rs` (`paid_among`, the TODO(RB-7.8) that came with the plan/rb-3 merge). `auth_subscriptions.rs`: Go's subscriptions consumes nothing from auth, doc note only. No `subscriptions_admin.rs`: the admin consumers are `admin_metrics` / `admin_users`.

New libraries: none (`rb_app` depends on `rb_infra_storeverify` with features `appstore`, `googleplay`).

Edits outside Files owned: `crates/app/Cargo.toml` and `Cargo.lock` (the two crates), `crates/app/src/modules/{mod,admin,users}.rs` (one module line; `deps` passed to `metric_sources` / `consumers`; `UsersAdminIndex::new(deps)`), `crates/app/src/adapters/mod.rs` (one mod / use), `crates/app/src/adapters/{users_admin_index,moderation_admin}.rs` (paid_among; `admin_users_consumers(&deps)` after the merge), `cargo fmt` mod order in `crates/modules/admin/src/{app,infra}/mod.rs`.

Contract: the 5 subscriptions operations are served and equal Go. `pnpm check:rust-contract` still exits 1 on 22 differences from other phases (admin metrics / support-requests / users params, notifications push-tokens and marketing unsubscribe, chat realtime event schemas, admin user detail / list / audit schemas), none of this phase.

Tests needed (all `#[ignore = "test ticket: ..."]` stubs under `crates/modules/subscriptions/src/`):

- `app/app_store.rs`: handle_app_store_notification records a notification once (a replay is a no-op), applies only the handled types, REFUND / REVOKE revoke, DID_FAIL_TO_RENEW without GRACE_PERIOD past expiry puts the purchase ON_HOLD, a notification for no member is recorded and skipped
- `app/app_store.rs`: restore_each verifies at most 20 items, skips 4xx failures, stops on STORE_UNAVAILABLE or a 5xx, and returns the first failure only when none was restored
- `app/app_store.rs`: verify_app_store_purchase: a forged JWS is INVALID_PURCHASE, no app account token is INVALID_PURCHASE, another member's token is 409, a valid one grants PREMIUM and answers mySubscription
- `app/apply.rs`: apply refuses an unknown product (UNKNOWN_PRODUCT) and a purchase bound to another member (409), creates then updates one transaction and one entitlement per purchase, ends GRACE at grace_expires_at and REVOKED at revoked_at or now
- `app/apply.rs`: apply retries once when a concurrent verify created the same (store, original transaction) first
- `app/entitlements.rs`: after_change publishes subscriptions.started (plan gained) on FREE to PREMIUM, subscriptions.ended (plan lost) on PREMIUM to FREE, nothing otherwise; analytics and the cache drop run after commit
- `app/entitlements.rs`: plan_of computes the best current plan, caches it until the first end and recomputes after it; a cache failure still answers
- `app/expiry_sweep_job.rs`: job: expiry sweep refreshes due entitlements from the store, expires them and publishes subscriptions.ended when the store cannot be asked, leaves a pending Play purchase alone
- `app/google_play.rs`: handle_play_push: bad base64 or JSON is INVALID_PURCHASE; a replayed messageId is a no-op; SUBSCRIPTION_REVOKED revokes; a voided subscription revokes the stored purchase; another package is recorded and ignored; a 4xx apply is dropped, a 5xx returned
- `app/google_play.rs`: verify_play_purchase: a pending purchase or another product is INVALID_PURCHASE, another member's account id is 409, a valid one grants, ends the linked purchase and acknowledges once
- `app/my_subscription.rs`: my_subscription: FREE with nulls; PREMIUM from a store purchase with status, expiry, willRenew only while ACTIVE and auto-renewing, store, management URL, isTrial and source STORE
- `app/on_user_purged.rs`: listener: users.purged deletes the member's entitlements and store transactions and drops the cached plan
- `app/provider.rs`: provider: admin_section is FREE with nulls without a current entitlement, else its plan, expiry and status; export lists purchases and entitlements oldest first
- `app/provider.rs`: provider: compute_metrics answers the ACTIVE_SUBSCRIPTIONS total then one row per plan, REVENUE per store and currency of production purchases, skipping unpriced ones
- `app/provider.rs`: provider: paid_among keeps the members with a current entitlement, of the tier when given
- `app/reconcile_job.rs`: job: reconcile pages the ACTIVE, GRACE and ON_HOLD transactions by id, refreshes each and skips a failure
- `app/restore_purchases.rs`: restore_purchases restores the App Store transactions or the Play tokens, skips another member's purchase and answers mySubscription
- `app/store_notifications.rs`: claim_notification: a processed notification is not claimed, an unprocessed one reuses its id, a concurrent insert loses
- `app/store_notifications.rs`: user_from_account_token: a non-uuid or unknown member is empty, a known member is lowercased
- `domain/catalog.rs`: domain: the catalog is bp_premium_1m, bp_premium_6m, bp_premium_12m on PREMIUM with 1, 6, 12 months; product() finds only those
- `domain/mod.rs`: domain: entitlement_of maps ACTIVE, GRACE, ON_HOLD, EXPIRED, REVOKED to ACTIVE, GRACE, EXPIRED, EXPIRED, REVOKED
- `http/my_subscription.rs`: http: GET /v1/subscriptions/me answers FREE with nulls, then the store plan after a purchase; 401 without a member
- `http/restore_purchases.rs`: http: POST /v1/subscriptions/restore restores the store's purchases and answers the subscription; 422 over 100 items or an unknown store
- `http/subscription_products.rs`: http: GET /v1/subscriptions/products lists bp_premium_1m, 6m and 12m with plan PREMIUM and their months
- `http/verify_app_store_purchase.rs`: http: POST /v1/subscriptions/app-store/purchases grants the plan; INVALID_PURCHASE, UNKNOWN_PRODUCT, PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT, STORE_UNAVAILABLE; 422 on length
- `http/verify_play_purchase.rs`: http: POST /v1/subscriptions/play/purchases binds, acknowledges and grants the plan; INVALID_PURCHASE, UNKNOWN_PRODUCT, PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT, STORE_UNAVAILABLE; 422 on length
- `http/webhooks.rs`: http: POST /v1/webhooks/app-store is 401 on bad JSON, an empty or forged signedPayload; a verified notification is applied once and answers {}
- `http/webhooks.rs`: http: POST /v1/webhooks/google-play is 401 without a valid push JWT, 400 malformed message on a bad envelope or data; a verified push is applied once and answers {}
- `infra/store.rs`: store: (store, original_transaction_id) and transaction_id are unique, a second insert is a unique violation; the upsert updates plan, expiry and status
- `infra/store.rs`: store: metrics SQL counts the best plan per member at the day's end and sums production revenue per store and currency
- `lib.rs`: router exposes the 5 operations under tag subscriptions plus the two webhooks; jobs() registers the expiry sweep, reconcile and the users.purged listener

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 24m: 5 ops equal Go, webhooks over storeverify, jobs, events, listener and all TODO(RB-7.8) adapters; contract gate exits 1 only on other phases' differences
