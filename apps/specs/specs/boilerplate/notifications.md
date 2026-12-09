---
title: Notifications
description: Push notifications for new chat messages — Expo push tokens per device, deep links, per-type settings and the quiet rules — plus opt-in marketing email with one-click unsubscribe.
order: 21
prefixes: [NTF, MKT]
covers: '`NTF`: push for chat messages, Expo tokens, deep links, per-type settings, quiet rules. `MKT`: marketing email (consent, campaigns, unsubscribe)'
---

# Notifications

Phase: 🟢 MVP; [Marketing email](#marketing-email) is post-MVP. In-app, the badge counts
and the chat list are the source of truth; push is a nudge. A new type is a row in
[Types](#types) with its own toggle (NTF-13).

## Types

| Type key | Trigger | Recipient | Title / body (EN) | Deep link |
|---|---|---|---|---|
| `new_message` | A message is stored in an open conversation ([Chat](/specs/boilerplate/chat)) | The other member | "{name}" / text preview (first 80 chars) or "📷 Photo" | `boilerplate://chats/{conversationId}` |

Texts exist in EN and VI, chosen by the receiver's app language
([App settings](/specs/boilerplate/app-settings)).

## Delivery rules

| Rule | Value |
|---|---|
| NTF-1 | Delivered through the Expo push service; one queue job per notification, retried up to 3 times with backoff. |
| NTF-2 | `new_message` is sent only if the recipient is not viewing that conversation (`setConversationViewing`, CHA-121). |
| NTF-3 | Message pushes in the same conversation within 60 s are collapsed into one notification ("{name} sent 3 messages") using a collapse id. |
| NTF-4 | (withdrawn) |
| NTF-5 | iOS badge = total unread across open conversations (see [Chat](/specs/boilerplate/chat) CHA-20, each conversation counted up to 100), set in every push and cleared by the app when it reads them. |
| NTF-6 | Push content never contains a phone number, email or location. |

## Devices and tokens

| Rule | Value |
|---|---|
| NTF-7 | The app registers an Expo push token with `registerPushToken(input: { token, deviceId, platform })` after sign-in and after the OS permission is granted. |
| NTF-8 | One row per (member, deviceId). Re-registering updates the token and `lastSeenAt`. |
| NTF-9 | Sign-out on a device deletes that device's token; "sign out everywhere" deletes all. Deleting the account deletes all tokens. |
| NTF-10 | When Expo reports `DeviceNotRegistered` for a token, the token is deleted. Tokens not seen for 90 days are purged. |
| NTF-11 | The OS permission prompt is asked after onboarding finishes (not at launch), with a pre-prompt explaining why. If denied, Settings shows a link to the OS settings. |
| NTF-12 | Web has no push in the MVP; the web app relies on live realtime events only. |

## Settings

| Rule | Value |
|---|---|
| NTF-13 | Per-type toggles, one per type of [Types](#types): `newMessage`, default **on**. A new type adds its own toggle, default on. Stored server-side per member, so they apply to every device. |
| NTF-14 | The server checks the toggle at send time; a type switched off sends nothing. In-app badges and lists are unaffected. |
| NTF-15 | There is no per-conversation mute in the MVP (⏳ Later). |

## Quiet rules

No push is sent when any of these is true (checked at send time, not enqueue time):

1. The two members have a block between them in either direction (principle 2).
2. The conversation is `closed`.
3. The sender or the recipient is suspended, banned or deleted (hidden members keep their chats, so their message pushes still go out).
4. The recipient switched that type off (NTF-14).
5. The recipient has no token.

A skipped push is not an error and is not retried. Nobody learns that a push was
suppressed (principle 3).

## Deep links

| Rule | Value |
|---|---|
| NTF-16 | Tapping a push opens the target from a cold start, background or foreground. If the target is no longer valid (conversation closed, blocked), the app opens the chat list and shows nothing about why (P3.1). |
| NTF-17 | A link requires a signed-in session; otherwise the app signs in first and then continues to the target. |
| NTF-18 | Web uses the same targets as paths: `/app/chats/{id}`. |
| NTF-27 | (withdrawn) |

## API

Member operations (`MemberAuth`). Code: `apps/rust-api/crates/modules/notifications`, jobs on its `notifications` lane.

| Operation | Behaviour |
|---|---|
| `registerPushToken(input: { token, deviceId, platform })` → `{ ok }` | Upsert on (member, deviceId). The token must be an Expo push token (`INVALID_PUSH_TOKEN` otherwise). A token already held by another member or device is moved to this one. Stores the member's language for the row and clears `disabledAt`. |
| `unregisterPushToken(input: { token })` → `{ ok }` | Deletes the member's row for that token. |
| `notificationPreferences` / `updateNotificationPreferences(input)` → `{ preferences }` | Reads / changes the NTF-13 toggles (`newMessage`); a member with no row has all on. |

Implementation choices (not spelled out above):

- The trigger is `chats.messageSent`. Every quiet rule is applied when the job runs. Block checks go through the `BlockChecker` consumer trait of ENG-583.
- `data` is `{ type, conversationId?, url }`; `url` is the deep link of the Types table. Android channel id: `messages`.
- Collapsing (NTF-3) uses Expo `collapseId` = conversation id plus a 60 s counter that switches the text to "{name} sent {n} messages".
- Sign-out, revoking one session, sign-out everywhere, account deletion and purge delete tokens (auth emits `auth.signedOut` / `auth.signedOutEverywhere`). `DeviceNotRegistered` (ticket or receipt, receipts read 15 minutes after sending) sets `disabledAt`, which stops sends until the app registers again; a daily job deletes rows not seen for 90 days.
- Failed sends are retried by the queue (3 attempts, exponential backoff).

## Mobile app

Code: `apps/mobile/src/features/notifications`, settings screen `app/settings/notifications.tsx`
(Settings → Notifications), link rewriting `app/+native-intent.tsx`.

| Rule | Value |
|---|---|
| NTF-19 | Pre-prompt (NTF-11): a full-screen explainer shown once per install, the first time a member who finished onboarding lands on the signed-in home (the Members screen, ACC-195) while the OS has not been asked. "Turn on notifications" opens the OS prompt; "Not now" closes it. Each outcome sends `push_permission_result` (`granted`, `denied`, `skipped`). |
| NTF-20 | Registration (NTF-7): with the permission granted, the app sends `getExpoPushTokenAsync({ projectId })` (EAS project id from `extra.eas.projectId`, env `EAS_PROJECT_ID`) with its device id on start, on sign-in, on a token change and when it returns to the foreground (which also refreshes `lastSeenAt`). Simulators and builds without a project id skip push. |
| NTF-21 | Sign-out on this device calls `unregisterPushToken` before the session is revoked, clears the badge and dismisses delivered notifications. |
| NTF-22 | Android channel `messages` (high importance, name in the app language) is created at start, before any prompt. |
| NTF-23 | In the foreground a push is shown as a banner, except a message push for the conversation on screen, which shows nothing (NTF-2 is the server side of this). |
| NTF-24 | Tapping a push opens `data.url` (falling back to the ids, then to the chat list); a `boilerplate://` link opened from another app goes to the same targets. `chats/<id>` opens the conversation. Signed out, in consent or in onboarding, the target is kept and opened once the member reaches the tabs (NTF-17). |
| NTF-25 | The badge is cleared when the Chat tab is shown. |
| NTF-26 | Settings shows one toggle per type (NTF-13), saved at once and switched back if the save fails. When the OS permission is denied a banner offers "Open settings"; when it was never asked, "Turn on". |

## Marketing email

Phase: 🔵 Post-MVP (NOL-81). Re-engagement and product news by email, **only** to members who
opted in. Transactional mail (sign-in codes, email change, data export, support) is not
marketing and ignores everything below.

### Consent

| Rule | Value |
|---|---|
| MKT-1 | One consent, `marketingEmailOptIn`, **off by default**. A member with no consent row is opted out. |
| MKT-2 | Wording (EN): "Email me tips, news and offers from Boilerplate. You can unsubscribe at any time." (VI): "Gửi cho tôi mẹo, tin tức và ưu đãi từ Boilerplate qua email. Bạn có thể hủy đăng ký bất cứ lúc nào." The same sentence is used on every surface. |
| MKT-3 | Every change is recorded with time and source: `SETTINGS`, `ONBOARDING`, `UNSUBSCRIBE_LINK`, `ONE_CLICK` (List-Unsubscribe-Post), `BOUNCE`, `COMPLAINT`. The current state is one row per member; each change also appends a history row (with IP and user agent when a request caused it). |
| MKT-4 | Surfaces: a switch in Settings (mobile: Settings → Notifications → Email; web: Settings → Email), saved at once and switched back if the save fails; and an optional, unticked checkbox on the last onboarding step (source `ONBOARDING`, sent only when ticked). |
| MKT-5 | Opting in again after a bounce or complaint is allowed in Settings, but the address stays suppressed (MKT-14) until the member changes their email. |
| MKT-6 | Account deletion stops all marketing at once (deleted members are never in a segment); the purge deletes the consent rows and deliveries. |

### Campaigns

A campaign is one email sent once to one segment. Admins with `campaign:write` manage
them at `/admin/campaigns`.

| Rule | Value |
|---|---|
| MKT-7 | Fields: internal name; subject, preview line and body for **EN and VI** (both required); optional button label (EN / VI) + URL (http(s)); segment; scheduled time. The body is plain text, blank line = new paragraph; no HTML, no images, no merge fields except `{firstName}` (falls back to "there" / "bạn"). |
| MKT-8 | Segments: `ALL_OPTED_IN`; `INACTIVE_14_DAYS` / `INACTIVE_30_DAYS` (onboarded, last active, or onboarding finish when never seen, longer ago than that); `ONBOARDING_UNFINISHED` (still in onboarding, signed up more than 24 h ago). Every segment is intersected with the eligible audience (MKT-9). The admin page shows the current audience size. |
| MKT-9 | Eligible: opted in (MKT-1), status `ONBOARDING`, `ACTIVE` or `HIDDEN` (never suspended, banned or deleted), a real address (not `.invalid`), address not suppressed, not a demo account. Checked when the campaign is dispatched **and** again for each email when it is sent. |
| MKT-10 | Frequency cap: at most **1 marketing email per member per 7 days** across all campaigns. A member over the cap is skipped for that campaign (not delayed) and counted as skipped. |
| MKT-11 | States: `DRAFT` → `SCHEDULED` → `SENDING` → `SENT`. Only a draft can be edited. Cancel on a scheduled campaign takes it back to `DRAFT` (to edit or reschedule); cancel on a draft ends it as `CANCELLED`. A campaign that started sending cannot be cancelled. Scheduling needs a time from now to 30 days ahead; "send now" is a schedule for now. |
| MKT-12 | Sending: a delayed job (`marketing` lane) fires at the scheduled time, builds the recipient list once (one delivery row per member, so a retry never mails twice) and queues one send job per member, throttled to 10 emails per second. Each email is in the member's app language. |
| MKT-13 | Test send: renders the campaign in EN or VI and mails it to the signed-in admin's own address, subject prefixed `[TEST]`, with a working but inert unsubscribe link (it changes nothing). It does not count toward caps or stats. Preview shows the same rendering in the page. |

### Unsubscribe and provider

| Rule | Value |
|---|---|
| MKT-14 | Every marketing email carries `List-Unsubscribe: <{api}/v1/email/unsubscribe?token=…>` and `List-Unsubscribe-Post: List-Unsubscribe=One-Click` (RFC 8058). A `POST` there opts the member out (source `ONE_CLICK`) without sign-in and answers 200 with an empty body. |
| MKT-15 | The footer link opens the public web page `/unsubscribe?token=…` (`/vi/unsubscribe` in VI). It works signed out; it shows "Unsubscribe from Boilerplate marketing emails?" with a button, so link scanners that prefetch the page change nothing. Confirming opts out (source `UNSUBSCRIBE_LINK`) and shows that transactional email (sign-in codes) still arrives, with a way back to the app. A bad token shows "This link is not valid" and nothing else. |
| MKT-16 | The token is `base64url(userId).base64url(HMAC-SHA256(userId, MARKETING_UNSUBSCRIBE_SECRET))`. It never expires (old emails must keep working) and says nothing about the member except the id. Unsubscribing twice is fine. |
| MKT-17 | Provider: the same SMTP transport as transactional mail (`component/mailer`, Mailpit in dev), from `MARKETING_MAIL_FROM` (falls back to `MAIL_FROM`). Provider events arrive at `POST /v1/email/events` with header `x-email-webhook-secret: EMAIL_WEBHOOK_SECRET`, body `{ type: 'bounce' | 'complaint' | 'open', email?, messageId? }` (one event or an array); a provider-specific adapter maps its payload to this shape. |
| MKT-18 | A hard bounce or a complaint suppresses the address (stored as a SHA-256 hash, kept after the purge so a re-sign-up with the same address stays suppressed until it opts in from a new address) and opts the member out (source `BOUNCE` / `COMPLAINT`). `open` sets `openedAt` on the delivery once; the campaign shows sent, skipped, failed and opened counts. Opened is shown as "not reported" when the provider sends no open events. |
| MKT-19 | Every admin action on a campaign is audited: `campaign.create`, `campaign.update`, `campaign.test_send`, `campaign.schedule`, `campaign.cancel` (entity `Campaign`). |
| MKT-20 | Amazon SES adapter (the SMTP transport points at SES in production): SES publishes bounce, complaint and open events to an SNS topic subscribed over HTTPS to `POST /v1/email/events/ses`. The API accepts only topics listed in `SES_SNS_TOPIC_ARNS` (empty = endpoint off, 401) and verifies the SNS signature (versions 1 and 2) with the AWS signing certificate (`https://sns.<region>.amazonaws.com/…pem`, cached). A `SubscriptionConfirmation` is confirmed by fetching its `SubscribeURL` (SNS host only). A `Notification` carrying an SES event (`eventType` for configuration-set events, `notificationType` for identity notifications) maps to MKT-17: `Bounce` with `bounceType = Permanent` → one `bounce` per bounced recipient (transient bounces are ignored), `Complaint` → one `complaint` per complained recipient, `Open` → `open` with `messageId` = `mail.commonHeaders.messageId` (the SMTP Message-ID stored on the delivery). Other events are acknowledged and ignored. Enable "Include original headers" on the identity notification or use a configuration set so `commonHeaders` is present. |

### API

Every operation takes one `input` and returns a named payload (ENG-58..61).
Member (`MemberAuth`): `marketingEmailConsent` → `{ consent { optIn, changedAt, source } }`;
`setMarketingEmailOptIn(input: { optIn, source: SETTINGS | ONBOARDING })` → `{ consent }`. Public:
`unsubscribeMarketingEmail(input: { token })` → `{ ok }` (`INVALID_UNSUBSCRIBE_TOKEN` otherwise).
Admin (`campaign:write`): `adminCampaigns(input: { first = 25, after })` → `{ data, pageInfo }`,
`adminCampaign(input: { id })` → `{ campaign }`, `adminCampaignAudience(input: { segment })` → `{ count }`,
`adminCreateCampaign(input)` / `adminUpdateCampaign(input: { id, ... })` → `{ campaign }` (the update
sends the whole content again), `adminCampaignPreview(input: { id, locale })` → `{ subject, html }`,
`adminTestSendCampaign(input: { id, locale })` → `{ ok }`, `adminScheduleCampaign(input: { id, scheduledAt })`
and `adminCancelCampaign(input: { id })` → `{ campaign }`. `locale` is the shared `Locale` enum. Errors:
`CAMPAIGN_NOT_FOUND`, `CAMPAIGN_NOT_EDITABLE`, `INVALID_SCHEDULE`.

Code: `apps/rust-api/crates/modules/notifications` (`src/app/`: `create_campaign.rs`, `dispatch_campaign.rs` and the send use cases), jobs `marketing.dispatch` and `marketing.send` (registered in the module's `lib.rs`), template
`marketing-campaign` in `packages/email`.

## Acceptance

1. A message sends `new_message` to the other member exactly once; with `newMessage` off for them, nothing is sent.
2. A message to a blocked member sends no push.
3. Three messages in 30 s produce one collapsed notification.
4. A push for a conversation the recipient is actively viewing is not sent.
5. After sign-out on device X, no push reaches X; device Y still receives.
6. An Expo `DeviceNotRegistered` receipt deletes the token.
7. Marketing: a member who never opted in receives no campaign; after opting in they receive one, and a second campaign within 7 days skips them.
8. A one-click `POST` to the List-Unsubscribe URL, or confirming the web page, opts the member out without sign-in; a tampered token changes nothing.
9. A bounce or complaint event for an address stops all further marketing to it.
