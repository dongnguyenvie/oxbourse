---
title: Web
description: The Boilerplate web app — home, members, chat, photo gallery — plus public legal pages and the admin console, and what the web does not do.
order: 27
prefixes: [WEB]
covers: 'Web app parity, public pages, sessions and tokens, every member screen on the web, what web does not do'
---

# Web

`apps/web` (Nuxt + shadcn-vue + Tailwind). Phase: 🟢 MVP. Product rules are the same
as mobile; this file lists only what is different or web-specific.

## Areas

| Area | Routes | Audience |
|---|---|---|
| Public | `/`, `/terms`, `/privacy`, `/community-guidelines`, `/support`, `/vi/...` | Anyone, indexable |
| Member app | `/app/home`, `/app/members`, `/app/chats`, `/app/chats/:id`, `/app/photos`, `/app/settings` | Signed-in members |
| Admin | `/admin/**` ([Admin](/specs/boilerplate/admin)) | Admins |

## Parity with mobile

| Feature | Web |
|---|---|
| Sign-in (email OTP, Google, Apple) | ✅ same flows as mobile |
| Onboarding (name) | ✅ |
| Home | ✅ welcome and links to the demo screens |
| Members, chat | ✅ same rules ([Chat](/specs/boilerplate/chat)) |
| Photo gallery | ✅ |
| Block, report | ✅ |
| Settings: language, notification toggle, sessions, delete account | ✅ |
| Store subscription | ❌ (stores only, mobile) |
| In-app purchase / restore purchases | ❌ |
| Push notifications | ❌ (⏳ Later; web uses live updates and in-tab badges) |

## Swipe by pointer and keyboard

Withdrawn: the boilerplate has no swipe deck.

| Rule | Value |
|---|---|
| WEB-1 | (withdrawn) |
| WEB-2 | (withdrawn) |
| WEB-3 | (withdrawn) |
| WEB-4 | (withdrawn) |
| WEB-5 | (withdrawn) |
| WEB-6 | (withdrawn) |
| WEB-7 | (withdrawn) |
| WEB-7a | (withdrawn) |
| WEB-7b | (withdrawn) |
| WEB-7c | (withdrawn) |
| WEB-8 | (withdrawn) |

## Public pages

| Rule | Value |
|---|---|
| WEB-9 | Landing explains the product and links to the store badges and to "Continue on web". |
| WEB-10 | Legal pages render the current version from the API with version and date ([App settings](/specs/boilerplate/app-settings#legal-pages)); they are server-rendered for SEO and work with JS off. |
| WEB-11 | `/support` hosts the support form for signed-out users. |
| WEB-12 | Language: `en` default; `/vi/...` for Vietnamese; the member app takes the member's `locale`. |
| WEB-12a | Public pages use `/` for English and `/vi/...` for Vietnamese (`/vi`, `/vi/terms`, …); `/app/**`, `/admin/**`, `/sign-in/**`, `/onboarding`, `/appeal` and `/maintenance` are never prefixed and follow the saved language (`hf_locale` cookie, then the member's `locale`). The header switcher moves between `/x` and `/vi/x`. |
| WEB-12b | SEO: each public page has a title, description, canonical, `hreflang` `en` / `vi` / `x-default` and Open Graph + Twitter tags (image `/og-image.png`, 1200×630). `/sitemap.xml` lists the five public pages in both languages; `/robots.txt` allows them, disallows `/app`, `/admin`, `/sign-in`, `/maintenance` and points to the sitemap. Anything but `NUXT_PUBLIC_SITE_ENV=production` disallows everything. |
| WEB-12c | Legal pages render the `legalDocument(type, locale)` Markdown to HTML on the server. The source is HTML-escaped first and only headings, paragraphs, lists, quotes, rules, bold, italic, code and http(s)/mailto/relative links come out. If the API fails the page answers 503 with a retry; an unpublished document answers 200 with a "not published yet" empty state and `noindex` (a 404 there broke the cached payload and hydration). The API seed (`pnpm --filter api seed`) publishes a placeholder v1 of each document in EN and VI when none exists, so local consent and links work. |
| WEB-12d | Landing: hero with store badges and "Use on the web" (`/sign-in`), how it works (sign in, members, chat), safety promise, footer with Terms, Privacy, Community Guidelines and Support. A badge shows "Coming soon" until `NUXT_PUBLIC_APP_STORE_URL` / `NUXT_PUBLIC_PLAY_STORE_URL` is set. |
| WEB-12e | `/support`: email (hidden when signed in), topic (`SAFETY`, `ACCOUNT`, `BILLING`, `BUG`, `FEEDBACK`, `OTHER`), message 10–2000 characters → `submitSupportRequest` with `platform: WEB` and the page language; signed in, the bearer token links the ticket to the member. Signed in, an optional screenshot (APP-20b): file input or an image pasted anywhere on the form, JPEG / PNG / WebP ≤ 5 MB checked in the browser, thumbnail with remove; on Send it is presigned (`createSupportScreenshotUpload`), PUT, confirmed (`confirmSupportScreenshotUpload`) and passed as `attachmentFileId` (`INVALID_ATTACHMENT` has its own message). Shows a success state, a rate-limit message on HTTP 429, and a static FAQ placeholder. |
| WEB-12f | Maintenance: before entering `/app/**` the client asks `appStatus(WEB)`; while `maintenance.enabled` it shows `/maintenance` (localised message, end time, re-check every 30 s, returns by itself). Public pages and `/admin/**` stay up; an unreachable API is not maintenance (APP-27). When maintenance is off the page leaves at once: to `from` (an `/app` path) when given, else `/app/home` for a signed-in member, else the home page. |
| WEB-12g | Errors: an unknown URL answers 404 and every unhandled error shows the branded error page (`error.vue`) in the public layout: "Page not found" for 404, "Something went wrong" otherwise, the status code, and "Back to home"; `noindex`. |
| WEB-12h | Signed in, the public header shows "Open app" (`/app/home`) instead of "Sign in", and `/appeal` without a pending ban or suspension says there is nothing to appeal with "Open app". Server-rendered parts that depend on the session (header button, the support form's email field) render the signed-out version until the page is mounted, so hydration matches. |
| WEB-12i | Every page that needs a session (`/app/**`, `/admin/**`, `/sign-in/**`, `/onboarding/**`, `/appeal`) is browser-only and unprefixed: `false` under `i18n.pages` in `nuxt.config.ts` and `ssr: false` by a glob route rule (`'/sign-in/**'`, `'/onboarding/**'`). `/vi/sign-in/consent`, `/vi/onboarding` and the like do not exist (404), so the member guard never sees a prefixed path. `i18n.pages` keys are the page file path without `.vue` (`'sign-in/index'`, `'admin/photos'`), never the route name. |
| WEB-12j | Page files: a folder only when the route has children (`[id]`, sub-pages, e.g. `app/chats/index.vue` + `app/chats/[id].vue`); otherwise a flat `x.vue` (`app/safety.vue`, `admin/legal.vue`). |

## Sessions and limits

| Rule | Value |
|---|---|
| WEB-13 | The web session is one of the member's devices in "Sessions"; sign out ends it only. |
| WEB-14 | `/app/**` requires a session; unauthenticated visitors are redirected to sign-in and returned after. |
| WEB-15 | A web client below `minVersion.web` is told to refresh (hard reload) rather than shown a store link. |
| WEB-16 | (withdrawn) |
| WEB-16a | (withdrawn) |
| WEB-16b | (withdrawn) |

## Tokens and the API client

How the web holds the member session ([Accounts](/specs/boilerplate/accounts#sessions)).
Code: `apps/web/app/core/session`, `apps/web/app/core/api`, `apps/web/server/api/session`.

| Rule | Value |
|---|---|
| WEB-17 | The **refresh token** never reaches page JavaScript. Nuxt server routes `POST /api/session/sign-in`, `/refresh`, `/sign-out` call the API and keep it in the cookie `hf_refresh`: `httpOnly`, `SameSite=Lax`, `Secure` outside dev, `Path=/api/session`, max-age 30 days (ACC-31). They return `{ accessToken, expiresAt, userId, memberStatus, isNewUser, needsConsent }` from the API `AuthPayload` (ACC-90). |
| WEB-18 | The **access token** is held in memory only (Pinia `session` store, not persisted); never in `localStorage` or a readable cookie. A reload restores the session with one `POST /api/session/refresh` before any route middleware runs. |
| WEB-19 | **Device**: a random UUID per browser in `localStorage` (`hf_device_id`), sent as `x-device-id` with `x-platform: web` on every API call and with the realtime socket's auth (ENG-37). Sign-in sends `device = { deviceId, platform: WEB, deviceName }` and refresh sends `deviceId`, `deviceName` like "Chrome on macOS" (ACC-33, ACC-35). |
| WEB-20 | **Refresh** is single-flight per tab and serialised across tabs with a Web Lock (ACC-32). It runs when the access token is < 60 s from expiry before a request, and once after a request fails with `UNAUTHENTICATED` (that request is then retried once). A refresh rejected by the API (`UNAUTHENTICATED`, `SESSION_REVOKED`) clears the session and goes to `/sign-in?redirect=<current path>`; an unreachable API leaves the session alone. |
| WEB-21 | **Realtime** uses the one WebSocket to `/v1/realtime` (ENG-36), created in the browser only and only while signed in; the access token goes in its first message (ENG-37). After every refresh the socket reconnects with the new token and its listeners resume; sign-out closes it. |
| WEB-22 | Sign-out calls `/api/session/sign-out` with the access token; the cookie is cleared even if the API call fails, and the in-memory session is cleared last. |
| WEB-23 | `useSession()` exposes `status` (`loading` \| `signedOut` \| `signedIn`), `userId`, `signIn(method, input)` and `signOut()` for pages and route middleware. Sign-in errors carry the API domain code and extras from `extensions.originalError` (ACC-91), e.g. `OTP_INVALID` with `attemptsLeft`. |

**API operations the session routes call** ([ACC-90](/specs/boilerplate/accounts#api-contract-auth-module)):

| Route | API operation |
|---|---|
| sign-in, method `emailOtp` | `verifyEmailOtp(input)` — `{ challengeId, code, consent?, device }` |
| sign-in, method `google` | `signInWithGoogle(input)` — `{ idToken, consent?, device }` |
| sign-in, method `apple` | `signInWithApple(input)` — `{ identityToken, rawNonce, fullName?, consent?, device }` |
| refresh | `refreshSession(input)` — `{ refreshToken, deviceId }` |
| sign-out | `signOut`, session from the bearer access token (ACC-37) |

`requestEmailOtp` needs no session and is called through the generated API layer directly.

## Sign-in screens

Code: `apps/web/app/features/auth`, `apps/web/app/pages/sign-in`. Same rules as mobile
(ACC-120 to ACC-123); web specifics:

| Rule | Value |
|---|---|
| WEB-24 | `/sign-in` shows Google, Apple, then the email form, with the ACC-120 small print. Continuing is the acceptance: every sign-in sends `consent` from `legalDocumentVersions` (ACC-121). |
| WEB-25 | **Google**: Google Identity Services (`accounts.google.com/gsi/client`), Google's own rendered button in popup mode, client id `NUXT_PUBLIC_GOOGLE_CLIENT_ID` (the API's `GOOGLE_CLIENT_ID_WEB`); its `credential` is the id token for `signInWithGoogle`. |
| WEB-26 | **Apple**: Sign in with Apple JS (`appleid.auth.js`), popup mode, services id `NUXT_PUBLIC_APPLE_SERVICES_ID` and redirect URI `NUXT_PUBLIC_APPLE_REDIRECT_URI` (default: the site origin). A fresh 32-byte raw nonce per attempt; Apple gets its SHA-256 hex, the API the raw value. The name Apple returns on the first sign-in is sent as `fullName`. Closing the popup is not an error. |
| WEB-27 | A provider whose id is not configured is hidden; email always works. |
| WEB-28 | **Code**: shadcn-vue PinInput, 6 numeric slots with one-time-code autofill, submits on the 6th digit; errors and the resend countdown as ACC-122. "Use another email" goes back with the address kept. |
| WEB-29 | **Consent** (`/sign-in/consent`): Terms and Privacy checkboxes linking `/terms` and `/privacy` in a new tab; "Accept and continue" calls `acceptConsent` with the current versions; "Sign out" is offered. |
| WEB-30 | `ACCOUNT_PENDING_DELETION` keeps the `restoreToken` and `purgeAt` in memory and opens `/sign-in/restore`: the purge date, "Restore account" (calls `restoreAccount` through `/api/session/restore`, ACC-62, then routes like any sign-in) and "Not now" (back to `/sign-in`). Opening the page without a pending token goes to `/sign-in`; `RESTORE_UNAVAILABLE` says the account can no longer be restored. Apple sign-in also sends Apple's `authorizationCode` (ACC-17). |

## Photo upload

Code: `apps/web/app/features/photos` (`useMyPhotos()`, `PhotosPhotoGrid`), shared by
onboarding and the profile editor.

| Rule | Value |
|---|---|
| WEB-31 | Files come from the file picker (multiple) or a drop anywhere on the grid; only as many as there are free slots are taken (PRO-20), the rest is reported as `PHOTOS_MAX`. |
| WEB-32 | Each file is decoded with `createImageBitmap` (EXIF orientation applied) and re-encoded on a canvas as JPEG quality 0.85, longest side ≤ 1080 px, never upscaled and never below 320 px on the shortest side; the re-encode drops all metadata (PRO-21). A file the browser cannot decode (HEIC outside Safari) or with a shortest side < 320 px is refused before upload. |
| WEB-33 | Upload: `createPhotoUpload` → XHR `PUT` with `Content-Type: image/jpeg` and progress → `confirmPhotoUpload` with the resized width / height (PRO-28). Files go up one at a time, in the order picked. |
| WEB-34 | Reorder by dragging a tile onto another, or Alt + arrow keys on a focused tile; the full order goes to `reorderPhotos` and the grid rolls back on error. Delete reloads the list (positions compact, PRO-23). |

## Onboarding

Code: `apps/web/app/pages/onboarding/index.vue`, `apps/web/app/features/onboarding`. Same
steps and rules as mobile ([Accounts](/specs/boilerplate/accounts), ACC-180).

| Rule | Value |
|---|---|
| WEB-35 | One card with a progress bar. On load the wizard reads `me.onboarding.nextStep`: `NAME` opens the name step, `DONE` completes onboarding at once (ACC-180). |
| WEB-36 | The first name is checked locally (1–30 letters, spaces, hyphens, apostrophes), saved with `updateOnboarding`, and the wizard then calls `completeOnboarding`. |
| WEB-37 | (withdrawn) |
| WEB-38 | (withdrawn) |
| WEB-39 | (withdrawn) |
| WEB-40 | After `completeOnboarding` the wizard sets the session's member status from the result and goes to the `redirect` path (WEB-14) or `/app/home`. `ONBOARDING_INCOMPLETE` with `consentRequired` sends the member to `/sign-in/consent`. |

## Settings

Code: `apps/web/app/pages/app/settings/**`, `apps/web/app/features/settings`. Same rules as mobile
([Accounts](/specs/boilerplate/accounts)). There is no profile editor: a member has a name and a photo gallery.

| Rule | Value |
|---|---|
| WEB-41 | (withdrawn) |
| WEB-42 | (withdrawn) |
| WEB-43 | (withdrawn) |
| WEB-43a | (withdrawn) |
| WEB-44 | `/app/settings` holds links (safety center, data export) and the notifications card on the left, and Language and Account on the right (one column on phones). |
| WEB-44a | Settings has a Notifications card with the push toggle of NTF-13 (messages). The web sends no push itself; the toggle is per member, so it sets what the phones get. Saved at once with `updateNotificationPreferences`, rolled back with an alert on error. |
| WEB-45 | (withdrawn) |
| WEB-46 | Language EN / VI switches the i18n locale (and the cookie) immediately, then saves it with `updateLocale`; a failed save keeps the local choice and says so. |
| WEB-46a | Privacy: the "Help improve the app" switch calls `setAnalyticsConsent` (ENG-11); the choice is stored in this browser and is off until turned on. |
| WEB-47 | Account: change or add email (code to the new address, then `confirmEmailChange`), linked sign-in methods (link Google / Apple, unlink unless it is the last one), signed-in devices with sign-out per device, Sign out, Sign out everywhere. |
| WEB-48 | Delete account: a dialog with an optional reason (≤ 500 characters), the 30-day restore note, what happens to store subscriptions, and an acknowledge checkbox before Delete is enabled. Success signs the browser out, shows the purge date and goes to `/`. |

Admin console tokens (ACC-84) are separate and not handled here.

## Matches, likes you and unmatch

Withdrawn: the boilerplate has no matches or likes; conversations open through the members list.

| Rule | Value |
|---|---|
| WEB-49 | (withdrawn) |
| WEB-50 | (withdrawn) |
| WEB-51 | (withdrawn) |
| WEB-52 | (withdrawn) |
| WEB-53 | (withdrawn) |
| WEB-54 | (withdrawn) |
| WEB-55 | (withdrawn) |

## Chat

Code: `apps/web/app/pages/app/chats/**`, `apps/web/app/features/chat`. Same rules as mobile
([Chat](/specs/boilerplate/chat)).

| Rule | Value |
|---|---|
| WEB-56 | **Layout**: from 768 px `/app/chats` and `/app/chats/<conversationId>` show two panes, the conversation list (320 px) and the conversation; `/app/chats` alone shows "Pick a conversation". Below 768 px the list is the page and a conversation replaces it, with a back arrow. The members sidebar is hidden on chat pages, which bring their own list. An open conversation with no messages yet (not in the list, CHA-21) heads the list, highlighted, previewing "Say hi", instead of the empty state. |
| WEB-57 | **List** (CHA-21, CHA-22): `conversations`, 30 per page with "Show more"; photo, first name, last message (≤ 100 characters, "📷 Photo", "You: …"), time (today: time; this week: weekday; older: date) and the unread count. The same list is the Messages section of `/app/members` and the Messages tab of the sidebar. |
| WEB-58 | **Live list**: one listener of the realtime `messageAdded` event for every conversation, mounted in the app layout over the client-only realtime socket, moves the conversation to the top with the new preview and counts it unread unless it is mine or open in a focused tab. A message for a conversation not in the list (its first) refetches the list (CHA-3). The list and `unreadSummary` are refetched after a reconnect, on tab focus / visibility, coming back online and after a block (CHA-15). |
| WEB-59 | **Unread badge** (CHA-20): `unreadSummary.messages` on the Chat tab of the rail and the phone tab bar, and as a `(n)` prefix of the browser tab title; `99+` above 99. |
| WEB-60 | **Conversation**: the newest 50 messages, older pages of 50 as the top scrolls into view (reading position kept); day separators; the view stays at the bottom for new messages when it was there or the message is mine. The header links to the member's profile. After a reconnect or focus, `messages(after: <newest id>)` until `hasPreviousPage` is false (CHA-15). |
| WEB-61 | **Sending** (CHA-6, CHA-9): optimistic; each message gets a `crypto.randomUUID()` `clientMessageId`, shown faded until the server copy (mutation result or `messageAdded`) replaces it. A failed send shows the reason (rate limit, too long, photo refused, offline, other) with Retry (same `clientMessageId`, so never doubled) and Remove. Text is trimmed and 1–1000 characters; a counter appears in the last 100. |
| WEB-62 | **Keyboard**: `Enter` sends, `Shift+Enter` breaks the line, nothing is sent while an IME is composing. Page shortcuts never fire from the message box. |
| WEB-63 | **Photos** (CHA-7): from the photo button (several files), a pasted image or a drop on the conversation. Each is re-encoded on a canvas as JPEG 0.85, longest side ≤ 1600 px, never upscaled (EXIF orientation applied, metadata dropped); files over 10 MB or that the browser cannot decode are refused before upload. Then `createChatPhotoUpload` → `PUT` → `sendMessage(photoUploadId)`; a retry after a successful PUT only resends the message. A photo opens full size in a lightbox. An expired signed URL (5 min) is refetched once by paging `messages(before: <next id>, first: 1)`. |
| WEB-64 | **Typing** (CHA-19): `setTyping(true)` at most every 3 s while the box has text, `setTyping(false)` on send, blur, clearing the box and leaving. The other member's `typingChanged` shows three dots for up to 6 s unless refreshed; their next message hides them. |
| WEB-65 | **Read** (CHA-11, CHA-17, CHA-18): `markConversationRead` up to the newest message from the other member, only while the bottom of the conversation is on screen and the tab is visible and focused; never twice for the same id. Under my last message: "Sending…", "Sent" or "Seen" (their `otherLastReadMessageId` and live `conversationRead`). A receipt of mine from another device clears the unread count. |
| WEB-66 | **Closed** (CHA-24..29): `NOT_FOUND` (or `CONVERSATION_CLOSED`) from any chat operation, a refused subscription that the `conversation` refetch confirms, or a match change that leaves the conversation unreachable, removes it from the list and returns to `/app/chats` without a message. No web push (see below). |

## Safety

[Safety](/specs/boilerplate/safety) SAF-1..17 on the web.

| Rule | Value |
|---|---|
| WEB-67 | **Entry points** (SAF-1, SAF-9): a "…" menu with Report and Block on the members list and the chat header (context `CHAT`, with the conversation id, SAF-12); owned by the members and chats demo. |
| WEB-68 | **Block**: a confirm dialog (silent, permanent, ends the conversation) → `blockUser`. `NOT_FOUND` counts as done. Success shows "{name} is blocked." |
| WEB-69 | **Report**: the eight reasons in the spec's order → an optional note (≤ 500 characters, with counter; required for "Something else") with "Reporting also blocks {name}" and, from a chat, a note that recent messages are attached → `reportUser` → "Thanks, we'll review this" until closed. `RATE_LIMITED` and `DETAILS_REQUIRED` are shown in the dialog; `NOT_FOUND` closes it with "This person is no longer on Boilerplate" and evicts them like a block. |
| WEB-70 | **Eviction** (SAF-3): as soon as a block or report succeeds, the person leaves this tab's members and conversation lists without waiting for a refetch, the lists then refetch, and from a chat the page goes to `/app/chats`. |
| WEB-71 | **Safety center** `/app/safety`, linked from Settings: the Community Guidelines and Support (new tab) and how to report; past-contact reporting is withdrawn. |
| WEB-72 | **Moderation notice**: a warning from moderation (`myModerationNotices`) is shown as a blocking dialog after sign-in and on tab focus; see [Moderation](/specs/boilerplate/moderation#member-notices-apps) MOD-36..38. |

## Dates and time zones

Every date on the web is formatted in the current UI language (ENG-143), never in the browser's language.

- A moment (a message sent, a session last used, maintenance ends, a subscription renews, a purge or suspension date) shows in the viewer's own time zone, the browser's default. The member reads "until 9:30 PM" as their local time.
- A calendar day the API stores as UTC midnight (a legal document's publish date, a metrics day `YYYY-MM-DD`) is formatted in UTC (`calendarDate`), so it never moves to the day before west of Greenwich.
- Day boundaries that are product rules (the daily like reset, metrics days) are computed by the API or `@repo/core` in `PRODUCT_TIME_ZONE`; the web only shows the timestamp it receives, counting down to it with `useCountdown`.

## What the web does not do (MVP)

- No in-app purchase, no web checkout, no subscription screen.
- No push notifications.
- No camera capture for verification (Later); photo upload from files only.
- No admin features on the member routes, and no member features on admin routes.

## Acceptance

1. Sign-in lands on `/app/home`, which links to the demo screens.
2. A chat message sent on web appears on a mobile client in realtime and vice versa.
3. `/terms` is reachable without sign-in and shows its version.
4. The web has no purchase control.
