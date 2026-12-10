---
title: Web
description: The Oxbourse web app — member area, public legal pages and the admin console — and what the web does not do.
order: 27
prefixes: [WEB]
covers: 'Web app parity, public pages, sessions and tokens, every member screen on the web, what web does not do'
---

# Web

`apps/web` (Nuxt + shadcn-vue + Tailwind), the only client app (the mobile app was removed by plan OXB-1). Phase: 🟢 MVP. Exchange screens are in [Trading web](/specs/oxbourse/trading-web); this file lists the shell, sign-in, session and public pages.

## Areas

| Area | Routes | Audience |
|---|---|---|
| Public | `/`, `/terms`, `/privacy`, `/community-guidelines`, `/support`, `/vi/...` | Anyone, indexable |
| Member app | `/app/home`, `/app/settings` | Signed-in members |
| Admin | `/admin/**` ([Admin](/specs/oxbourse/admin)) | Admins |

## Parity with mobile and swipe

Withdrawn by plan OXB-1: the mobile app and its swipe screens were removed.

| ID | Rule |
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
| WEB-9 | Landing explains the product and links to "Continue on web". |
| WEB-10 | Legal pages render the current version from the API with version and date ([App settings](/specs/oxbourse/app-settings#legal-pages)); they are server-rendered for SEO and work with JS off. |
| WEB-11 | `/support` hosts the support form for signed-out users. |
| WEB-12 | Language: `en` default; `/vi/...` for Vietnamese; the member app takes the member's `locale`. |
| WEB-12a | Public pages use `/` for English and `/vi/...` for Vietnamese (`/vi`, `/vi/terms`, …); `/app/**`, `/admin/**`, `/sign-in/**`, `/onboarding`, `/appeal` and `/maintenance` are never prefixed and follow the saved language (`hf_locale` cookie, then the member's `locale`). The header switcher moves between `/x` and `/vi/x`. |
| WEB-12b | SEO: each public page has a title, description, canonical, `hreflang` `en` / `vi` / `x-default` and Open Graph + Twitter tags (image `/og-image.png`, 1200×630). `/sitemap.xml` lists the five public pages in both languages; `/robots.txt` allows them, disallows `/app`, `/admin`, `/sign-in`, `/maintenance` and points to the sitemap. Anything but `NUXT_PUBLIC_SITE_ENV=production` disallows everything. |
| WEB-12c | Legal pages render the `legalDocument(type, locale)` Markdown to HTML on the server. The source is HTML-escaped first and only headings, paragraphs, lists, quotes, rules, bold, italic, code and http(s)/mailto/relative links come out. If the API fails the page answers 503 with a retry; an unpublished document answers 200 with a "not published yet" empty state and `noindex` (a 404 there broke the cached payload and hydration). The API seed (`pnpm --filter api seed`) publishes a placeholder v1 of each document in EN and VI when none exists, so local consent and links work. |
| WEB-12d | Landing: hero with "Use on the web" (`/sign-in`), how it works, risk notice, footer with Terms, Privacy, Community Guidelines and Support. |
| WEB-12e | `/support`: email (hidden when signed in), topic (`SAFETY`, `ACCOUNT`, `BILLING`, `BUG`, `FEEDBACK`, `OTHER`), message 10–2000 characters → `submitSupportRequest` with `platform: WEB` and the page language; signed in, the bearer token links the ticket to the member. Signed in, an optional screenshot (APP-20b): file input or an image pasted anywhere on the form, JPEG / PNG / WebP ≤ 5 MB checked in the browser, thumbnail with remove; on Send it is presigned (`createSupportScreenshotUpload`), PUT, confirmed (`confirmSupportScreenshotUpload`) and passed as `attachmentFileId` (`INVALID_ATTACHMENT` has its own message). Shows a success state, a rate-limit message on HTTP 429, and a static FAQ placeholder. |
| WEB-12f | Maintenance: before entering `/app/**` the client asks `appStatus(WEB)`; while `maintenance.enabled` it shows `/maintenance` (localised message, end time, re-check every 30 s, returns by itself). Public pages and `/admin/**` stay up; an unreachable API is not maintenance (APP-27). When maintenance is off the page leaves at once: to `from` (an `/app` path) when given, else `/app/home` for a signed-in member, else the home page. |
| WEB-12g | Errors: an unknown URL answers 404 and every unhandled error shows the branded error page (`error.vue`) in the public layout: "Page not found" for 404, "Something went wrong" otherwise, the status code, and "Back to home"; `noindex`. |
| WEB-12h | Signed in, the public header shows "Open app" (`/app/home`) instead of "Sign in", and `/appeal` without a pending ban or suspension says there is nothing to appeal with "Open app". Server-rendered parts that depend on the session (header button, the support form's email field) render the signed-out version until the page is mounted, so hydration matches. |
| WEB-12i | Every page that needs a session (`/app/**`, `/admin/**`, `/sign-in/**`, `/onboarding/**`) is browser-only and unprefixed: `false` under `i18n.pages` in `nuxt.config.ts` and `ssr: false` by a glob route rule (`'/sign-in/**'`, `'/onboarding/**'`). `/vi/sign-in/consent`, `/vi/onboarding` and the like do not exist (404), so the member guard never sees a prefixed path. `i18n.pages` keys are the page file path without `.vue` (`'sign-in/index'`, `'admin/users'`), never the route name. |
| WEB-12j | Page files: a folder only when the route has children (`[id]`, sub-pages); otherwise a flat `x.vue` (`app/safety.vue`, `admin/legal.vue`). |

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

How the web holds the member session ([Accounts](/specs/oxbourse/accounts#sessions)).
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

**API operations the session routes call** ([ACC-90](/specs/oxbourse/accounts#api-contract-auth-module)):

| Route | API operation |
|---|---|
| sign-in, method `emailOtp` | `verifyEmailOtp(input)` — `{ challengeId, code, consent?, device }` |
| sign-in, method `google` | `signInWithGoogle(input)` — `{ idToken, consent?, device }` |
| sign-in, method `apple` | `signInWithApple(input)` — `{ identityToken, rawNonce, fullName?, consent?, device }` |
| refresh | `refreshSession(input)` — `{ refreshToken, deviceId }` |
| sign-out | `signOut`, session from the bearer access token (ACC-37) |

`requestEmailOtp` needs no session and is called through the generated API layer directly.

## Sign-in screens

Code: `apps/web/app/features/auth`, `apps/web/app/pages/sign-in`. Rules of [Accounts](/specs/oxbourse/accounts); web specifics:

| Rule | Value |
|---|---|
| WEB-24 | `/sign-in` shows Google, then the email form, with the small print "By continuing you agree to the Terms of Service and Privacy Policy" linking both. Continuing is the acceptance: every sign-in sends `consent` from the public `legalDocumentVersions` query read right before it (a document with no published version counts as version `1`). |
| WEB-25 | **Google**: Google Identity Services (`accounts.google.com/gsi/client`), Google's own rendered button in popup mode, client id `NUXT_PUBLIC_GOOGLE_CLIENT_ID` (the API's `GOOGLE_CLIENT_ID_WEB`); its `credential` is the id token for `signInWithGoogle`. |
| WEB-26 | (withdrawn) |
| WEB-27 | A provider whose id is not configured is hidden; email always works. |
| WEB-28 | **Code**: shadcn-vue PinInput, 6 numeric slots with one-time-code autofill, submits on the 6th digit; errors and the resend countdown follow ACC-4..7. "Use another email" goes back with the address kept. |
| WEB-29 | **Consent** (`/sign-in/consent`): Terms and Privacy checkboxes linking `/terms` and `/privacy` in a new tab; "Accept and continue" calls `acceptConsent` with the current versions; "Sign out" is offered. |
| WEB-30 | `ACCOUNT_PENDING_DELETION` keeps the `restoreToken` and `purgeAt` in memory and opens `/sign-in/restore`: the purge date, "Restore account" (calls `restoreAccount` through `/api/session/restore`, ACC-62, then routes like any sign-in) and "Not now" (back to `/sign-in`). Opening the page without a pending token goes to `/sign-in`; `RESTORE_UNAVAILABLE` says the account can no longer be restored. |
| WEB-75 | **Password** (ACC-196..ACC-200): `/sign-in` reads `authMethods` and shows, under Google, a "Sign in" / "Create account" switch over an email + password form (password shown or hidden by a toggle; on create, 8 to 128 characters checked before the call, ACC-198). The emailed-code form of WEB-24 and WEB-28 appears only when `emailCode` is on, as "Email me a code instead" under the password form, or alone when passwords are off. `INVALID_CREDENTIALS`, `EMAIL_IN_USE`, `WEAK_PASSWORD` and `AUTH_METHOD_DISABLED` show their translated message under the form. |
| WEB-76 | **Settings, password** (ACC-201, ACC-202): the account card has a Password row: "Set password" when `myPassword` says none (a dialog with the new password; with codes on the call goes through the step-up dialog), "Change password" otherwise (current and new password). The email change is offered only when `emailCode` is on (ACC-47). The step-up dialog (SEC-9) asks for the password, not a code, when `emailCode` is off. |

## Withdrawn upload screens

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.

| ID | Rule |
|---|---|
| WEB-31 | (withdrawn) |
| WEB-32 | (withdrawn) |
| WEB-33 | (withdrawn) |
| WEB-34 | (withdrawn) |

## Onboarding

Code: `apps/web/app/pages/onboarding/index.vue`, `apps/web/app/features/onboarding`. Same
steps and rules of [Accounts](/specs/oxbourse/accounts), ACC-180).

| Rule | Value |
|---|---|
| WEB-35 | One card with a progress bar. On load the wizard reads `me.onboarding.nextStep`: `NAME` opens the name step, `DONE` completes onboarding at once (ACC-180). |
| WEB-36 | The first name is checked locally (1–30 letters, spaces, hyphens, apostrophes), saved with `updateOnboarding`, and the wizard then calls `completeOnboarding`. |
| WEB-37 | (withdrawn) |
| WEB-38 | (withdrawn) |
| WEB-39 | (withdrawn) |
| WEB-40 | After `completeOnboarding` the wizard sets the session's member status from the result and goes to the `redirect` path (WEB-14) or `/app/home`. `ONBOARDING_INCOMPLETE` with `consentRequired` sends the member to `/sign-in/consent`. |

## Settings

Code: `apps/web/app/pages/app/settings/**`, `apps/web/app/features/settings`. Same rules as the API spec
([Accounts](/specs/oxbourse/accounts)). There is no profile editor: a member has a name.

| Rule | Value |
|---|---|
| WEB-41 | (withdrawn) |
| WEB-42 | (withdrawn) |
| WEB-43 | (withdrawn) |
| WEB-43a | (withdrawn) |
| WEB-44 | `/app/settings` holds links (safety center, data export) and the notifications card on the left, and Language and Account on the right (one column on phones). |
| WEB-44a | (withdrawn) |
| WEB-45 | (withdrawn) |
| WEB-46 | Language EN / VI switches the i18n locale (and the cookie) immediately, then saves it with `updateLocale`; a failed save keeps the local choice and says so. |
| WEB-46a | Privacy: the "Help improve the app" switch calls `setAnalyticsConsent` (ENG-11); the choice is stored in this browser and is off until turned on. |
| WEB-47 | Account: change or add email (code to the new address, then `confirmEmailChange`), linked sign-in methods (link Google, unlink unless it is the last one), signed-in devices with sign-out per device, Sign out, Sign out everywhere. |
| WEB-48 | Delete account: a dialog with an optional reason (≤ 500 characters), the 30-day restore note, and an acknowledge checkbox before Delete is enabled. Success signs the browser out, shows the purge date and goes to `/`. |

Admin console tokens (ACC-84) are separate and not handled here.

## Matches, likes you and unmatch

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.

| ID | Rule |
|---|---|
| WEB-49 | (withdrawn) |
| WEB-50 | (withdrawn) |
| WEB-51 | (withdrawn) |
| WEB-52 | (withdrawn) |
| WEB-53 | (withdrawn) |
| WEB-54 | (withdrawn) |
| WEB-55 | (withdrawn) |

## Chat

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.

| ID | Rule |
|---|---|
| WEB-56 | (withdrawn) |
| WEB-57 | (withdrawn) |
| WEB-58 | (withdrawn) |
| WEB-59 | (withdrawn) |
| WEB-60 | (withdrawn) |
| WEB-61 | (withdrawn) |
| WEB-62 | (withdrawn) |
| WEB-63 | (withdrawn) |
| WEB-64 | (withdrawn) |
| WEB-65 | (withdrawn) |
| WEB-66 | (withdrawn) |

## Safety

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.

| ID | Rule |
|---|---|
| WEB-67 | (withdrawn) |
| WEB-68 | (withdrawn) |
| WEB-69 | (withdrawn) |
| WEB-70 | (withdrawn) |
| WEB-71 | (withdrawn) |
| WEB-72 | (withdrawn) |

## Dates and time zones

Every date on the web is formatted in the current UI language (ENG-143), never in the browser's language.

- A moment (a session last used, maintenance ends, a purge or suspension date) shows in the viewer's own time zone, the browser's default. The member reads "until 9:30 PM" as their local time.
- A calendar day the API stores as UTC midnight (a legal document's publish date, a metrics day `YYYY-MM-DD`) is formatted in UTC (`calendarDate`), so it never moves to the day before west of Greenwich.
- Day boundaries that are product rules (the daily like reset, metrics days) are computed by the API or `@repo/core` in `PRODUCT_TIME_ZONE`; the web only shows the timestamp it receives, counting down to it with `useCountdown`.

## Accessibility

| ID | Rule |
|---|---|
| WEB-73 | A table row that opens on click (an admin list row) is reachable by Tab (`tabindex="0"`) and opens with Enter or Space as with a click; the focused row shows a visible focus state. |
| WEB-74 | A region with an accessible name (`aria-label`) carries a landmark role (`region`); a state (status, drift, open or closed) is shown by text or an icon, never by colour alone. |

## What the web does not do (MVP)

- No push notifications.
- No admin features on the member routes, and no member features on admin routes.

## Acceptance

1. Sign-in lands on `/app/home`, which links to the demo screens.
3. `/terms` is reachable without sign-in and shows its version.
4. The web has no purchase control.
