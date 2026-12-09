---
title: Subscriptions
description: App Store and Google Play subscription purchase, server verification and store notifications, grace, expiry and refunds, and the one PREMIUM entitlement they grant.
order: 24
prefixes: [SUB]
covers: 'The PREMIUM entitlement and product mapping (SUB-48), in-app purchase verification, restore, store notifications, reconciliation, grace / expiry / refund, free trial'
---

# Subscriptions

Principle 7: real money goes through the app stores. The server verifies receipts
and grants entitlements; it never takes a card. Phase: 🟢 MVP.

## Entitlements

One entitlement, `PREMIUM`, stands for "has a paid plan". A product module gates its paid
features on it; the boilerplate's demo modules gate nothing.

| Rule | Value |
|---|---|
| SUB-1 | (withdrawn) |
| SUB-2 | (withdrawn → SUB-48) |
| SUB-3 | (withdrawn) |
| SUB-4 | Entitlements are computed server-side from the member's subscriptions (SUB-48, P7.3). Clients cache the result but the API enforces every paid feature (`ENTITLEMENT_REQUIRED`). |
| SUB-22 | (withdrawn) |
| SUB-5 | Prices are configured in the store consoles, not in the API; the app shows localised prices from the store. |
| SUB-48 | **The entitlements are defined here and nowhere else.** There is one: `PREMIUM` (`Entitlement` in `@repo/core`). A member holds it while at least one of their store subscriptions is in a granting state (`active` or `grace`, see Lifecycle) and its product maps to `PREMIUM`. Store product ids map to `PREMIUM` in config (`SUBSCRIPTION_PRODUCTS`, a comma-separated list of App Store / Google Play product ids), never in code, so a project adds or renames products without a code change. A purchase or notification for a product id that is not in the map grants nothing: it is stored for reconciliation and logged as a warning with the store and product id (verify answers `UNKNOWN_PRODUCT`, SUB-7; a notification is acknowledged). Other rules cite SUB-48 or `PREMIUM` instead of naming products. |

## Products

Products are the store products mapped in `SUBSCRIPTION_PRODUCTS` (SUB-48); use the same ids on
App Store and Google Play. All are auto-renewing subscriptions in one subscription group per store
(so a member has at most one active plan per store). Free trial is below.

## Purchase and verification

| Rule | Value |
|---|---|
| SUB-6 | Purchase happens in the mobile app through the store's native sheet (via StoreKit 2 / Play Billing). The web app cannot buy ([Web](/specs/boilerplate/web)). |
| SUB-7 | After a purchase the app sends the receipt to the server: `verifyAppStorePurchase(input: { signedTransaction })` for Apple, `verifyPlayPurchase(input: { productId, purchaseToken })` for Google; both answer `{ subscription }` (the member's plan after the purchase). Only product ids mapped in config are accepted (`UNKNOWN_PRODUCT`, logged, SUB-48); a receipt without the member's `appAccountToken`, or one the store did not sign, is `INVALID_PURCHASE`. Apple: signed transaction (JWS) verified with the App Store Server API. Google: purchase token verified with the Play Developer API (`purchases.subscriptionsv2.get`); the token's product must equal `productId` and its `obfuscatedExternalAccountId` the member id, otherwise `INVALID_PURCHASE` / `PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT`. The server **acknowledges** the Play purchase itself (`purchases.subscriptions.acknowledge`, within Play's 3-day window) once access is recorded, also when the purchase first arrives by RTDN; a failed acknowledge answers `STORE_UNAVAILABLE` so the app retries. The app finishes the transaction **only after** the server confirms. A `linkedPurchaseToken` (upgrade, downgrade, resubscribe) ends the old purchase's entitlement so one stays active. Pending purchases (slow payment methods) grant nothing until Play reports them active. With `APP_ENV=production` an Apple transaction or notification signed for the `Sandbox` environment grants nothing: verify and restore answer `INVALID_PURCHASE`, a sandbox notification or reconciliation result (SUB-12, SUB-14) is acknowledged and ignored, unless `APP_STORE_ACCEPT_SANDBOX=true` (default `false`; set it while App Review tests purchases, which it does in sandbox against the production server). Outside production sandbox is the normal environment. |
| SUB-8 | The server stores the store's `originalTransactionId` / purchase token, unique per store. One store subscription belongs to exactly **one** member (P7.5): presenting a receipt bound to another member returns `PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT` and grants nothing. |
| SUB-9 | A purchase is bound to the account by `appAccountToken` (Apple) / `obfuscatedAccountId` (Google), both set to a per-member UUID at purchase time. |
| SUB-10 | **Restore purchases** is in Settings: `restorePurchases(input: { store, signedTransactions, purchaseTokens })` → `{ subscription }` re-runs SUB-7 for each; transactions that fail or belong to another member are skipped, and it fails only if none could be restored. |
| SUB-11 | The client can never grant an entitlement; only `verifyPurchase` and store server notifications can. |

## Server notifications

Apple handling: `SUBSCRIBED`, `DID_RENEW`, `DID_CHANGE_RENEWAL_STATUS`, `DID_CHANGE_RENEWAL_PREF`, `DID_FAIL_TO_RENEW` (subtype `GRACE_PERIOD` keeps access), `GRACE_PERIOD_EXPIRED`, `EXPIRED`, `REFUND`, `REFUND_REVERSED`, `REVOKE`, `RENEWAL_EXTENDED`; others are stored and acknowledged. `REFUND` and `REVOKE` remove access at once. Production also accepts Sandbox signed data (App Review, TestFlight). Config: `APP_STORE_BUNDLE_ID`, `APP_STORE_ISSUER_ID`, `APP_STORE_KEY_ID`, `APP_STORE_PRIVATE_KEY`, `APP_STORE_ENVIRONMENT`, `APP_STORE_APP_APPLE_ID`, `APP_STORE_ROOT_CERTS`. Google config: `GOOGLE_PLAY_PACKAGE_NAME`, `GOOGLE_PLAY_SERVICE_ACCOUNT` (base64 JSON key), `GOOGLE_PLAY_PUBSUB_AUDIENCE`, `GOOGLE_PLAY_PUBSUB_SERVICE_ACCOUNT_EMAIL`; Play states map as active/cancelled-with-time-left → `active`, in grace → `grace`, on hold and paused → `on_hold`, expired → `expired`. Without API credentials (local development) state comes from the verified signed transaction alone; without root certificates nothing is accepted.

| Rule | Value |
|---|---|
| SUB-12 | Apple: App Store Server Notifications v2 at `POST /webhooks/app-store` (body `{ signedPayload }`; a forged payload gets 401, a processing failure gets 5xx so Apple retries). Google: Real-time Developer Notifications via Pub/Sub push at `/webhooks/google-play`. Both verify signatures/tokens and are idempotent by notification id (Pub/Sub `messageId` for Google). The Pub/Sub push carries a Google-signed JWT: its audience must be `GOOGLE_PLAY_PUBSUB_AUDIENCE` and its email `GOOGLE_PLAY_PUBSUB_SERVICE_ACCOUNT_EMAIL`, else 401 (also when either is unset); a malformed message gets 400, a processing failure 5xx so Pub/Sub retries. Every `subscriptionNotification` re-fetches the subscription (purchased, renewed, recovered, in grace, on hold, paused, cancelled, expired); `SUBSCRIPTION_REVOKED` and `voidedPurchaseNotification` (subscriptions) remove access at once. Notifications for another package name are ignored. |
| SUB-13 | A notification triggers a fresh lookup of the subscription state from the store API; the notification payload itself is never trusted for state. |
| SUB-14 | A reconciliation job runs every 6 h and re-reads every `active`, `grace` and `on_hold` subscription from its store (App Store Server API, Play Developer API), so a missed notification is self-healed. A store outage skips that subscription until the next run. |

## Lifecycle

| Store state | Our status | Entitlement |
|---|---|---|
| Active | `active` | Granted until `expiresAt` |
| Will not renew (cancelled by user) | `active`, `autoRenew=false` | Granted until `expiresAt` |
| Billing retry, in grace period (Apple grace / Google grace) | `grace` | **Kept** for the grace length: Apple 16 days max, Google 7 days (configured in the consoles) |
| Billing retry after grace (Google "on hold") | `on_hold` | **Removed** |
| Expired | `expired` | Removed at `expiresAt` |
| Refunded / revoked | `refunded` | **Removed immediately**, as of the refund notification |
| Plan change (another product in the group) | `active` (new), old `replaced` | `PREMIUM` unchanged; the store prorates or defers the change |

| Rule | Value |
|---|---|
| SUB-15 | Expiry is evaluated lazily at read time (`expiresAt < now` with no grace) and by a job every 15 min that first re-reads the subscription from the store (self-heals a missed renewal), then updates status and emits `subscriptions.started` / `subscriptions.ended` (a member gaining `PREMIUM`, or losing it). Entitlements are cached for at most 5 minutes and never past their end; every change drops the cache. |
| SUB-16 | An in-app banner says "Payment issue — update your payment method" during `grace` and `on_hold`, with a link to the store's subscription page. |
| SUB-17 | A refund or revoke removes the entitlement within 5 minutes of the store notification (P7.4) but does not delete any of the member's data. |
| SUB-18 | A banned member's subscription is not refunded by us; the stores' policies apply. We do not cancel it (only the user or the store can). |

## When an entitlement ends

Features gated on `PREMIUM` stop at once (SUB-4); settings a member chose while subscribed are
kept and apply again on re-subscribe. Nothing the member created is deleted.

## Mobile

| Rule | Value |
|---|---|
| SUB-19 | Purchases use `expo-iap` (dev build, not Expo Go). The paywall is the `/paywall` modal listing the configured products (SUB-48) with localised store prices (best value = longest period), restore, Terms / Privacy links and the stores' auto-renew disclosure. Entry points: any feature answering `ENTITLEMENT_REQUIRED`, and Settings → Subscription. |
| SUB-20 | iOS sets `appAccountToken` and Android `obfuscatedAccountId` to the member id. A listener for the whole signed-in session sends every purchase (new, pending-then-purchased, or replayed on start) to `verifyAppStorePurchase` / `verifyPlayPurchase` and finishes it only after the server confirms. Cancel is silent, pending shows an info note, `PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT` is explained. After success the paywall closes and screens refetch `mySubscription` on focus. |
| SUB-21 | Settings → Subscription shows plan, renew / end date, store, a payment-issue note during `grace`, "Subscribe" without `PREMIUM` (opens the paywall), "Manage subscription" (the API `managementUrl`, else the store's subscriptions page) and "Restore purchases" (`restorePurchases` with the store's current transactions). Analytics: `paywall_viewed`, `purchase_started`, `purchase_failed`, `upsell_viewed`. |

## Web

The web app shows the member's plan status, renewal/expiry date and a note "Manage your
subscription in the app or store you purchased from". No buy, upgrade or cancel
button in the MVP (⏳ Later).

## Free trial

Phase: 🔵 Post-MVP (NOL-82).

Trials are **store-managed introductory offers**; the API never starts one itself.

| Rule | Value |
|---|---|
| SUB-23 | App Store: an introductory offer of type free trial on the subscription group. Google Play: a base-plan offer tagged `trial`. Prices, length and who is eligible are set in App Store Connect / Play Console. |
| SUB-24 | The paywall asks the store whether the member is eligible (StoreKit intro-offer eligibility, Play offer availability) and shows "Try 7 days free" style copy with the store's own period and price only when eligible; otherwise the normal price. The server is not asked. |
| SUB-25 | The server records what the verified transaction says: `StoreTransaction.isTrial` is true when Apple's `offerType` is introductory with `offerDiscountType` FREE_TRIAL, or the Play line item's offer carries the tag `trial`. `offerType` stores `INTRODUCTORY`, `PROMOTIONAL` or `OFFER_CODE` (Apple 1, 2, 3; Play tag `promo`), else null. Both are refreshed on every purchase, notification and reconcile, so the end of the trial (first paid renewal) flips `isTrial` to false. A trial grants `PREMIUM` until `expiresAt`. |
| SUB-26 | `mySubscription` returns `isTrial`; Settings → Subscription says "Free trial, ends on {date}" and the web plan status shows the same. A trial that is cancelled (`autoRenew=false`) simply ends at `expiresAt` (SUB-15). |

## Promo codes

Phase: 🔵 Post-MVP (NOL-82).

Withdrawn: the boilerplate has no store offer-code sheet and no server promo codes.

| Rule | Value |
|---|---|
| SUB-27 | (withdrawn) |
| SUB-28 | (withdrawn) |
| SUB-29 | (withdrawn) |
| SUB-30 | (withdrawn) |

## Invite rewards

Phase: 🔵 Post-MVP (NOL-82).

Withdrawn: the boilerplate has no invite rewards.

| Rule | Value |
|---|---|
| SUB-31 | (withdrawn) |
| SUB-32 | (withdrawn) |
| SUB-33 | (withdrawn) |
| SUB-34 | (withdrawn) |
| SUB-35 | (withdrawn) |
| SUB-36 | (withdrawn) |

## Platinum

Phase: 🔵 Post-MVP (NOL-83).

Withdrawn: the boilerplate has one entitlement (SUB-48), no plan tiers.

| Rule | Value |
|---|---|
| SUB-37 | (withdrawn) |
| SUB-38 | (withdrawn) |
| SUB-39 | (withdrawn) |
| SUB-40 | (withdrawn) |
| SUB-41 | (withdrawn) |

## Consumable packs

Phase: 🔵 Post-MVP (NOL-83).

Withdrawn: the boilerplate sells no consumables and keeps no balance ledger.

| Rule | Value |
|---|---|
| SUB-42 | (withdrawn) |
| SUB-43 | (withdrawn) |
| SUB-44 | (withdrawn) |
| SUB-45 | (withdrawn) |
| SUB-46 | (withdrawn) |
| SUB-47 | (withdrawn) |

## Acceptance

1. After a verified purchase of a mapped product the member has `PREMIUM`; a receipt already linked to another member returns `PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT`.
2. A forged or unsigned notification is rejected with 401 and changes nothing.
3. A refund notification removes `PREMIUM` within 5 minutes (P7.4).
4. Entering grace keeps `PREMIUM`; leaving grace without payment removes it.
5. Expiry at `expiresAt` removes `PREMIUM` with no manual step.
6. A purchase of a product id missing from `SUBSCRIPTION_PRODUCTS` grants nothing and is logged.
7. A verified transaction with a free-trial intro offer has `isTrial = true`; after the first paid renewal it is false.
