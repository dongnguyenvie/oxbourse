---
title: "RB-5 Port files, support and notifications to the Rust API"
id: RB-5
kind: plan
priority: P1
owner:
specs: [ENG-342, APP-15, NTF-1, NTF-7, MKT-1, MKT-7]
mode: coordinated
planBranch: plan/rb-3
created: 2026-11-07
order: 5
updated: "2026-11-08"
---

# RB-5 Port files, support and notifications to the Rust API

## Overview

Port three infrastructure-facing modules of the Go API to `apps/rust-api`: `files` (presigned uploads,
confirmation, orphan cleanup), `support` (member requests with screenshots, staff queue, mail) and
`notifications` (push tokens, preferences, push delivery and receipts, marketing email consent,
unsubscribe, provider webhooks, campaigns). Chats, photos and support need files; chats and every member
event need notifications. Starts after RB-3; runs beside RB-4 and RB-6; RB-7 waits for it.

## Spec

- Files and uploads: ENG-342 (upload flow), `app-settings.md` support (APP-15..20).
- `notifications.md`: delivery (NTF-1..6), tokens (NTF-7..12), settings (NTF-13..15).
- `notifications.md` marketing email: consent (MKT-1..6), campaigns (MKT-7..13), unsubscribe and
  suppression (MKT-14..20).
- Engineering: ENG-580..599, ENG-567, ENG-570, ENG-441; push component `rb_infra_push`, mail
  `rb_infra_mailer`, storage `rb_infra_storage` (on master).
- No spec phase: a gap found is written into the spec in the same commit (ENG-531).

## Design

**Crates** (`pnpm gen rust:module files|support|notifications`): `rb_mod_files` + `rb_mod_files_port`
(upload DTOs, `FileRef`), `rb_mod_support` (no port in Go), `rb_mod_notifications` +
`rb_mod_notifications_port` (push request DTOs other modules send, topics). Registration one file each in
`crates/app/src/modules/`.

**files.** Presigned upload through `deps.storage` with the Go key layout, content-type and size limits from
`packages/core` (ENG-342); confirm checks the object (HEAD) and moves it to `confirmed`; `FilesProvider`
(attach, release, read URL, get) for support (RB-5.2), chats and photos (RB-7) and users export; job
`files.cleanup-orphans` (cron as Go).

**support.** Member submits a request (optional screenshot through files), staff list / read / close
(`admin-support`, `AdminAuth` of RB-3.1, RBAC as Go; audit through RB-4.2 if merged, else no-op
`TODO(RB-4.2)`), mail job `support.mail`. Reads the member through the users `support_reads` provider
(RB-3.9).

**notifications.** Design-heavy part (opus): push tokens (register / unregister, stale purge), preferences
gate per category (`push_gate.go`), the push queue (`notifications.push`, 5 attempts, 10 s backoff as Go),
receipts (`notifications.receipts`), listeners on `auth.signedOut`, `auth.signedOutEverywhere`
(drop the session's token), `users.deleted`, `users.purged` (drop rows); the `chats.messageSent` listener
is added by RB-7.4 (`pnpm gen rust:event chats messageSent --listen notifications`). Marketing email: consent
with history, signed unsubscribe link (`/email/unsubscribe`, outside OpenAPI), provider events
(`/email/events`, `/email/events/ses` with SNS signature check) feeding `email_suppressions`; campaigns
(`admin-notifications`): audience, preview, test send, schedule, cancel; jobs `marketing.dispatch` (1 h
timeout) and `marketing.send`.

**Webhooks outside OpenAPI.** Go mounts the email webhooks on the plain router; Rust mounts them on the
module router without `#[utoipa::path]`, so `check:rust-contract` ignores them like Go's `check:openapi`;
tests B cover them.

**Tables** (goose): files `files`; support `support_requests`; notifications `push_tokens`,
`notification_preferences`, `marketing_consents`, `marketing_consent_events`, `email_suppressions`,
`campaigns`, `campaign_deliveries`.

## Sizing

| Unit | Go size | Ops | Tables | Jobs / listeners | Phase |
|---|---|---|---|---|---|
| files | ~1.0k | 2 (createPresignedUpload, confirmFileUpload) | files | files.cleanup-orphans | RB-5.1 |
| support (member + staff) | ~1.2k | 6 (3 support, 3 admin-support) | support_requests | support.mail | RB-5.2 |
| notifications core: tokens, preferences, push, receipts, listeners | ~1.6k | 4 (register / unregisterPushToken, notificationPreferences, updateNotificationPreferences) | push_tokens, notification_preferences | notifications.push, notifications.receipts, notifications.purge-stale-tokens; 4 listeners | RB-5.3 |
| marketing consent, unsubscribe, email webhooks | ~0.9k | 3 (marketingEmailConsent, setMarketingEmailOptIn, unsubscribeMarketingEmail) + 3 webhooks | marketing_consents, marketing_consent_events, email_suppressions | — | RB-5.4 |
| campaigns (staff) + marketing jobs | ~1.4k | 9 (admin-notifications) | campaigns, campaign_deliveries | marketing.dispatch, marketing.send | RB-5.5 |
| Tests A / B / C | — | 24 ops + 3 webhooks | 10 tables | 7 jobs, 4 listeners | RB-5.6..8 |

Waves: RB-5.1, RB-5.3 → RB-5.2, RB-5.4 → RB-5.5 → RB-5.6, RB-5.7 → RB-5.8.

## Decisions

- 2026-11-07 (owner brief): one plan for files, support, notifications; coordinated on `plan/rb-5`; blocked
  by RB-3.12; runs beside RB-4 and RB-6; RB-7 waits for RB-5.8. Model opus for the notifications core.
- 2026-11-07: staff operations of support and notifications are ported here with their modules (Go keeps
  them there), not in RB-4. They take `AdminAuth` (RB-3.1); until RB-4.1 binds the validator they answer 401.
  Audit and admin reads adapt to RB-4.2 / RB-4.4 when merged on the base, else no-op `TODO(RB-4.2)` /
  `TODO(RB-4.4)`.
- 2026-11-07: device push tokens belong to notifications (Go `registerPushToken`), not auth (brief wording).
- 2026-11-07: the `chats.messageSent` listener of notifications is written by RB-7.4 (the topic does not exist
  before chats); RB-5.3 builds the push request API it calls.
- 2026-11-07: adapter rule of RB-3 *Decisions*. RB-5.1 replaces `TODO(RB-5.1)` and RB-5.3 replaces
  `TODO(RB-5.3)` left by RB-3 / RB-4 (users exports, admin metrics / reads).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [RB-5.1](./phase-01-module-files-presigned-uploads-confirmation-orphan) | Module files: presigned uploads, confirmation, orphan cleanup, files provider | rust | sonnet | no | — |
| [RB-5.2](./phase-02-module-support-member-requests-screenshots-staff) | Module support: member requests, screenshots, staff queue, support mail | rust | sonnet | no | RB-5.1 |
| [RB-5.3](./phase-03-module-notifications-core-push-tokens-preferences) | Module notifications core: push tokens, preferences, push delivery, receipts, listeners | rust | opus | no | — |
| [RB-5.4](./phase-04-module-notifications-marketing-email-consent-unsubscribe) | Module notifications: marketing email consent, unsubscribe, email webhooks | rust | sonnet | no | RB-5.3 |
| [RB-5.5](./phase-05-module-notifications-campaigns-staff-and-marketing) | Module notifications: campaigns (staff) and marketing jobs | rust | sonnet | no | RB-5.4 |
| [RB-5.6](./phase-06-tests-a-files-support-notifications-contract) | Tests A: files, support, notifications contract parity, repositories on Postgres | test | sonnet | no | RB-5.1, RB-5.2, RB-5.3, RB-5.4, RB-5.5, RB-5.9 |
| [RB-5.7](./phase-07-tests-b-uploads-push-delivery-webhooks) | Tests B: uploads, push delivery, webhooks, campaign jobs, listeners | test | sonnet | no | RB-5.1, RB-5.2, RB-5.3, RB-5.4, RB-5.5, RB-5.10, RB-5.11 |
| [RB-5.8](./phase-08-tests-c-close-rb-5-adapters) | Tests C: close RB-5, adapters, boot, success criteria | test | haiku | no | RB-5.6, RB-5.7 |
| [RB-5.9](./phase-09-fix-align-notifications-and-support-operations) | Fix: Align notifications and support operations with the Go contract | rust | sonnet | no | — |
| [RB-5.10](./phase-10-fix-rb-app-boot-test-and) | Fix: rb_app boot test and appconfig router_operations fail on the merged plan | rust | sonnet | no | — |
| [RB-5.11](./phase-11-fix-campaign-scheduled-for-now-is) | Fix: Campaign scheduled for now is never dispatched | rust | haiku | no | — |
| [RB-5.12](./phase-12-tests-d-remaining-unit-stubs-of) | Tests D: remaining unit stubs of notifications, support and files | test | sonnet | no | RB-5.11 |
<!-- phases:end -->

## Success criteria

- [ ] The 24 operations of tags `files`, `support`, `admin-support`, `notifications`,
      `admin-notifications` are served equal to Go (`pnpm check:rust-contract`, `go_parity`).
- [ ] The three email webhooks accept the same requests as Go (signed unsubscribe link, provider events,
      SNS with signature check) and write the same rows (MKT-14..20).
- [ ] Push: a registered token receives a push through `rb_infra_push` gated by preferences; receipts and
      stale purge as Go (NTF-1..15).
- [ ] The seven jobs run on the Rust worker with the Go names, retries and schedules; the four listeners
      consume the users / auth topics from the outbox (ENG-588, ENG-589).
- [ ] Repositories pass on a goose-migrated Postgres; `pnpm gates:rust`, `pnpm typecheck:all` green.

## Out of scope

- Chat push content (RB-7.4 listener). Admin console UI (unchanged).

## Open questions

- None at dispatch.
