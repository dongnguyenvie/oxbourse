---
title: Accounts
description: Sign-in with email OTP, phone SMS OTP, Google, Apple and Facebook; linked identities, consent, device sessions, name-only onboarding, member directory, recovery, change email, delete account, data export, ban list, admin accounts.
order: 11
depends_on: ['boilerplate/_index']
prefixes: [ACC]
covers: 'Email OTP, Google / Apple / Facebook sign-in, phone sign-in (SMS OTP), identities, consent, sessions, onboarding (name), member directory, recovery, change email, delete account, data export, ban list, admin accounts, mobile auth screens'
---

# Accounts

Module: `auth` (challenges, identities, sessions, admin login) and `users` (user
row, status, consent, deletion). Principles: [P1, P3](/specs/boilerplate/_index). Phase: 🟢 MVP.

A **user** is one account. It has one or more **identities** (ways to sign in),
one or more **sessions** (one per device), a **name** (set in onboarding, ACC-180) and
optionally a photo gallery ([Photos](/specs/boilerplate/photos)). Other members find
them in the [member directory](#member-directory).

## Member status

| Status | Set by | Can sign in | Visible to others |
|---|---|---|---|
| `onboarding` | account creation | yes | no |
| `active` | onboarding complete | yes | yes (member directory, ACC-190) |
| `hidden` | moderation auto-hide | yes | existing conversations only |
| `suspended` | moderator | no — `ACCOUNT_SUSPENDED` with `until` | no |
| `banned` | moderator | no — `ACCOUNT_BANNED` | no |
| `deleted` | member (ACC-60) | only to restore (ACC-62) | no |

## Email OTP

| ID | Rule |
|---|---|
| ACC-1 | The client sends `requestEmailOtp(email, locale)`. The API trims and lower-cases the email and checks it against RFC 5322 "addr-spec" with a max length of 254; invalid → `INVALID_EMAIL`. |
| ACC-2 | The response is identical whether or not the email belongs to an account, is banned or is deleted (`{ challengeId, resendAvailableAt }`). Ban / deletion is revealed only after the code is verified, i.e. only to the owner of the inbox. |
| ACC-3 | The code is 6 digits (`000000`–`999999`), drawn from a CSPRNG. |
| ACC-4 | The code expires 10 minutes after it was issued → `OTP_EXPIRED`. |
| ACC-5 | The code is stored only as `HMAC-SHA256(serverSecret, challengeId + code)`; the plain code is never stored, logged or returned by the API. |
| ACC-6 | A challenge allows 5 wrong attempts. The 5th wrong attempt invalidates it → `OTP_LOCKED`; the member must request a new code. Each wrong attempt returns `OTP_INVALID` with `attemptsLeft`. |
| ACC-7 | A new code for the same email can be requested 60 s after the previous one at the earliest → `OTP_COOLDOWN` with `retryAfterSeconds`. |
| ACC-8 | Requesting a new code invalidates every earlier open challenge for that email. |
| ACC-9 | Rate limits: 10 codes per email per rolling 24 h, 30 code requests per IP per rolling hour → `RATE_LIMITED` with `retryAfterSeconds`. |
| ACC-10 | A correct code is single-use. `verifyEmailOtp(challengeId, code, consent?, device)` then signs in to the user owning that email identity, or creates a user in status `onboarding` if none exists (consent required, ACC-25). |
| ACC-11 | The OTP email is sent in the `locale` passed in ACC-1 (`en` or `vi`, default `en`), subject and body from translation keys, and contains no link. |
| ACC-11a | Delivery: the OTP mail, the support inbox copy, the member acknowledgement and the support reply are sent by queued jobs, never inside the request, over SMTP by `component/mailer` (`SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_SECURE`, `MAIL_FROM`), so an SMTP outage delays a code and never fails `requestEmailOtp` (the response of ACC-2 is unchanged). The OTP mail is the job `auth.otp-mail` on its own `auth` lane (5 attempts, 2 s backoff doubling, 30 s per attempt, so a code arrives well inside ACC-4); its payload is the challenge id and the locale only. The code waits in the cache beside the challenge, sealed with AES-256-GCM under a key derived from the OTP secret (ACC-5), and goes with it: a job for an expired, used or replaced challenge (ACC-8) sends nothing, a transport failure is retried, a template failure is not. The support mails are the job `support.mail` (3 attempts, exponential backoff). Logs carry the message id, never the code. Dev uses Mailpit (SMTP 1025, UI 8025). |

## Google and Apple

| ID | Rule |
|---|---|
| ACC-13 | The client performs the native Google / Apple sign-in and sends the **id token** (plus the raw nonce for Apple) to `signInWithGoogle` / `signInWithApple`. The API verifies: signature against the provider JWKS (cached ≤ 24 h; a token whose `kid` is not in the cached set refetches the keys at most once a minute per provider, so forged `kid`s cannot hammer the provider), `iss`, `aud` ∈ the configured client IDs (iOS, Android, web), `exp` in the future, and for Apple `nonce == sha256(rawNonce)`. Any failure → `INVALID_ID_TOKEN`. No Auth0 or third-party broker. |
| ACC-14 | An identity is keyed by `(provider, sub)`, never by email. |
| ACC-15 | If `(provider, sub)` is unknown and the token has `email_verified = true` and that email equals an existing user's email identity, the new identity is linked to that user. Otherwise a new user is created (consent required, ACC-25). |
| ACC-16 | Apple sends name and email only on the first sign-in; the API stores them then. An Apple private-relay email is a valid contact email. |
| ACC-17 | For Apple, the client also sends the `authorizationCode` on sign-in; the API exchanges it for a refresh token and stores it encrypted, so it can revoke the Apple grant on account deletion (ACC-63). |

## Welcome screen (mobile)

- Social buttons (Apple, Google, Facebook) show only when that provider is configured on the device build (Google: a client id env var; Facebook: app id; Apple: platform availability). The "OR" divider before the e-mail / phone buttons shows only when at least one social button is visible.
- E-mail and phone codes are entered in six digit boxes (one hidden input underneath, so autofill and paste work).

## Facebook sign-in

Phase: 🔵 Post-MVP (NOL-64).

| ID | Rule |
|---|---|
| ACC-170 | A fourth provider, `FACEBOOK`, on `signInWithFacebook` and `linkFacebookIdentity`. Input: `token`, `kind` (`ACCESS_TOKEN` \| `LIMITED_LOGIN`) and `nonce` (Limited Login only), plus `consent` and `device` on sign-in. Any verification failure → `INVALID_ID_TOKEN`. |
| ACC-171 | `ACCESS_TOKEN` (Android, web): the API calls Graph `debug_token` with the app token (`FACEBOOK_APP_ID\|FACEBOOK_APP_SECRET`) and requires `is_valid`, `app_id` equal to the configured app, and `expires_at` in the future (0 = never expires). It then reads `/me?fields=id,email,first_name`; `id` is the subject. |
| ACC-172 | `LIMITED_LOGIN` (iOS, which has no access token without App Tracking consent): the token is an OIDC JWT verified against the Facebook JWKS (`https://www.facebook.com/.well-known/oauth/openid/jwks/`, cached and refetched as ACC-13): signature, `iss = https://www.facebook.com`, `aud` = the Facebook app id, `exp`, and `nonce` equal to the raw nonce the client generated. `sub` is the subject; `email` and `given_name` are read from the claims when present. |
| ACC-173 | Data we read: the subject, the email (only if present) and the first name. Nothing else; no friends, photos or posts, and the access token is never stored. |
| ACC-174 | A Facebook email is never trusted to link accounts: Facebook does not guarantee the member proved they own it, so ACC-15 and ACC-93 do not apply to it. Unknown `(FACEBOOK, id)` whose email equals an existing user's email identity or `user.email` → `IDENTITY_IN_USE` and nothing is created; the owner signs in their usual way and links Facebook from Settings (ACC-176). With an unused email or no email a user is created (consent required, ACC-25); without one the member adds an email later (ACC-48). |
| ACC-175 | Ban list: `facebook:<id>` is checked and written like `google:<sub>` (ACC-70, ACC-71, ACC-94). |
| ACC-176 | A signed-in member links Facebook from Settings (ACC-21): same verification and `IDENTITY_IN_USE` / `LAST_IDENTITY` rules; a member has at most one Facebook identity (ACC-20 becomes 1–5 identities). `user.email` falls back to the Facebook email after Apple (ACC-23). |
| ACC-177 | Clients: iOS uses Limited Login with a random nonce; Android uses the classic login with `public_profile` and `email` and sends the access token; web loads the Facebook JS SDK on demand, calls `FB.login` with the same permissions and sends the access token. Cancelling is silent. Welcome and Settings (ACC-120, ACC-129) show "Continue with Facebook" / "Link Facebook" wherever Google is shown. |
| ACC-178 | Config: `FACEBOOK_APP_ID`, `FACEBOOK_APP_SECRET` (API), `EXPO_PUBLIC_FACEBOOK_APP_ID`, `EXPO_PUBLIC_FACEBOOK_CLIENT_TOKEN` (mobile), `NUXT_PUBLIC_FACEBOOK_APP_ID` (web). Unset → the button is hidden on the clients and the API answers `INVALID_ID_TOKEN`. |

## Identities

| ID | Rule |
|---|---|
| ACC-20 | A user has 1–4 identities: at most one `email`, one `phone`, one `google`, one `apple`. An email (lower-cased) and a `(provider, sub)` belong to at most one user (unique constraints). |
| ACC-21 | A signed-in member can link another identity from Settings: Google / Apple by id token (ACC-13), email by OTP to that address (ACC-1–ACC-10). If it belongs to another user → `IDENTITY_IN_USE`. |
| ACC-22 | Unlinking is allowed only while at least 1 other identity remains → else `LAST_IDENTITY`. |
| ACC-23 | `user.email` (where account emails go) is the email identity if present, else the email from the Google identity, else from the Apple one. |

## Consent

| ID | Rule |
|---|---|
| ACC-25 | Creating a user requires `consent = { tosVersion, privacyVersion }` equal to the current versions in app config. Missing → `CONSENT_REQUIRED`; stale → `CONSENT_OUTDATED`. No user row is created in either case. The client shows the ToS / Privacy checkbox before it requests a code or opens the Google / Apple sheet, so the consent is always sent. |
| ACC-26 | Each acceptance is an append-only row: `user_id`, `document` (`tos` \| `privacy`), `version`, `accepted_at` (server time, UTC), `ip`, `platform` (`ios` \| `android` \| `web`), `app_version`. |
| ACC-27 | When a new ToS or Privacy version is published, every member must accept it again: all API calls except `acceptConsent`, `signOut`, `deleteAccount` and the legal-document queries return `CONSENT_REQUIRED` until they do. |

## Sessions

| ID | Rule |
|---|---|
| ACC-30 | Access token: JWT signed by the API (HS256 or EdDSA), TTL 15 min, claims `sub` (user id), `sid` (session id), `typ = member`. |
| ACC-31 | Refresh token: 256-bit random opaque string, stored as SHA-256 hash, TTL 30 days sliding (each refresh extends it by 30 days from now). Every refresh returns a new pair and invalidates the old refresh token (rotation). |
| ACC-32 | Presenting an already-rotated refresh token revokes that session → `SESSION_REVOKED`. Clients must serialise refresh calls. |
| ACC-33 | A session belongs to one device: `device_id` (UUID generated and persisted by the client), `platform`, `device_name`, `app_version`, `last_used_at`, `ip`. Signing in again on the same `device_id` revokes that device's previous session. |
| ACC-34 | A user has at most 10 active sessions; creating the 11th revokes the one with the oldest `last_used_at`. |
| ACC-35 | Settings lists active sessions (device name, platform, last used, "this device"). |
| ACC-36 | Every request checks that the `sid` is still active (cached session state); revocation takes effect on the next request, not at access-token expiry. The same member token check refuses a member whose status is `deleted`, `suspended` or `banned` with `UNAUTHENTICATED`, like a revoked session: the cached state carries the status and a status change drops it, so a ban or suspension is enforced on the next request even before its session revocation (ACC-39) is seen. |
| ACC-37 | Sign out revokes the current session and deletes its push token. |
| ACC-38 | Sign out everywhere revokes every session of the user, including the current one, and deletes all their push tokens. |
| ACC-39 | Suspension, ban and deletion revoke all sessions of the user in the same transaction as the status change. |

| ID | Rule |
|---|---|
| ACC-40 | Refresh call: `refreshSession` (body `{ refreshToken }`) returns `{ accessToken, refreshToken }` (the new pair, ACC-31). The device is read from the `x-device-id` header. Any refusal (`SESSION_REVOKED`, expired or unknown token) is a problem+json error (ENG-51); the client then deletes its stored tokens and shows the signed-out state. A network failure keeps the session. |
| ACC-41 | Client storage: the refresh token and the device id live in the OS secure store (Keychain / Keystore); the access token is kept in memory only. The client refreshes when the access token expires within 30 s or a call returns `UNAUTHENTICATED`, with one refresh in flight at a time (ACC-32), then retries the call once. |
| ACC-179 | Sign-in switches the session atomically: the tokens are stored, then the signed-in state is set, and the mobile query cache is cleared in the same render as that state change, so the first screen after sign-in (onboarding) queries with the new token and never shows signed-out data. The auth header is read from the store at request time. "Try again" on a load error refetches from the network. |

## Onboarding

Onboarding is one step: the name. Phone, email and social sign-in all create the user in
status `onboarding` (ACC-10, ACC-15, ACC-152, ACC-174); setting the name moves it to `active`.

| ID | Rule |
|---|---|
| ACC-180 | `me` returns `onboarding { completed, nextStep }` with `nextStep` `NAME` (no valid name yet) or `DONE`. There are no other onboarding steps: no date of birth, gender, photos or location are asked for. |
| ACC-181 | Name: 1–30 characters after trimming (`FIRST_NAME_MAX` in `@repo/core`); Unicode letters (Vietnamese diacritics included), spaces, `-` and `'` only (`FIRST_NAME_PATTERN`) → else `INVALID_FIRST_NAME`. `updateOnboarding({ name })` saves it; the same rule applies when the member changes it later. The client checks it locally first and prefills it from the Google / Apple / Facebook name when there is one. |
| ACC-182 | `completeOnboarding` requires a valid name plus the current consent (ACC-25) → else `ONBOARDING_INCOMPLETE` with `nextStep` (or `consentRequired: true`). It sets status `active` and is idempotent once done. |
| ACC-183 | Clients (mobile onboarding entry, ACC-127; web the same route): one screen with the name field and "Continue", which calls `updateOnboarding` then `completeOnboarding` and routes to the signed-in home. |

## Member directory

The list of other members, and the entry point of the chat, block and report demos.
Module `users`; photos come from the photos module port, blocks from the safety one
(ENG-583).

| ID | Rule |
|---|---|
| ACC-190 | `members` (`GET /v1/members`, `MemberAuth`, query `first`, `after`) lists members in status `active`, except the caller and except every member the caller blocked or who blocked the caller (SAF-1). The block filter is part of the query (not applied after paging), so a page is never short because of blocks. `onboarding`, `hidden`, `suspended`, `banned` and `deleted` members are never listed. |
| ACC-191 | Paged per ENG-61: `{ data, pageInfo }`, newest first by sign-up (`created_at` desc, tie on `id` desc); the cursor carries both. `first` defaults to 20, max 50. The order and the name search are index-backed (`users_directory_idx`, `users_first_name_trgm_idx`, ENG-600), so a page costs the same at any member count. |
| ACC-192 | A row is `{ id, name, photoUrl }`: `photoUrl` is a signed URL of the first photo (lowest position) of the member's gallery ([Photos](/specs/boilerplate/photos)), `null` when the gallery is empty. Nothing else: never email, phone, status or sign-up date. Photos of a page are read in one batch call (fixed number of queries). |
| ACC-193 | `member` (`GET /v1/members/{memberId}`) returns `{ member }` with the ACC-192 fields. The caller's own id, an unknown id, a member not `active` or a pair blocked in either direction → `NOT_FOUND`, with no hint which (P3.4). |
| ACC-194 | Demo entry point: from a row (or the `member` view) the client opens a conversation with chats `createConversation({ memberId })` ([Chat](/specs/boilerplate/chat)), blocks with `blockUser` and reports with `reportUser` ([Safety](/specs/boilerplate/safety)). After a block the member is gone from the list on the next fetch (ACC-190); the client also removes the row at once. |
| ACC-195 | Clients: a "Members" screen (mobile tab, web `/app/members`) shows the list with infinite scroll, a placeholder avatar when `photoUrl` is null, pull-to-refresh, and an empty state "No members yet". Tapping a row opens the member view (photo, name, "Message", "Block", "Report"). |

## Recovery and change email

| ID | Rule |
|---|---|
| ACC-45 | A member who lost access to their email signs in with a linked Google or Apple identity and lands in the same account. |
| ACC-46 | A member with no other identity has no self-service recovery; the sign-in screen links to Support. |
| ACC-47 | Change email: the signed-in member enters a new email, receives an OTP there (ACC-1–ACC-10), and on success the email identity is replaced. If the new email belongs to another user → `IDENTITY_IN_USE`. A notice is sent to the old address: "Your email was changed. If this wasn't you, contact support." |
| ACC-48 | A member signed in only with Google / Apple can add an email identity the same way (ACC-21). |

## Delete account

| ID | Rule |
|---|---|
| ACC-60 | Settings → Delete account → confirm screen → `deleteAccount`. No OTP or password is required. In one transaction: status `deleted`, `deleted_at = now`, all sessions revoked and push tokens deleted, every open conversation of the member closed (the other member sees it closed, with no reason, P3.2). The member disappears from the member directory (ACC-190) immediately. The confirm screen states that an App Store / Google Play subscription must be cancelled in the store. |
| ACC-61 | 30 days after `deleted_at`, a purge job hard-deletes the name, photos (database rows and storage objects), identities, sessions and consent rows. Kept: ban-list hashes (ACC-70), reports about the user and their evidence (180 days, P4.3), audit log entries, and anonymous counters. |
| ACC-62 | Signing in with an identity of a `deleted` account within the 30 days returns `ACCOUNT_PENDING_DELETION` with `purgeAt`. The client offers "Restore account"; `restoreAccount` sets status back to `active` (or `onboarding` if it never finished) with name, photos and blocks intact. Closed conversations stay closed. |
| ACC-63 | On deletion the API revokes the user's Apple grant (Apple `revoke` endpoint) if an Apple identity exists. Failure is retried by the purge queue and does not block deletion. |
| ACC-64 | Deleting a banned or suspended account is allowed; the ban-list entries remain. |

## Ban list

| ID | Rule |
|---|---|
| ACC-70 | Banning a user adds every identity value of that user to the ban list as `HMAC-SHA256(serverSecret, value)`: the canonical email (ACC-73), each `google:<sub>` and `apple:<sub>`. |
| ACC-71 | OTP verification or Google / Apple sign-in whose value is on the ban list returns `ACCOUNT_BANNED` and creates no user. The refusal carries the appeal fields of [MOD-81](/specs/boilerplate/moderation#appeals). |
| ACC-72 | Linking or changing to a banned identity returns `ACCOUNT_BANNED` and does not change the account. |
| ACC-73 | Canonical email for ban checks: trim, lower-case, drop everything from `+` to `@` in the local part; for `gmail.com` and `googlemail.com` also remove dots in the local part and use `gmail.com`. Identity uniqueness (ACC-20) uses the plain lower-cased email, not the canonical one. |
| ACC-74 | (withdrawn) |

## Phone sign-in

Phase: 🔵 Post-MVP (NOL-63).

| ID | Rule |
|---|---|
| ACC-150 | A phone number is a fourth sign-in method (`PHONE` identity, at most one per user, unique across users). The client sends the number in international form (country picker plus national number, typed as `+84 912 345 678` or national digits with the picked country). The API parses it with `libphonenumber-js`, rejects what is not a valid mobile number → `INVALID_PHONE`, and stores the **E.164** form (`+84912345678`) as `provider_user_id` and in `users.phone`. Spaces, dashes, brackets and a trunk `0` never reach the database. |
| ACC-151 | Country allowlist: only numbers of the countries in `SMS_ALLOWED_COUNTRIES` (ISO codes, default `VN`) can receive a code → `PHONE_COUNTRY_NOT_ALLOWED`. This is the main SMS-pumping defence; the list grows with the launch markets. The mobile and web pickers list only these countries (`phoneCountries` query). |
| ACC-152 | `requestPhoneOtp(phone, locale)` and `verifyPhoneOtp(challengeId, code, consent?, device)` mirror ACC-1 / ACC-10. The OTP rules are the email ones, shared in the `auth` OTP use cases (`module/auth/biz/otp.go`): 6-digit CSPRNG code (ACC-3), 10 min TTL (ACC-4), HMAC-hashed with the challenge id (ACC-5), 5 attempts (ACC-6), 60 s cooldown per number (ACC-7), a new code kills older open challenges for that number (ACC-8). A challenge records its kind (`EMAIL` or `PHONE`, and the same for the change and link challenges of ACC-101, ACC-157, ACC-158): a verify call accepts only a challenge of its own kind and answers any other one as an unknown challenge (`OTP_EXPIRED`), so a code mailed to an address never signs in by phone or the reverse. The response is identical whether or not the number belongs to an account or is banned (ACC-2); a ban shows only after the code is verified. A correct code signs in to the user owning the number, or creates a user in status `onboarding` (consent required, ACC-25). A phone-only user has no email: `users.email` holds the placeholder `phone-<userId>@phone.invalid` (never mailed, never shown, `.invalid` is skipped by the ban list), and `AuthUser.email` / `Me.email` are null. |
| ACC-153 | Limits (rolling windows, `RATE_LIMITED` with `retryAfterSeconds`): per number 5 codes / 24 h; per IP 10 / hour and 30 / day; per prefix (calling code plus the first 4 national digits) 60 / hour and 300 / day; per country 2000 / day. Limits are checked before the SMS is sent; a refused request sends nothing. |
| ACC-154 | Spike alert: when any prefix or country counter passes 50% of its cap the API logs `sms_spike` at error level once per window (picked up by the error tracker); at the cap, requests are refused (ACC-153). Delivery failures are logged with the provider message id, never the code. |
| ACC-155 | Provider: `sms.Sender` interface of `component/sms` (`Send(ctx, to, body)`), chosen by `SMS_PROVIDER`: `stub` (default outside production; logs the message including the code, and **refuses to start in production**), `twilio` (Twilio Programmable Messaging, plain REST: `TWILIO_ACCOUNT_SID`, `TWILIO_AUTH_TOKEN`, `TWILIO_MESSAGING_SERVICE_SID` or `TWILIO_FROM`) or `email` (demo only: each SMS is queued as the `sms-sandbox` email, through the mail queue and SMTP of the email OTP, to `<E.164 digits without +>@<SMS_EMAIL_DOMAIN>` (default `phone.test`, reserved by RFC 2606, so `+84901234567` → `84901234567@phone.test`; `smsSandboxAddress` in `@repo/core`), for a shared catch-all inbox such as Mailpit; the email says it is a demo SMS for that number and quotes the SMS text, framed in the `locale`; it logs neither the number nor the text. It **refuses to start when `APP_ENV=production`** (`APP_ENV`, not `NODE_ENV`: a demo runs `NODE_ENV=production`) **and when `SMTP_HOST` is not a catch-all** (`localhost`, `127.0.0.1`, `::1`, or a host containing `mailpit` or `mailhog`), so codes never reach a real mail provider). Only delivery differs between providers: the allowlist (ACC-151), the limits (ACC-153), the cooldown and the code rules (ACC-152) apply to all three, and the ACC-158 notice goes through the same provider. Verify is not used because the code is generated and checked by our own OTP use cases. Another gateway (e.g. eSMS for Vietnam) is a new driver sub-package behind the same interface. The SMS text is `<code> is your Boilerplate code. It expires in 10 minutes.` in EN or VI per the `locale`. |
| ACC-156 | Ban list: banning a user adds every phone identity as `HMAC-SHA256(secret, E.164)` with kind `PHONE` (ACC-70). Verifying a code, linking and changing check the hash first → `ACCOUNT_BANNED` (ACC-71, ACC-72) and create / change nothing. Admins can add a raw phone (hashRaw keeps `+` and digits only). |
| ACC-157 | Link phone (Settings): `requestPhoneLink(phone, locale)` then `confirmPhoneLink(code)`. It adds the `PHONE` identity. A number that belongs to another user → `IDENTITY_IN_USE`; banned → `ACCOUNT_BANNED`. |
| ACC-158 | Change phone: the same two calls when the member already has a phone identity. The OTP goes to the **new** number; on success the identity is replaced and the **old** number gets one SMS notice in the member's language: "Your Boilerplate account phone number was changed to one ending in {last 2 digits}. If this wasn't you, contact support." It is best effort (sent after the change commits, a gateway failure is logged and never fails or delays the change) and only sent when a previous number existed and differs. Linking a first phone (ACC-157) sends no notice. |
| ACC-159 | Recovery: a member who lost the phone signs in with a linked Google / Apple / email identity (ACC-45) and changes the number (ACC-158). A phone-only member has no self-service recovery (ACC-46); the sign-in screen links to Support. Unlinking the phone follows ACC-22. Carriers recycle numbers; a number returned to the carrier and re-registered by someone else can sign in to the old account, which is accepted and mitigated only by the member linking a second method. |
| ACC-160 | Clients: phone entry has a country picker (allowed countries only, default from the device region else `VN`), a national-number field and a "Send code" button. The code field uses `textContentType="oneTimeCode"` / `autoComplete="sms-otp"` (iOS and Android autofill; on Android the SMS carries the app hash when one is configured), submits on the 6th digit, counts down to `resendAvailableAt`. Errors reuse the email texts plus `INVALID_PHONE` and `PHONE_COUNTRY_NOT_ALLOWED`. `requestPhoneOtp` returns `{ challenge, phone }`, `phone` being the number normalised to E.164. Demo hint: when the client has a demo inbox URL (`NUXT_PUBLIC_DEMO_INBOX_URL` on web, `EXPO_PUBLIC_DEMO_INBOX_URL` on mobile, with the API on `SMS_PROVIDER=email`), the SMS code screen adds one line "Demo: the SMS is not sent; read the code in the demo inbox under {address}." linking to `<inbox>/search?q=to:<address>` (`smsSandboxSearchUrl`; the domain is `NUXT_PUBLIC_DEMO_SMS_EMAIL_DOMAIN` / `EXPO_PUBLIC_DEMO_SMS_EMAIL_DOMAIN`, default `phone.test`); without an inbox URL nothing shows. Welcome adds "Continue with phone". Settings shows the phone with "Change" and, if absent, "Add phone number". |

## Admin accounts

| ID | Rule |
|---|---|
| ACC-80 | Admins are a separate table and token type. There is no admin self sign-up: the first admin is seeded, later admins are created by an admin in the console. |
| ACC-81 | Admin sign-in is email + password. Password ≥ 12 characters, hashed with argon2id. |
| ACC-82 | TOTP 2FA (RFC 6238, SHA-1, 6 digits, 30 s step, ±1 step tolerance) is mandatory; an admin without TOTP must set it up before any other admin call. Setup issues 10 single-use recovery codes (stored hashed). A new secret is 160 random bits (RFC 4226's recommended length). A time step is accepted once: the account stores the last step it accepted, and a code for that step or an earlier one is refused as a wrong code (counted by ADM-15), so an observed code cannot be replayed inside its window. |
| ACC-83 | 5 failed password or TOTP attempts within 15 min lock the admin account for 15 min → `ADMIN_LOCKED`. |
| ACC-84 | Admin access token: `typ = admin`, TTL 15 min; refresh token absolute TTL 12 h (no sliding). Member tokens are rejected on admin operations and admin tokens on member operations → `UNAUTHENTICATED`. |
| ACC-85 | Admin roles: `moderator`, `admin`. Every admin sign-in, failed sign-in, TOTP reset and admin creation is written to the audit log. |
| ACC-86 | Admin authority is RBAC: a role grants a fixed set of `resource:verb` permissions (`ROLE_PERMISSIONS` in `packages/core` `rbac.constant.ts`, the only source; there are no role tables), and every admin operation checks one permission. The role → permission table is the one in admin.md (Roles and permissions); role and admin management needs `admin:write` (ADM-3). `moderator` is the default role for newly created admins. There is no bypass flag: the first admin (`seed:admin`) has the `admin` role like any other. |

## API contract (auth module)

| ID | Rule |
|---|---|
| ACC-90 | Operations: `requestEmailOtp`, `verifyEmailOtp`, `signInWithGoogle`, `signInWithApple`, `signInWithFacebook`, `refreshSession`, `signOut`, `signOutEverywhere`, `mySessions`, `revokeSession`, `acceptConsent`. Sign-in operations return `AuthPayload { accessToken, refreshToken, accessTokenExpiresAt, user, isNewUser, needsConsent }`. |
| ACC-91 | Errors are problem+json bodies (ENG-51) carrying `{ code, ...extra }` with the codes below (`attemptsLeft`, `retryAfterSeconds`, `until`, `purgeAt` as named in the rules). |
| ACC-92 | Existing members whose accepted versions are stale get `needsConsent = true` on sign-in and refresh; the member auth middleware then answers every call except the ACC-27 list with `CONSENT_REQUIRED`. Operations outside the list use `MemberAuth`, the exceptions its skip-consent variant (ENG-68). |
| ACC-93 | A verified email shared by two identities links them (ACC-15) in both directions: an OTP for an address a Google / Apple identity already verified signs in to that user. |
| ACC-94 | The ban list is read through the `BAN_LIST_CHECKER` hook with the canonical email (ACC-73) and `google:<sub>` / `apple:<sub>`, before any user or session is created and on every sign-in. Until moderation binds the real implementation nobody is banned. |
| ACC-95 | Member and staff tokens share the RS256 key pair; `typ = member` tokens are rejected by the staff guard and tokens without it by the member guard. |
| ACC-96 | Not yet built: push-token cleanup on sign-out and deletion (comes with the notifications module, on `users.deleted`). |

## API contract (users module)

| ID | Rule |
|---|---|
| ACC-100 | Operations: `me`, `updateOnboarding`, `completeOnboarding` (ACC-180..182), `members`, `member` (ACC-190..195), `updateLocale`, `myIdentities`, `linkGoogleIdentity`, `linkAppleIdentity`, `unlinkIdentity`, `requestEmailChange`, `confirmEmailChange`, `deleteAccount`, `restoreAccount`, `requestDataExport`, `myDataExport`, `downloadDataExport` (ACC-140..145). Errors use the ACC-91 shape. `deleteAccount` is open before consent (ACC-27); `restoreAccount` needs no session. |
| ACC-101 | Change email: `requestEmailChange(newEmail, locale?)` checks the address (`INVALID_EMAIL`; `IDENTITY_IN_USE` when another user has it as an email identity, an identity email or `user.email`; `ACCOUNT_BANNED` per ACC-72), then sends the OTP through the auth OTP service, so ACC-1 to ACC-11 (cooldown, rate limits, attempts) apply. The pending change lives 10 minutes per user; a new request replaces it. `confirmEmailChange(code)` verifies it (`OTP_*` errors as in auth; no pending change → `OTP_EXPIRED`), replaces or adds the `EMAIL` identity, sets `user.email` to it (ACC-23) and sends the ACC-47 notice to the previous address. |
| ACC-106 | Linking (ACC-21): `linkGoogleIdentity(idToken)` and `linkAppleIdentity(identityToken, rawNonce, authorizationCode?)` verify the token as in ACC-13 and return the linked identity. Already linked to the caller → returned as is. Linked to another user, or the caller already has a different identity of that provider (ACC-20) → `IDENTITY_IN_USE`. A banned value → `ACCOUNT_BANNED` (ACC-72). Adding an email identity is `requestEmailChange` / `confirmEmailChange` (ACC-48). |
| ACC-107 | Apple grant (ACC-17, ACC-63): `signInWithApple` and `linkAppleIdentity` take an optional `authorizationCode`. The API exchanges it at Apple's token endpoint with a client secret signed by the Sign in with Apple key (`APPLE_TEAM_ID`, `APPLE_KEY_ID`, `APPLE_PRIVATE_KEY`) for the token's `aud`, and stores the refresh token AES-GCM encrypted on the identity with that client id. A failed exchange is logged and never fails the sign-in. Deleting the account, or unlinking the Apple identity, queues a revoke job on the `users` queue (10 attempts, exponential backoff) that does not block the deletion. Without the key configured both steps are skipped. |
| ACC-102 | `unlinkIdentity(id)` → `LAST_IDENTITY` when it is the only one, `NOT_FOUND` when it is not the caller's. After unlinking, `user.email` is recomputed by ACC-23. |
| ACC-103 | Restore: signing in to a `deleted` account returns `ACCOUNT_PENDING_DELETION` with `purgeAt` and a `restoreToken` (single-use, 15 min; `null` once the purge date passed). `restoreAccount(restoreToken, device)` returns an `AuthPayload` for the restored account. An unknown, used or expired token, or an account past its purge date → `RESTORE_UNAVAILABLE`. A suspension in force at deletion comes back with the account (`ACCOUNT_SUSPENDED`, no session); a banned account cannot be restored (`ACCOUNT_BANNED`). |
| ACC-104 | `deleteAccount(reason?)` stores the optional reason (≤ 500 characters, removed by the purge) and returns `{ deletedAt, purgeAt }`. It emits `users.deleted`; the chats and notifications modules close the member's conversations and drop push tokens on it. Other modules use `UsersService.isActiveMember` (status `ACTIVE`) or filter on status. |
| ACC-105 | The purge is a delayed job on the `users` lane (`users.purge-account`, ENG-588) at `purgeAfter` (`deleted_at` + 30 days). It re-reads the user and does nothing if the account was restored. It deletes every storage object and file row the member uploaded (photos included), photo rows, sessions, identities and consent rows, clears the name and replaces the email with a tombstone address. The user row stays so reports, ban-list entries and audit entries keep their reference. It then emits `users.purged`; push tokens and messages (anonymised, author shown as "Deleted user") are handled by their modules on that event. |
| ACC-108 | An hourly sweep re-enqueues purges lost from the queue: accounts in `deleted` with `purgeAfter` more than 1 hour in the past and no `purgedAt` (500 per run, oldest first). A missing job is added again with the same job id, a failed one is retried. The job's own re-check keeps a duplicate harmless. |

## Mobile client (auth screens)

| ID | Rule |
|---|---|
| ACC-120 | Welcome offers "Continue with Apple" (iOS only, when available), "Continue with Google" and "Continue with email", with small print "By continuing you agree to the Terms of Service and Privacy Policy" linking both pages. Tapping a sign-in button is the acceptance for a new account, so every sign-in call sends the current `consent` (ACC-25): the email code is burned before the API knows whether the account is new, so it cannot be asked for afterwards. For existing members the API ignores it. |
| ACC-121 | The client reads the current versions from the public `legalDocumentVersions` query right before each sign-in and `acceptConsent`; a document with no published version counts as version `1`, as on the API. |
| ACC-122 | Email: the address is checked locally, then `requestEmailOtp` is sent with the current UI language. The code screen autofills the one-time code, submits on the 6th digit, counts down to `resendAvailableAt` before "Send a new code", and shows `OTP_INVALID` with `attemptsLeft`; after `OTP_LOCKED` or `OTP_EXPIRED` only a new code can be requested. |
| ACC-123 | Routing reads the `user` and `needsConsent` of the last sign-in or refresh payload, kept with the refresh token in the secure store: signed out → Welcome; `needsConsent` → Consent (Terms and Privacy checkboxes, links open the web legal pages in the in-app browser, then `acceptConsent`; Sign out is offered); status `ONBOARDING` → onboarding; else the tabs. A cold start while signed in refreshes at once so a stale snapshot is corrected. |
| ACC-124 | Sign out calls `signOut` (ACC-37) and clears the local session even when the call fails (offline). |
| ACC-125 | A sign-in that returns `ACCOUNT_PENDING_DELETION` opens the Restore screen: "Restore your account?" with the purge date, "Restore account" (`restoreAccount` with the error's `restoreToken`, then the payload is stored as a sign-in) and "Not now" (back to Welcome). Without a token (purge date passed) only the unavailable message and "Not now" are shown. |
| ACC-126 | Apple sign-in sends the `authorizationCode` from the native sheet (ACC-17, ACC-107). |
| ACC-127 | Members in status `ONBOARDING` land on the onboarding entry, which reads `me.onboarding.nextStep` and opens the name step (ACC-183); a `me.status` other than `ONBOARDING` updates the stored snapshot so routing moves on to the tabs. |
| ACC-128 | Settings (opened from the Profile tab) lists the account email and the linked sign-in methods. Change email: new address checked locally → `requestEmailChange` with the UI language → the code screen (autofill, submits on the 6th digit, resend countdown) → `confirmEmailChange`; errors use the auth texts plus `IDENTITY_IN_USE`. A member without an email identity adds one the same way (ACC-48). |
| ACC-129 | Sign-in methods: each identity with Unlink (confirm dialog; `LAST_IDENTITY` is also checked locally), then "Link Google" / "Link Apple" (iOS, when available) for the missing providers through the native sheets (`linkGoogleIdentity`, `linkAppleIdentity` with the `authorizationCode`). |
| ACC-130 | Sign out asks for confirmation, then ACC-124. Sign out everywhere asks for confirmation, calls `signOutEverywhere` (ACC-38) and clears the local session; offline it keeps the session and shows the network error, because the other devices would stay signed in. |
| ACC-131 | Delete account is its own screen: what happens now (gone from the member directory at once, conversations close), the 30-day restore window (ACC-61, ACC-62), the store subscription notice (ACC-60) and an optional reason (≤ 500 characters). A confirm dialog calls `deleteAccount(reason?)`; on success the analytics id is reset and the local session cleared, which routes to Welcome. |
| ACC-110 | (withdrawn → ACC-125) |
| ACC-111 | (withdrawn → ACC-126) |
| ACC-112 | (withdrawn → ACC-127) |

## Data export

Phase: 🔵 Post-MVP (NOL-65).

A member can ask for a copy of their personal data and gets a download link by email.

| ID | Rule |
|---|---|
| ACC-140 | Settings → "Download my data" calls `requestDataExport`. It creates a `DataExport` row (`status`, `requested_at`, `ready_at`, `expires_at`, `file_key`) with status `PENDING` and queues a job on the `users` queue. A member gets one request per 24 hours (counted from `requested_at` of their latest non-`FAILED` export); another one earlier → `EXPORT_RATE_LIMITED` with `retryAt`. Allowed for `onboarding`, `active` and `hidden` members; not for `deleted`, `suspended` or `banned` ones (they cannot sign in). |
| ACC-141 | The job builds one ZIP and stores it under the private prefix `exports/<userId>/<exportId>.zip` (never public). Contents:<br>• `account.json`: id, email, phone, name, locale, time zone, status, created at, linked sign-in methods (provider and email only, never tokens or secrets).<br>• `photos/`: the original files of the member's gallery photos (not deleted ones), named by position, plus `photos/photos.json` (position, upload date).<br>• `messages.json`: only the messages the member sent (text or "photo" marker, sent at, conversation id, the other member's name). Messages received are not included, and chat photos are not included.<br>• `blocks_reports_made.json`: blocks the member made and reports they filed (reasons, details, context, date, status). Not included: reports **about** the member, moderation notes, internal flags and risk scores, other members' data beyond a name, and the ban list.<br>• `consents.json`: accepted document, version, date, platform.<br>• `subscriptions.json`: store transactions (store, product, dates, status) and entitlements. No receipts payloads.<br>• `README.txt`: what each file holds. |
| ACC-142 | When the file is stored the row becomes `READY` with `ready_at` and `expires_at = ready_at + 7 days`, and the member gets the `data-export-ready` email (EN / VI by the member's locale) with a link to the web app's data page (`/app/settings/data`). The page needs a signed-in session; signed out, it asks to sign in first. The email carries no file and no storage URL. |
| ACC-143 | `downloadDataExport(id)` (member only, own export, status `READY`, not expired) returns a storage URL valid 5 minutes. A foreign or unknown id → `NOT_FOUND`; expired → `EXPORT_EXPIRED`; not ready → `EXPORT_NOT_READY`. |
| ACC-144 | An hourly sweep sets exports past `expires_at` to `EXPIRED` and deletes their file from storage; `file_key` becomes null. The row stays for the status display and the 24-hour limit. A job that fails after its retries sets `FAILED` (shown as "Something went wrong, try again"); it does not use up the 24-hour allowance. The account purge (ACC-61) deletes export rows and files. |
| ACC-145 | `myDataExport` returns the member's latest export or null. Clients show the status (requested / ready until `expires_at` / expired) and a "Download" button when ready; while it is requested the screen refetches every 3 s, so it turns to Download without being reopened, and "Request" stays disabled; mobile opens the URL from ACC-143 in the browser, web navigates to it. The Settings entry sits next to Delete account on both mobile and web. |

## Post-MVP

- Nothing pending in this file.

## Error codes

| Code | Rule |
|---|---|
| `INVALID_EMAIL` | ACC-1 |
| `INVALID_PHONE` / `PHONE_COUNTRY_NOT_ALLOWED` | ACC-150, ACC-151 |
| `OTP_EXPIRED` | ACC-4 |
| `OTP_INVALID` | ACC-6 |
| `OTP_LOCKED` | ACC-6 |
| `OTP_COOLDOWN` | ACC-7 |
| `RATE_LIMITED` | ACC-9 |
| `INVALID_ID_TOKEN` | ACC-13 |
| `INVALID_FIRST_NAME` | ACC-181 |
| `ONBOARDING_INCOMPLETE` | ACC-182 |
| `IDENTITY_IN_USE` | ACC-21, ACC-47 |
| `LAST_IDENTITY` | ACC-22 |
| `CONSENT_REQUIRED` / `CONSENT_OUTDATED` | ACC-25, ACC-27 |
| `SESSION_REVOKED` | ACC-32, ACC-40 |
| `ACCOUNT_SUSPENDED` / `ACCOUNT_BANNED` | status table, ACC-71 |
| `ACCOUNT_PENDING_DELETION` | ACC-62 |
| `RESTORE_UNAVAILABLE` | ACC-103 |
| `ADMIN_LOCKED` | ACC-83 |
| `EXPORT_RATE_LIMITED` / `EXPORT_NOT_READY` / `EXPORT_EXPIRED` | ACC-140, ACC-143 |
