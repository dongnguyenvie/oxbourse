---
title: RB-7 Port the demo modules and store verification to the Rust API
id: RB-7
kind: plan
priority: P1
owner:
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
mode: coordinated
planBranch: plan/rb-3
created: 2026-11-07
order: 7
updated: "2026-11-08"
---

# RB-7 Port the demo modules and store verification to the Rust API

## Overview

Port the demo modules of the Go API to `apps/rust-api`: `safety` (blocks, reports, flags, auto-hide),
`photos`, `chats` (conversations, messages, unsend, typing, viewing, unread, retention), `moderation`
(actions, ban list, notices, appeals, staff queues, claims, flags, reports) and `subscriptions` (App Store and
Google Play purchases, store notifications, entitlements), plus the infra crate `rb_infra_storeverify` (App
Store Server API and Google Play Developer API lookups). After this plan every Go operation has a Rust twin
and RB-2 can switch the clients. Starts after RB-3 (members, guard) and RB-5 (files, notifications).

## Spec

- `safety.md`: block (SAF-1..8), auto-hide (SAF-18..23), API (SAF-33..41).
- `photos.md`: PHO-1..12. `chat.md`: CHA-1..127 (unsend CHA-90..94, rate limits CHA-30..126, retention
  CHA-27 / CHA-93).
- `moderation.md`: queues (MOD-12..15), actions (MOD-16..35), ban list (MOD-20..24), audit (MOD-25..28),
  notices (MOD-36..38), appeals (MOD-80..90); `accounts.md` ban list on sign-in (ACC-70..74).
- `subscriptions.md`: purchase (SUB-6..11), store notifications (SUB-12..14), lifecycle (SUB-15..18);
  SUMMARY.md principle 7 (money only through the stores).
- Engineering: ENG-580..599, ENG-587 (components), ENG-342 (uploads), ENG-567, ENG-570, ENG-441.
- No spec phase: a gap found is written into the spec in the same commit (ENG-531).

## Design

**Crates.** `pnpm gen rust:module safety|photos|chats|moderation|subscriptions` (+ `<m>_port` with the
first event or by hand); `pnpm gen rust:component storeverify appstore` then `… storeverify googleplay` →
`crates/infra/storeverify` (`rb_infra_storeverify`): trait `StoreVerifier::lookup(original_transaction_id,
env)` as Go `component/storeverify`, drivers behind cargo features `appstore` (JWS verification with the
Apple root chain, App Store Server API with an ES256 JWT) and `googleplay` (service-account OAuth,
purchases.subscriptionsv2), a `fake` driver, and the `contract` suite every driver passes. Config with the Go
env names (`APP_STORE_BUNDLE_ID`, `APP_STORE_ISSUER_ID`, `APP_STORE_KEY_ID`, `APP_STORE_PRIVATE_KEY`,
`APP_STORE_ENVIRONMENT`, `APP_STORE_APP_APPLE_ID`, the Google Play ones).

**Order** (Go port imports): safety ← users; photos ← files, users; chats ← safety, files, realtime, users,
admin, notifications (listener); moderation ← safety, admin, users; subscriptions ← users, admin,
storeverify. Hence: wave 1 storeverify, safety, photos; wave 2 chats A, moderation A; wave 3 chats B,
moderation B, subscriptions.

**Replacing no-ops** (adapter rule of RB-3 *Decisions*): safety (RB-7.2) replaces `TODO(RB-7.2)` in users
reads / exports and admin; photos (RB-7.3) replaces `TODO(RB-7.3)` (users first photo URLs, exports,
metrics); chats B (RB-7.5) the exports / metrics slots; moderation A (RB-7.6) the auth ban list and appeals,
admin moderation reads, and adds the realtime `moderation.actionTaken` listener; subscriptions (RB-7.8) the
auth / users / admin slots.

**Cross-module listeners** added here: `chats.messageSent` → notifications (RB-7.4, `--listen
notifications`), `moderation.actionTaken` → realtime (RB-7.6), `users.purged` → safety, subscriptions,
chats, photos as Go.

**Webhooks outside OpenAPI**: `POST /webhooks/app-store` (signed JWS notifications v2) and
`POST /webhooks/google-play` (Pub/Sub push, token check) as Go; ignored by `check:rust-contract`, covered by
tests B.

**Tables** (goose): safety `blocks`, `reports`, `report_snapshots`, `user_flags`; photos `photos`; chats
`conversations`, `conversation_members`, `messages`; moderation `moderation_actions`, `ban_entries`,
`ban_appeals`, `moderation_claims`; subscriptions `store_transactions`, `entitlements`,
`store_notifications`.

## Sizing

| Unit | Go size | Ops | Tables | Jobs / events | Phase |
|---|---|---|---|---|---|
| `rb_infra_storeverify` (App Store, Google Play, fake) | ~0.6k (component) | — | — | — | RB-7.1 |
| safety | ~2.1k | 2 (blockUser, reportUser) | blocks, reports, report_snapshots, user_flags | safety.autoHidden, blocked, flagged, reported; listens users.purged | RB-7.2 |
| photos | ~1.5k | 6 (memberPhotos, myPhotos, confirmPhotoUpload, reorderPhotos, createPhotoUpload, deletePhoto) | photos | listens users.purged | RB-7.3 |
| chats A: conversations, messages, send, unsend, uploads | ~2k | 7 (conversations, createConversation, conversation, messages, sendMessage, unsendMessage, createChatPhotoUpload) | conversations, conversation_members, messages | chats.conversationOpened, messageSent, photoPending; notifications listener | RB-7.4 |
| chats B: read, typing, viewing, unread, retention, export, admin counts | ~1.4k | 4 (markConversationRead, setTyping, setConversationViewing, unreadSummary) | same | housekeeping.chats-retention (0 3 * * *) | RB-7.5 |
| moderation A: actions, ban list, notices, appeals, suspensions | ~2.4k | 10 (3 member + adminModerateUser, adminModerationActions, adminBanEntries, adminAddBanEntry, adminRemoveBanEntry, adminAppealQueue, adminDecideBanAppeal) | moderation_actions, ban_entries, ban_appeals | end-suspension, sweep-suspension; moderation.actionTaken | RB-7.6 |
| moderation B: queues, claims, flags, reports | ~2.1k | 8 (adminClaimQueueItem, adminReleaseQueueItem, adminModerationQueueCounts, adminFlagQueue, adminDismissFlag, adminReportQueue, adminReport, adminResolveReport) | moderation_claims (+ safety reads) | sweep-claims | RB-7.7 |
| subscriptions | ~2.3k | 5 + 2 webhooks | store_transactions, entitlements, store_notifications | expiry-sweep, reconcile; subscriptions.started, ended; listens users.purged | RB-7.8 |
| Tests A / B / C | — | 42 ops + 2 webhooks | 15 tables | 6 jobs, 10 topics | RB-7.9..11 |

Waves: RB-7.1, RB-7.2, RB-7.3 → RB-7.4, RB-7.6 → RB-7.5, RB-7.7, RB-7.8 → RB-7.9, RB-7.10 → RB-7.11.

## Decisions

- 2026-11-07 (owner brief): one plan for the demo modules and `rb_infra_storeverify`; subscriptions and
  storeverify in separate phases, opus for both; coordinated on `plan/rb-7`; first wave blocked by RB-3.12 and
  RB-5.8.
- 2026-11-07: chats and moderation are each split into two phases (Go 3.4k and 4.5k lines, 11 and 18
  operations): one sitting per phase; the split is by use case files, A before B.
- 2026-11-07: staff operations of moderation (`admin-moderation`) are ported here with the module, not in RB-4.
  RB-4 is not a blocker of RB-7: audit and staff-name reads adapt to RB-4.2 / RB-4.4 when merged on the base,
  else no-op `TODO(RB-4.2)` / `TODO(RB-4.4)` (RB-7.11 checks they are replaced once RB-4 is merged).
- 2026-11-07: RB-6 is not a blocker either: chats publish through `rb_infra_realtime` directly with the catalog
  names; if `rb_mod_realtime_port` (RB-6.1) is on the base, its names are used, else the names are copied and a
  `TODO(RB-6.1)` marks them.
- 2026-11-07: no payment-processor code (SUMMARY.md principle 7); `rb_infra_storeverify` only reads store state.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [RB-7.1](./phase-01-crate-rb-infra-storeverify-app-store) | Crate rb_infra_storeverify: App Store and Google Play lookups, fake driver, contract suite | rust | opus | no | — |
| [RB-7.2](./phase-02-module-safety-blocks-reports-flags-auto) | Module safety: blocks, reports, flags, auto-hide, safety events | rust | sonnet | no | RB-5.3 |
| [RB-7.3](./phase-03-module-photos-uploads-gallery-reorder-delete) | Module photos: uploads, gallery, reorder, delete | rust | sonnet | no | RB-5.1 |
| [RB-7.4](./phase-04-module-chats-a-conversations-messages-send) | Module chats A: conversations, messages, send, unsend, chat photo uploads | rust | sonnet | no | RB-7.2 |
| [RB-7.5](./phase-05-module-chats-b-read-state-typing) | Module chats B: read state, typing, viewing, unread summary, retention, export, admin counts | rust | sonnet | no | RB-7.4 |
| [RB-7.6](./phase-06-module-moderation-a-actions-ban-list) | Module moderation A: actions, ban list, notices, appeals, suspension jobs | rust | sonnet | no | RB-7.2 |
| [RB-7.7](./phase-07-module-moderation-b-staff-queues-claims) | Module moderation B: staff queues, claims, flags, reports | rust | sonnet | no | RB-7.6 |
| [RB-7.8](./phase-08-module-subscriptions-purchases-store-notifications-entitleme) | Module subscriptions: purchases, store notifications, entitlements, reconcile | rust | opus | no | RB-7.1 |
| [RB-7.9](./phase-09-tests-a-demo-modules-contract-parity) | Tests A: demo modules contract parity with Go, repositories on Postgres | test | sonnet | no | RB-7.1, RB-7.2, RB-7.3, RB-7.4, RB-7.5, RB-7.6, RB-7.7, RB-7.8, RB-7.12 |
| [RB-7.10](./phase-10-tests-b-chat-moderation-and-subscription) | Tests B: chat, moderation and subscription flows, jobs, events, store drivers | test | sonnet | no | RB-7.1, RB-7.2, RB-7.3, RB-7.4, RB-7.5, RB-7.6, RB-7.7, RB-7.8, RB-7.13 |
| [RB-7.11](./phase-11-tests-c-close-rb-7-and) | Tests C: close RB-7 and cross-check the whole port | test | sonnet | no | RB-7.9, RB-7.10, RB-7.21 |
| [RB-7.12](./phase-12-fix-match-go-schemas-for-reportdetail) | Fix: Match Go schemas for ReportDetail, Evidence, FlagItem | rust | sonnet | no | — |
| [RB-7.13](./phase-13-fix-gates-rust-red-on-plan) | Fix: gates:rust red on plan/rb-3: OkAckOutputBody import and pubsub clippy | rust | haiku | no | — |
| [RB-7.14](./phase-14-tests-d-remaining-stubs-of-safety) | Tests D: remaining stubs of safety, photos, chats, moderation, subscriptions and storeverify | test | sonnet | no | RB-7.12 |
| [RB-7.15](./phase-15-tests-e-safety-and-photos-unit) | Tests E: safety and photos unit stubs with in-memory harness | test | sonnet | no | RB-7.12, RB-7.19 |
| [RB-7.16](./phase-16-tests-f-chats-unit-stubs-with) | Tests F: chats unit stubs with in-memory harness | test | sonnet | no | RB-7.12 |
| [RB-7.17](./phase-17-tests-g-moderation-unit-stubs-with) | Tests G: moderation unit stubs with in-memory harness | test | sonnet | no | RB-7.12 |
| [RB-7.18](./phase-18-tests-h-subscriptions-unit-stubs-with) | Tests H: subscriptions unit stubs with in-memory harness | test | sonnet | no | RB-7.12, RB-7.20 |
| [RB-7.19](./phase-19-fix-gates-rust-red-storeverify-fixtures) | Fix: gates:rust red: storeverify fixtures gitignored and pubsub dead code | rust | haiku | no | — |
| [RB-7.20](./phase-20-fix-expiry-sweep-publishes-subscriptions-ended) | Fix: Expiry sweep publishes subscriptions.ended | rust | haiku | no | — |
| [RB-7.21](./phase-21-fix-replace-remaining-todo-rb-7) | Fix: Replace remaining TODO(RB-7.x) adapter no-ops | rust | haiku | no | — |
<!-- phases:end -->

## Success criteria

- [x] The 42 operations of tags `safety`, `photos`, `chats`, `moderation`, `admin-moderation`,
      `subscriptions` are served equal to Go (`pnpm check:rust-contract`, `go_parity`); after RB-3..RB-7 the
      contract check reports every Go operation served.
- [x] `rb_infra_storeverify` passes its contract suite with the fake driver; the App Store and Google Play
      drivers verify recorded signed payloads (SUB-6..14).
- [x] The store webhooks accept the same requests as Go and apply the same entitlement changes (SUB-12..18).
- [x] Jobs (`housekeeping.chats-retention`, moderation `end-suspension`, `sweep-suspension`, `sweep-claims`,
      `subscriptions.expiry-sweep`, `subscriptions.reconcile`) run with Go names and schedules; the topics are
      published through the outbox and the cross-module listeners run (ENG-588, ENG-589).
- [x] No `TODO(RB-` adapter left that names a done phase; `pnpm gates:rust`, `pnpm typecheck:all` green.

## Out of scope

- Client changes (RB-2). Payment processors (none by design).

## Open questions

- None at dispatch.
