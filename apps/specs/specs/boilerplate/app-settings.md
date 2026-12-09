---
title: App settings
description: EN and VI languages, legal pages and their versions, contact support and feedback, force update and maintenance mode.
order: 25
prefixes: [APP]
covers: 'EN + VI, appearance, legal pages and versions, support, force update, maintenance mode'
---

# App settings

Phase: 🟢 MVP.

## Language

| Rule | Value |
|---|---|
| APP-1 | Supported locales: `en` and `vi`. Default is **`en`**. |
| APP-2 | First launch: use `en` regardless of the device locale. The language picker is on the first screen and in Settings → Language. (Decision: no auto-detect, so the default stays predictable.) |
| APP-3 | The choice is stored on the device immediately and, once signed in, on the member profile (`locale`), so push text and emails follow it across devices. The server's value wins when the member signs in on a new device. |
| APP-4 | Switching language applies at once without restart. Dates, relative times and numbers use the locale. |
| APP-5 | **No UI text is hard-coded.** Every user-visible string is a translation key present in both `en` and `vi`; a missing `vi` key falls back to `en`. API errors return a stable `code`; the clients map it to text. |
| APP-6 | Server-originated texts (push, email OTP subject/body, report reasons, moderation notices) exist in both languages. |
| APP-7 | The web app uses the same keys, `/` is English, `/vi/...` is Vietnamese for public pages. |
| APP-7a | Mobile Settings → Language switches i18next at once, stores the choice on the device and calls `updateLocale` (best effort: offline, the device choice still applies). Settings also has the "Help improve the app" switch, which calls `setAnalyticsConsent` (ENG-11), and shows the app version and build at the bottom. |

## Appearance (web)

| Rule | Value |
|---|---|
| APP-3a | Light, dark or "same as device". The default is light. Settings → Appearance on the member app (every width) sets it; the desktop rail, the admin header, the public header and the sign-in header have a light / dark toggle for the same preference. It is kept on the device only (`nuxt-color-mode` in localStorage) and applies to public, member and admin pages alike. |

## Legal pages

| Document | Slug | Where |
|---|---|---|
| Terms of Service | `terms` | Web `/terms`; app: Settings → Legal and sign-up |
| Privacy Policy | `privacy` | Web `/privacy`; same |
| Community Guidelines | `community-guidelines` | Web `/community-guidelines`; same, and linked from rejection and warning notices |

| Rule | Value |
|---|---|
| APP-8 | Each document has a `version` (e.g. `2026-11-01`), a `locale`, a body and `publishedAt`. Both languages are published together under the same version. |
| APP-8a | `adminPublishLegalDocument(input: { type, locale, version, content })` inserts one row per type, locale and version (never edited). The current version of a type is the latest English document; `legalDocument(type, locale)` is public and falls back to English. Before the first publish Terms and Privacy are version `1`. |
| APP-9 | The app renders the same content as the web page (WebView or markdown); there is a single source of truth in the API. |
| APP-10 | Acceptance of Terms and Privacy at sign-up is recorded as defined in Accounts (ACC-25, ACC-26): the client sends the current `tosVersion` and `privacyVersion` from `appConfig`. |
| APP-11 | Publishing a new Terms or Privacy version makes every member accept it again: until they do, the API returns `CONSENT_REQUIRED` (ACC-27) and the app shows a blocking "We updated our terms" screen with Accept (`acceptConsent`) or Sign out. |
| APP-12 | Community Guidelines are not accepted separately; they are linked from the Terms, from the report flow, and from photo-rejection and warning notices (PRO-26). |
| APP-13 | Legal pages are public (no sign-in), indexable, and show their version and date. |
| APP-14 | The sign-up screen shows the checkbox "I agree to the Terms and Privacy Policy" with links, before a code is requested or the Google/Apple sheet opens (ACC-25). |
| APP-14a | Mobile renders legal pages in-app at `/legal/<slug>` (`terms`, `privacy`, `community-guidelines`), outside the auth guards so they open signed in or out, from Welcome, the sign-up and re-consent checkboxes, the paywall and Settings → Legal. The body is Markdown rendered by a small built-in renderer (headings, paragraphs, nested lists, quotes, rules, bold, italic, code, links; a link to one of our legal pages stays in the app). Each page shows its version and date. The safety center links here once it exists on mobile. |
| APP-14b | Mobile re-consent (APP-11) also starts when any request answers `CONSENT_REQUIRED` for a signed-in member, not only from the sign-in / refresh payload. The "We updated our terms" screen lists Terms and Privacy with their current version and date as "what changed", each opening the document, above the two checkboxes. |

## Support

| Rule | Value |
|---|---|
| APP-15 | Settings → Help has **Contact support** and **Send feedback**. Both open one form: category (`account`, `payment`, `safety`, `bug`, `feedback`), message (10–2000 chars after trimming), optional screenshot (≤ 5 MB), and prefilled app version, platform and member id. |
| APP-16 | Signed-out users can use the same form from the public `/support` page and from the sign-in screen, with an email field. |
| APP-17 | Submission creates a `support_requests` row (`submitSupportRequest`; categories `ACCOUNT`, `BILLING`, `SAFETY`, `BUG`, `FEEDBACK`, `OTHER`; message ≤ 4000; email required when signed out) and emails the support inbox (`SUPPORT_INBOX_EMAIL`: category, message, app version, platform, locale, link to `/admin/support`; `[SAFETY]` in the subject for safety). The requester gets an on-screen confirmation and a confirmation email in their language. |
| APP-18 | Rate limit: 5 tickets per member (or per IP when signed out) per day. |
| APP-19 | Tickets are managed in the admin console ([Admin](/specs/boilerplate/admin#screens)) with statuses `OPEN` and `CLOSED` (`adminCloseSupportRequest(id, note)` stores an admin note; MVP has no `answered` state). Listing needs `support:read`, closing `support:reply`. `adminCloseSupportRequest(id, note, replyToMember)` with `replyToMember: true` also emails the note to the requester in their language (the note is then required, and the request needs an address: form email or account email); otherwise the note stays internal. A closed ticket cannot be closed again (`ALREADY_CLOSED`; the first close keeps its note, closer and date). All support mail is queued (lane `support`, ENG-484) so writes never wait on the mail server; a failed enqueue is logged and does not fail the mutation. |
| APP-20 | `safety` category tickets are sorted first, then oldest first (longest waiting on top); the admin list also filters by `category` and `status`. Reporting a member must still use the report flow, which the form links to. |
| APP-20a | Mobile: Settings → Help has Contact support and Send feedback (preselects `FEEDBACK`); Welcome has "Need help? Contact support" for signed-out users. One form at `/support`: topic chips (`ACCOUNT`, `BILLING` shown as Payment, `SAFETY`, `BUG`, `FEEDBACK`, `OTHER`; Safety shows a pointer to the report flow), message 10–2000 chars, email prefilled from the account (optional signed in, required signed out). App version, platform and locale are sent with it. Signed in, an optional screenshot (APP-20b): picked from the library, resized to 1600 px JPEG, shown as a thumbnail with a remove button, uploaded when the member taps Send; the web form takes a file input or a pasted image (JPEG / PNG / WebP ≤ 5 MB). `INVALID_ATTACHMENT` shows "remove it or pick it again". Success shows a confirmation with Done; the daily limit shows its own message. |
| APP-20b | Screenshot (APP-15): signed-in members only (the public form has none). The app uploads it with the member ops `createSupportScreenshotUpload` (always feature `SUPPORT_SCREENSHOT`: JPEG / PNG / WebP / HEIC ≤ 5 MB, always private, under `files/<user>/support_screenshot/`) and `confirmSupportScreenshotUpload` (only the member's own `SUPPORT_SCREENSHOT` file, otherwise `INVALID_ATTACHMENT`; ENG-70), then passes `attachmentFileId` to `submitSupportRequest`. The file must be the member's own confirmed, unclaimed screenshot, otherwise `INVALID_ATTACHMENT` (also when signed out); it is claimed in the same transaction as the row. `SupportRequest.attachmentUrl` is a signed read URL (10 min) shown in the admin inbox; `null` without a screenshot or after the account purge deleted it. The inbox email does not carry the image. |

## Force update and maintenance mode

| Rule | Value |
|---|---|
| APP-21 | The app calls the public `appConfig` query (no auth) at every cold start and on every foreground after ≥ 15 min. MVP shape: `appStatus(platform, version)` returns `{ forceUpdate, softUpdate, maintenance{enabled,messageEn,messageVi,endsAt}, storeUrl }` computed server-side (only `ios` and `android` have a minimum or latest version); current legal versions come from `legalDocumentVersions`. Both queries are public. |
| APP-22 | If the app version < `minVersion` for its platform: a **blocking** "Update required" screen with a button to the store; nothing else is reachable. |
| APP-23 | If the version < `recommendedVersion` (but ≥ min): a dismissible banner, shown at most once per 7 days. |
| APP-24 | Versions compare as semantic versions (`major.minor.patch`); builds are ignored. |
| APP-25 | If `maintenance.enabled`: a blocking maintenance screen with the localised message and `until` when set. Admins (web) are exempt. The screen retries `appConfig` every 30 s. |
| APP-26 | The API also rejects requests from a client version < `minVersion` with HTTP 426 / `UPGRADE_REQUIRED` (and `MAINTENANCE`, HTTP 503, while maintenance is on), so old builds can't bypass the screen. Exempt: `appStatus`, the legal queries and admin operations. The client sends `x-app-version` and `x-platform` (`ios` or `android`; `x-app-platform` is accepted too) on every request and WebSocket connect. |
| APP-27 | `appConfig` is fail-open: if it can't be fetched (network), the app continues with the last cached values; it is not a reason to lock a user out. |
| APP-28 | Values are edited in the admin console ([Admin](/specs/boilerplate/admin)) by a role holding `app_config:write` (`adminUpdateAppConfig`, `adminPublishLegalDocument`) and written to the audit log. The app config is one cached row (cache, 60 s; changes invalidate it). |
| APP-29 | Mobile gate: one root component above the navigator checks `appStatus` at launch and on foreground after ≥ 15 min, caches the last answer on the device (APP-27), and listens to `UPGRADE_REQUIRED` / `MAINTENANCE` / `CONSENT_REQUIRED` from every API response (the fetch wrapper, ENG-20) and from the token refresh. Force update wins over maintenance; both cover the whole app. Maintenance shows the admin message in the app language (other language, then a default text, as fallback) and "Expected back by" when `endsAt` is in the future, polls every 30 s and has Retry. The soft-update banner sits at the top; dismissing it hides it for this app version for 7 days. |
| APP-30 | A token refresh answered with `MAINTENANCE` or `UPGRADE_REQUIRED` keeps the session (the member is not signed out); the gate shows instead. |

## Other settings kept in the Settings screen

Notification toggles ([Notifications](/specs/boilerplate/notifications)), reporting a past conversation partner
([Safety](/specs/boilerplate/safety#report)), sessions and sign-out
(Accounts), delete account (Accounts), subscription status
([Subscriptions](/specs/boilerplate/subscriptions)), app version.

## Acceptance

1. A fresh install on a Vietnamese phone starts in English; switching to Vietnamese updates every screen with no restart and no English-only strings.
2. With `minVersion.ios = 1.2.0`, an iOS 1.1.9 build shows the update screen; 1.2.0 does not; Android is unaffected.
3. With maintenance on, a signed-in app shows the maintenance screen; turning it off lets the app resume within 30 s.
4. Publishing a new Terms version blocks existing members with `CONSENT_REQUIRED` until they accept; the acceptance row stores the version (ACC-26).
5. A support ticket from a signed-out user appears in the admin tickets screen.
