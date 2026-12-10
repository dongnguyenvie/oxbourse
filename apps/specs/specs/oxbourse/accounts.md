---
title: Accounts
description: Sign-in with email + password, email OTP (switchable) and Google; linked identities, consent, device sessions, name-only onboarding, member directory, recovery, change email, delete account, data export, ban list, admin accounts.
order: 11
depends_on: ['boilerplate/_index']
prefixes: [ACC]
covers: 'Email + password, email OTP, Google sign-in, identities, consent, sessions, onboarding (name), recovery, change email, delete account, data export, ban list, admin accounts'
---

# Accounts

Module: `auth` (challenges, identities, sessions, admin login) and `users` (user
row, status, consent, deletion). Principles: [P1, P3](/specs/oxbourse/_index). Phase: 🟢 MVP.

A **user** is one account. It has one or more **identities** (ways to sign in),
one or more **sessions** (one per device), a **name** (set in onboarding, ACC-180) and


## Member status

| Status | Set by | Can sign in | Visible to others |
|---|---|---|---|
| `onboarding` | account creation | yes | no |
| `active` | onboarding complete | yes | yes |
| `hidden` | staff hide | yes | no |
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

## Email + password

The open-source demo must run without email delivery (owner decision 2026-12-10), so a member can
sign up and sign in with an email and a password, and the emailed codes of the section above are a
switch.

| ID | Rule |
|---|---|
| ACC-196 | Email + password is a member sign-in method on the one session model (ACC-30..): `signUpWithPassword` and `signInWithPassword` return the `AuthPayload` of ACC-90, like `verifyEmailOtp`. A member's password is one Argon2id hash (PHC string, the API's bounded hashing pool, ENG-602: 64 MiB, 3 passes, 4 lanes, 16-byte salt) in the auth module's `member_passwords` table, purged with the member (ACC-61); the password itself is never stored, logged or returned. |
| ACC-197 | Two switches of the auth module (`.env`): `AUTH_PASSWORD_ENABLED` (default `true`) and `AUTH_EMAIL_CODE_ENABLED` (default `false`). Boot refuses both off, naming `AUTH_PASSWORD_ENABLED`. With codes off, `requestEmailOtp`, `verifyEmailOtp`, `requestStepUpOtp`, `verifyStepUpOtp` and the email change of ACC-47 (which mails a code) answer 403 `AUTH_METHOD_DISABLED`, nothing is mailed, and production needs neither `AUTH_OTP_SECRET` nor `SMTP_HOST`. With passwords off, every password operation answers 403 `AUTH_METHOD_DISABLED`. The public `authMethods` (`GET /v1/auth/methods`) returns `{ password, emailCode, google }` and the web shows only the methods that are on. |
| ACC-198 | A password has 8 to 128 characters (Unicode scalar values) and nothing else is asked; outside the bounds → 422 `WEAK_PASSWORD` with `minLength` and `maxLength`. The bounds are `MEMBER_PASSWORD_MIN_LENGTH` / `MEMBER_PASSWORD_MAX_LENGTH` in `packages/core` and the auth domain (`check:enums` compares them). A request field holds at most 1024 characters (422 `VALIDATION_FAILED` beyond). |
| ACC-199 | `signInWithPassword { email, password, consent?, device }` (`POST /v1/auth/password/sign-in`, public) trims and lower-cases the email, finds its account (the EMAIL identity, else an identity holding the address as verified, so a Google member who set a password signs in too), checks the password in constant time and opens a session after the ban list (ACC-94) and the status rules (suspended, banned, deleted → ACC-62) of every sign-in. An unknown email, an account without a password and a wrong password answer the same 401 `INVALID_CREDENTIALS` after the same Argon2id work (an unknown email is checked against a dummy hash). Rate limits: 10 calls per client address and 10 minutes (as the code operations), 20 password checks per email address and rolling hour, right or wrong → 429 `RATE_LIMITED` with `retryAfterSeconds`. A refused check is logged on the `security` target without the password. |
| ACC-200 | `signUpWithPassword { email, password, consent, device }` (`POST /v1/auth/password/sign-up`, public, 10 per client address and 10 minutes) creates the member in status `onboarding` with the current consent (ACC-25, ACC-180 onboarding next), an EMAIL identity whose address is **not verified** (no code is sent) and the password, in one transaction with `auth.signedUp` (`method = password`), and signs it in (`isNewUser = true`). Invalid email → `INVALID_EMAIL` (ACC-1); an address any account holds (an EMAIL identity, or a member row with it, e.g. a Google account) → 409 `EMAIL_IN_USE`: a sign-up never signs in to an existing account. An unverified address is never linked to another identity (ACC-15 links verified emails only). |
| ACC-201 | Settings: `myPassword` (`GET /v1/auth/password`) → `{ hasPassword }`. `setPassword { password }` (`PUT /v1/auth/password`): with codes on it needs the SEC-9 step-up of the calling session, like other security changes, and sets or replaces the password; with codes off no step-up is possible for a member without a password, so the session alone sets a **first** password and a member who has one answers 409 `PASSWORD_ALREADY_SET`. |
| ACC-202 | `changePassword { currentPassword, newPassword }` (`POST /v1/auth/password/change`): the re-entered password is the proof (no step-up); none set → 409 `PASSWORD_NOT_SET`, wrong → 403 `INVALID_CREDENTIALS` (403, not 401: a signed-in re-entry must not read as an ended session), 10 re-entries per member and rolling hour → `RATE_LIMITED`. On success every other session of the member ends; the calling one stays. With codes off, `verifyStepUpPassword { password }` (`POST /v1/auth/step-up/password`) is the step-up of SEC-9 under the same refusals and limit. |
| ACC-203 | An unverified address can be claimed by its owner: when codes are on and a code sign-in (ACC-10) lands on an EMAIL identity a password sign-up left unverified, the address becomes verified, the password whoever signed up chose is removed (`auth.passwordChanged` `REMOVED`) and every earlier session of the account ends, so a squatter keeps no way in. |
| ACC-204 | `auth.passwordChanged { userId, change }` (`SET` at sign-up or `setPassword`, `CHANGED`, `REMOVED`) is published on the outbox with each password write (ENG-589), the security trail of the password lifecycle; the write and the event commit together. |
| ACC-205 | Password reset: with codes off there is **no** self-service reset (no email can prove the inbox); a member who forgot it can still sign in with a linked Google identity (ACC-45) but cannot replace the password there (`setPassword` answers `PASSWORD_ALREADY_SET`, `changePassword` needs the current one); otherwise Support (ACC-46). This is documented for the demo deployment, which runs with codes off. With codes on, the reset is the code flow: sign in with an emailed code, step up with a code (SEC-9) and `setPassword`. |

## Google

| ID | Rule |
|---|---|
| ACC-13 | The web client performs Google sign-in and sends the **id token** to `signInWithGoogle`. The API verifies: signature against the provider JWKS (cached ≤ 24 h; a token whose `kid` is not in the cached set refetches the keys at most once a minute per provider, so forged `kid`s cannot hammer the provider), `iss`, `aud` ∈ the configured client IDs, `exp` in the future. Any failure → `INVALID_ID_TOKEN`. No Auth0 or third-party broker. |
| ACC-14 | An identity is keyed by `(provider, sub)`, never by email. |
| ACC-15 | If `(provider, sub)` is unknown and the token has `email_verified = true` and that email equals an existing user's email identity, the new identity is linked to that user. Otherwise a new user is created (consent required, ACC-25). |
| ACC-16 | (withdrawn) |
| ACC-17 | (withdrawn) |

## Welcome screen (mobile)

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.


## Facebook sign-in

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.

| ID | Rule |
|---|---|
| ACC-170 | (withdrawn) |
| ACC-171 | (withdrawn) |
| ACC-172 | (withdrawn) |
| ACC-173 | (withdrawn) |
| ACC-174 | (withdrawn) |
| ACC-175 | (withdrawn) |
| ACC-176 | (withdrawn) |
| ACC-177 | (withdrawn) |
| ACC-178 | (withdrawn) |

## Identities

| ID | Rule |
|---|---|
| ACC-20 | A user has 1–4 identities: at most one `email`, one `phone`, one `google`, one `apple`. An email (lower-cased) and a `(provider, sub)` belong to at most one user (unique constraints). |
| ACC-21 | A signed-in member can link another identity from Settings: Google by id token (ACC-13), email by OTP to that address (ACC-1–ACC-10). If it belongs to another user → `IDENTITY_IN_USE`. |
| ACC-22 | Unlinking is allowed only while at least 1 other identity remains → else `LAST_IDENTITY`. |
| ACC-23 | `user.email` (where account emails go) is the email identity if present, else the email from the Google identity. An address ending `.invalid` is a placeholder: the API never shows it as the member's email. |

## Consent

| ID | Rule |
|---|---|
| ACC-25 | Creating a user requires `consent = { tosVersion, privacyVersion }` equal to the current versions in app config (a document nobody has published yet is at version `1`). Missing → `CONSENT_REQUIRED`; stale → `CONSENT_OUTDATED`. No user row is created in either case. The client shows the ToS / Privacy checkbox before it requests a code or opens the Google / Apple sheet, so the consent is always sent. |
| ACC-26 | Each acceptance is an append-only row: `user_id`, `document` (`tos` \| `privacy`), `version`, `accepted_at` (server time, UTC), `ip`, `platform` (`ios` \| `android` \| `web`), `app_version`. |
| ACC-27 | When a new ToS or Privacy version is published, every member must accept it again: all API calls except `acceptConsent`, `signOut`, `signOutEverywhere`, `deleteAccount`, the step-up operations `requestStepUpOtp` / `verifyStepUpOtp` (SEC-9) and the legal-document queries return `CONSENT_REQUIRED` until they do. Requests made with the member's API keys count too, reads and orders alike (XAP-7): a key stops until the member accepts in the app, then works again unchanged. |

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
| ACC-40 | Refresh call: `refreshSession` (body `{ refreshToken }`) returns `{ accessToken, refreshToken }` (the new pair, ACC-31). The device is read from the `x-device-id` header. Any refusal (`SESSION_REVOKED`, expired or unknown token) is a problem+json error (ENG-585); the client then deletes its stored tokens and shows the signed-out state. A network failure keeps the session. |
| ACC-41 | Client storage: the refresh token and the device id live in the OS secure store (Keychain / Keystore); the access token is kept in memory only. The client refreshes when the access token expires within 30 s or a call returns `UNAUTHENTICATED`, with one refresh in flight at a time (ACC-32), then retries the call once. |
| ACC-179 | Sign-in switches the session atomically: the tokens are stored, then the signed-in state is set, and the mobile query cache is cleared in the same render as that state change, so the first screen after sign-in (onboarding) queries with the new token and never shows signed-out data. The auth header is read from the store at request time. "Try again" on a load error refetches from the network. |

## Onboarding

Onboarding is one step: the name. Phone, email and social sign-in all create the user in
status `onboarding` (ACC-10, ACC-15); setting the name moves it to `active`.

| ID | Rule |
|---|---|
| ACC-180 | `me` returns `onboarding { completed, nextStep }` with `nextStep` `NAME` (no valid name yet) or `DONE`. There are no other onboarding steps: no date of birth, gender or location is asked for. |
| ACC-181 | Name: 1–30 characters after trimming (`FIRST_NAME_MAX` in `@repo/core`); Unicode letters (Vietnamese diacritics included), spaces, `-` and `'` only (`FIRST_NAME_PATTERN`) → else `INVALID_FIRST_NAME`. `updateOnboarding({ name })` saves it; the same rule applies when the member changes it later. The client checks it locally first and prefills it from the Google / Apple / Facebook name when there is one. |
| ACC-182 | `completeOnboarding` requires a valid name plus the current consent (ACC-25) → else `ONBOARDING_INCOMPLETE` with `nextStep` (or `consentRequired: true`). It sets status `active` and is idempotent once done. |
| ACC-183 | The web client: one screen with the name field and "Continue", which calls `updateOnboarding` then `completeOnboarding` and routes to the signed-in home. |

## Member directory

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.

| ID | Rule |
|---|---|
| ACC-190 | (withdrawn) |
| ACC-191 | (withdrawn) |
| ACC-192 | (withdrawn) |
| ACC-193 | (withdrawn) |
| ACC-194 | (withdrawn) |
| ACC-195 | (withdrawn) |

## Recovery and change email

| ID | Rule |
|---|---|
| ACC-45 | A member who lost access to their email signs in with a linked Google identity and lands in the same account. |
| ACC-46 | A member with no other identity has no self-service recovery; the sign-in screen links to Support. |
| ACC-47 | Change email: the signed-in member enters a new email, receives an OTP there (ACC-1–ACC-10), and on success the email identity is replaced. If the new email belongs to another user → `IDENTITY_IN_USE`. A notice is sent to the old address: "Your email was changed. If this wasn't you, contact support." With emailed codes off (ACC-197) the change is refused with `AUTH_METHOD_DISABLED` and the web does not offer it. |
| ACC-48 | A member signed in only with Google can add an email identity the same way (ACC-21). |

## Delete account

| ID | Rule |
|---|---|
| ACC-60 | Settings → Delete account → confirm screen → `deleteAccount`. No OTP or password is required. In one transaction: status `deleted`, `deleted_at = now`, all sessions revoked and push tokens deleted, open orders cancelled by the trading modules on `users.deleted`. |
| ACC-61 | 30 days after `deleted_at`, a purge job hard-deletes the name, identities, sessions and consent rows. Kept: ban-list hashes (ACC-70), audit log entries, and anonymous counters. |
| ACC-62 | Signing in with an identity of a `deleted` account within the 30 days returns `ACCOUNT_PENDING_DELETION` with `purgeAt`. The client offers "Restore account"; `restoreAccount` sets status back to `active` (or `onboarding` if it never finished) with the name intact. |
| ACC-63 | (withdrawn) |
| ACC-64 | Deleting a banned or suspended account is allowed; the ban-list entries remain. |

## Ban list

| ID | Rule |
|---|---|
| ACC-70 | Banning a user adds every identity value of that user to the ban list as `HMAC-SHA256(serverSecret, value)`: the canonical email (ACC-73), each `google:<sub>` and . |
| ACC-71 | OTP verification or Google sign-in whose value is on the ban list returns `ACCOUNT_BANNED` and creates no user. |
| ACC-72 | Linking or changing to a banned identity returns `ACCOUNT_BANNED` and does not change the account. |
| ACC-73 | Canonical email for ban checks: trim, lower-case, drop everything from `+` to `@` in the local part; for `gmail.com` and `googlemail.com` also remove dots in the local part and use `gmail.com`. Identity uniqueness (ACC-20) uses the plain lower-cased email, not the canonical one. |
| ACC-74 | (withdrawn) |

## Phone sign-in

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.

| ID | Rule |
|---|---|
| ACC-150 | (withdrawn) |
| ACC-151 | (withdrawn) |
| ACC-152 | (withdrawn) |
| ACC-153 | (withdrawn) |
| ACC-154 | (withdrawn) |
| ACC-155 | (withdrawn) |
| ACC-156 | (withdrawn) |
| ACC-157 | (withdrawn) |
| ACC-158 | (withdrawn) |
| ACC-159 | (withdrawn) |
| ACC-160 | (withdrawn) |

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
| ACC-90 | Operations: `authMethods`, `signUpWithPassword`, `signInWithPassword`, `myPassword`, `setPassword`, `changePassword` (ACC-196..ACC-205), `requestEmailOtp`, `verifyEmailOtp`, `signInWithGoogle`, `refreshSession`, `signOut`, `signOutEverywhere`, `mySessions`, `revokeSession`, `acceptConsent`, `requestStepUpOtp`, `verifyStepUpOtp`, `verifyStepUpPassword` (SEC-9). Sign-in operations return `AuthPayload { accessToken, refreshToken, accessTokenExpiresAt, user, isNewUser, needsConsent }`. |
| ACC-91 | Errors are problem+json bodies (ENG-585) carrying `{ code, ...extra }` with the codes below (`attemptsLeft`, `retryAfterSeconds`, `until`, `purgeAt` as named in the rules). |
| ACC-92 | Existing members whose accepted versions are stale get `needsConsent = true` on sign-in and refresh; the member auth middleware then answers every call except the ACC-27 list with `CONSENT_REQUIRED`. `MemberAuth` itself runs the consent check after the token and session (the auth module binds the checker into the shared guards, ENG-68), so every operation of every module, trading, transfers and API keys included, answers 403 `CONSENT_REQUIRED` on stale consent and a new module cannot forget it; only the ACC-27 operations (`acceptConsent`, `signOut`, `signOutEverywhere`, `deleteAccount`, `requestStepUpOtp`, `verifyStepUp`) take `MemberAuthSkipConsent`. A handler that reads the bearer header itself runs the same check right after the member guard: the bearer session of the native spot order operations (XAP-4) and a member socket on `GET /v1/realtime`, which is also re-checked on every ping and closed with `4001` once a new version is published (an anonymous socket needs no consent, MKD-26). The API-key check runs it as well, so every signed request (native and compat, spot and futures) and every listen key call of a member with stale consent is refused (XAP-7, XAP-35; compat answers in its own error shape, XAP-33), and an open compat user data socket is closed (XAP-33). A guard with no checker bound answers 500, never an open door. |
| ACC-93 | A verified email shared by two identities links them (ACC-15) in both directions: an OTP for an address a Google identity already verified signs in to that user. |
| ACC-94 | The ban list is read through the `BAN_LIST_CHECKER` hook with the canonical email (ACC-73) and `google:<sub>`, before any user or session is created and on every sign-in. Until the admin module binds the real implementation nobody is banned. |
| ACC-95 | Member and staff tokens share the RS256 key pair; `typ = member` tokens are rejected by the staff guard and tokens without it by the member guard. |
| ACC-96 | Not yet built: push-token cleanup on sign-out and deletion (comes with the notifications module, on `users.deleted`). |

## API contract (users module)

| ID | Rule |
|---|---|
| ACC-100 | Operations: `me`, `updateOnboarding`, `completeOnboarding` (ACC-180..182), `updateLocale`, `myIdentities`, `linkGoogleIdentity`, `unlinkIdentity`, `requestEmailChange`, `confirmEmailChange`, `deleteAccount`, `restoreAccount`, `requestDataExport`, `myDataExport`, `downloadDataExport` (ACC-140..145). Errors use the ACC-91 shape. `deleteAccount` is open before consent (ACC-27); `restoreAccount` needs no session. |
| ACC-101 | Change email: `requestEmailChange(newEmail, locale?)` checks the address (`INVALID_EMAIL`; `IDENTITY_IN_USE` when another user has it as an email identity, an identity email or `user.email`; `ACCOUNT_BANNED` per ACC-72), then sends the OTP through the auth OTP service, so ACC-1 to ACC-11 (cooldown, rate limits, attempts) apply. The pending change lives 10 minutes per user; a new request replaces it. It needs a step-up (SEC-9, else 403 `STEP_UP_REQUIRED`). `confirmEmailChange(code)` verifies it (`OTP_*` errors as in auth; no pending change → `OTP_EXPIRED`), replaces or adds the `EMAIL` identity, sets `user.email` to it (ACC-23) and sends the ACC-47 notice to the previous address. |
| ACC-106 | (withdrawn) |
| ACC-107 | (withdrawn) |
| ACC-102 | `unlinkIdentity(id)` needs a step-up (SEC-9, else 403 `STEP_UP_REQUIRED`); → `LAST_IDENTITY` when it is the only one, `NOT_FOUND` when it is not the caller's. After unlinking, `user.email` is recomputed by ACC-23. |
| ACC-103 | Restore: signing in to a `deleted` account returns `ACCOUNT_PENDING_DELETION` with `purgeAt` and a `restoreToken` (single-use, 15 min; `null` once the purge date passed). `restoreAccount(restoreToken, device)` returns an `AuthPayload` for the restored account. An unknown, used or expired token, or an account past its purge date → `RESTORE_UNAVAILABLE`. A staff suspension in force at deletion comes back with the account (`ACCOUNT_SUSPENDED`, no session); a banned account cannot be restored (`ACCOUNT_BANNED`). |
| ACC-104 | `deleteAccount(reason?)` stores the optional reason (≤ 500 characters, removed by the purge) and returns `{ deletedAt, purgeAt }`. It emits `users.deleted`; the notifications module drops push tokens on it. Other modules use `UsersService.isActiveMember` (status `ACTIVE`) or filter on status. |
| ACC-105 | The purge is a delayed job on the `users` lane (`users.purge-account`, ENG-588) at `purgeAfter` (`deleted_at` + 30 days). It re-reads the user and does nothing if the account was restored. It deletes every storage object and file row the member uploaded, sessions, identities and consent rows, clears the name and replaces the email with a tombstone address. The user row stays so ban-list entries, ledger and audit entries keep their reference. It then emits `users.purged`; push tokens are handled by their module on that event. |
| ACC-108 | An hourly sweep re-enqueues purges lost from the queue: accounts in `deleted` with `purgeAfter` more than 1 hour in the past and no `purgedAt` (500 per run, oldest first). A missing job is added again with the same job id, a failed one is retried. The job's own re-check keeps a duplicate harmless. |

## Mobile client (auth screens)

Withdrawn by plan OXB-1: the screens this section described were removed with their demo module.

| ID | Rule |
|---|---|
| ACC-120 | (withdrawn) |
| ACC-121 | (withdrawn) |
| ACC-122 | (withdrawn) |
| ACC-123 | (withdrawn) |
| ACC-124 | (withdrawn) |
| ACC-125 | (withdrawn) |
| ACC-126 | (withdrawn) |
| ACC-127 | (withdrawn) |
| ACC-128 | (withdrawn) |
| ACC-129 | (withdrawn) |
| ACC-130 | (withdrawn) |
| ACC-131 | (withdrawn) |
| ACC-110 | (withdrawn → ACC-125) |
| ACC-111 | (withdrawn → ACC-126) |
| ACC-112 | (withdrawn → ACC-127) |

## Data export

Phase: 🔵 Post-MVP (NOL-65).

A member can ask for a copy of their personal data and gets a download link by email.

| ID | Rule |
|---|---|
| ACC-140 | Settings → "Download my data" calls `requestDataExport`. It creates a `DataExport` row (`status`, `requested_at`, `ready_at`, `expires_at`, `file_key`) with status `PENDING` and queues a job on the `users` queue. A member gets one request per 24 hours (counted from `requested_at` of their latest non-`FAILED` export); another one earlier → `EXPORT_RATE_LIMITED` with `retryAt`. Allowed for `onboarding`, `active` and `hidden` members; not for `deleted`, `suspended` or `banned` ones (they cannot sign in). |
| ACC-141 | The job builds one ZIP and stores it under the private prefix `exports/<userId>/<exportId>.zip` (never public). Contents:<br>• `account.json`: id, email, phone, name, locale, time zone, status, created at, linked sign-in methods (provider and email only, never tokens or secrets).<br>• `consents.json`: accepted document, version, date, platform.<br>• `README.txt`: what each file holds. |
| ACC-142 | When the file is stored the row becomes `READY` with `ready_at` and `expires_at = ready_at + 7 days`, and the member gets the `data-export-ready` email (EN / VI by the member's locale) with a link to the web app's data page (`/app/settings/data`). The page needs a signed-in session; signed out, it asks to sign in first. The email carries no file and no storage URL. |
| ACC-143 | `downloadDataExport(id)` (member only, own export, status `READY`, not expired) returns a storage URL valid 5 minutes. A foreign or unknown id → `NOT_FOUND`; expired → `EXPORT_EXPIRED`; not ready → `EXPORT_NOT_READY`. |
| ACC-144 | An hourly sweep sets exports past `expires_at` to `EXPIRED` and deletes their file from storage; `file_key` becomes null. The row stays for the status display and the 24-hour limit. A job that fails after its retries sets `FAILED` (shown as "Something went wrong, try again"); it does not use up the 24-hour allowance. The account purge (ACC-61) deletes export rows and files. |
| ACC-145 | `myDataExport` returns the member's latest export or null. Clients show the status (requested / ready until `expires_at` / expired) and a "Download" button when ready; while it is requested the screen refetches every 3 s, so it turns to Download without being reopened, and "Request" stays disabled; mobile opens the URL from ACC-143 in the browser, web navigates to it. The Settings entry sits next to Delete account on both mobile and web. |

## Post-MVP

- Nothing pending in this file.

## Error codes

| Code | Rule |
|---|---|
| `INVALID_EMAIL` | ACC-1, ACC-200 |
| `AUTH_METHOD_DISABLED` | ACC-197 |
| `INVALID_CREDENTIALS` | ACC-199, ACC-202 |
| `WEAK_PASSWORD` | ACC-198 |
| `EMAIL_IN_USE` | ACC-200 |
| `PASSWORD_ALREADY_SET` | ACC-201 |
| `PASSWORD_NOT_SET` | ACC-202 |
| `OTP_EXPIRED` | ACC-4 |
| `OTP_INVALID` | ACC-6 |
| `OTP_LOCKED` | ACC-6 |
| `OTP_COOLDOWN` | ACC-7 |
| `STEP_UP_REQUIRED` | SEC-9, ACC-101, ACC-102 |
| `RATE_LIMITED` | ACC-9, ACC-199, ACC-202 |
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
