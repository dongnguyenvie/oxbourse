---
title: Admin
description: Admin console sign-in, role-based permissions, report / flag / appeal queues, user search and detail with moderation history, support, app config and the metrics dashboard.
order: 26
depends_on: ['boilerplate/moderation']
prefixes: [ADM]
covers: 'Admin console sign-in, staff accounts, RBAC, screens, queues (reports, flags, appeals), ban list, user search and detail, audit log, support inbox, app config, legal, admin API, metrics dashboard'
---

# Admin

Lives in `apps/web` under `/admin`, same Nuxt app as the member web. Phase: 🟢 MVP.
The [metrics dashboard](#metrics-dashboard) (DAU, sign-ups, messages, revenue) is post-MVP.

## Sign-in and sessions

Admin accounts are specified in [Accounts](/specs/boilerplate/accounts#admin-accounts)
(ACC-80 to ACC-85): separate table and token type, no self sign-up, email +
password (≥ 12 characters), mandatory TOTP with recovery codes, lock after 5
failures, access token 15 min, refresh 12 h absolute. Roles are `moderator` and
`admin`. Added here:

| Rule | Value |
|---|---|
| ADM-1 | A member token cannot call `admin_*` operations and an admin token cannot call member operations (ACC-84). |
| ADM-2 | `/admin` is `noindex`. Every `admin*` operation is guarded on the server regardless of what the UI hides. |
| ADM-3 | Creating, changing the role of, or removing an admin requires `admin:write` and is audited (ACC-85). |

## Roles and permissions (RBAC)

Permissions are `resource:action`. An admin has exactly one role.

| Permission | `moderator` | `admin` |
|---|:-:|:-:|
| `user:read` (search, detail, status) | ✅ | ✅ |
| `user:read_private` (email, identities, devices, IP) | – | ✅ |
| `report:read` / `report:resolve` | ✅ | ✅ |
| `flag:review` | ✅ | ✅ |
| `evidence:read` (chat snapshots) | ✅ | ✅ |
| `user:warn` / `user:suspend` | ✅ | ✅ |
| `user:ban` / `user:restore` | – | ✅ |
| `ban_list:read` | ✅ | ✅ |
| `ban_list:write` | – | ✅ |
| `support:read` / `support:reply` | ✅ | ✅ |
| `subscription:read` | ✅ | ✅ |
| `audit:read` | – | ✅ |
| `metrics:read` (metrics dashboard) | ✅ | ✅ |
| `revenue:read` (revenue estimate on the dashboard and in its CSV) | – | ✅ |
| `app_config:write` (versions, maintenance, legal) | – | ✅ |
| `admin:write` (manage admins and roles) | – | ✅ |
| `campaign:write` (marketing email campaigns) | – | ✅ |

| Rule | Value |
|---|---|
| ADM-4 | A moderator can **suspend** but not **ban**: proposing a ban marks the case `escalated`, and it appears in the Admin queue. |
| ADM-5 | An admin cannot change their own role or be the target of a moderation action. |
| ADM-6 | A denied attempt returns `FORBIDDEN` (`originalError.code` `PERMISSION_REQUIRED`, ENG-55) and is written to the audit log as `permission_denied`. |
| ADM-7 | The UI hides what a role can't do; the server check is authoritative. |
| ADM-7a | Sidebar: Dashboard on top, then three groups, **Queues** (reports, appeals, flags), **Manage** (users, ban list, support, campaigns, metrics, audit log) and **Setup** (app config, legal, admins); a group with no screen the role can open is hidden. Each queue shows its open count (`adminModerationQueueCounts`) as a pill, refreshed on every navigation and hidden at 0; the pill is rose when urgent: reports while auto-hidden members wait, flags whenever any is open. Collapsed, the pill becomes a dot. |
| ADM-7b | Below `md` (768px) the sidebar is off-canvas: closed on every page so the content gets the full width, opened over it by the header toggle, closed by the backdrop, Escape or a navigation. From `md` up it sits beside the content and the toggle collapses it to a 60px rail. Admin pages share one layout: full width, title at the left gutter (no centred narrow containers); forms keep a readable max width but stay left-aligned. |

## Screens

| Route | Screen | Permission |
|---|---|---|
| `/admin` | Home: counts of open items per queue, oldest item age, my claimed items | any admin |
| `/admin/reports` | Report queue: filter by reason, priority, status; claim, open | `report:read` |
| `/admin/reports/:id` | Report case: reporter, target, reasons, notes, evidence, target account and history, actions | `report:read` |
| `/admin/flags` | Flags (rate limited, auto-hidden) | `flag:review` |
| `/admin/appeals` | Ban and suspension appeals with the original action and reports; uphold / overturn with a note ([MOD-84..86](/specs/boilerplate/moderation#appeals)) | `report:read` |
| `/admin/users` | Search | `user:read` |
| `/admin/users/:id` | User detail | `user:read` |
| `/admin/ban-list` | List, add, remove entries | `ban_list:read` |
| `/admin/audit` | Audit log with filters (actor, action, target, date) | `audit:read` |
| `/admin/metrics` | [Metrics dashboard](#metrics-dashboard): KPI tiles, charts, date range, platform, CSV | `metrics:read` |
| `/admin/support` | Support inbox: status / category filters, ticket detail, close with a note, optionally emailed | `support:read` |
| `/admin/settings` | App config: min / latest versions, store URLs, maintenance | `app_config:write` |
| `/admin/legal` | Legal document versions per type and locale, publish a new version | `app_config:write` |
| `/admin/campaigns` | Marketing email campaigns: list, create, preview, test-send, schedule, cancel, counts ([MKT-7..19](/specs/boilerplate/notifications#marketing-email)) | `campaign:write` |
| `/admin/admins` | Admin accounts and roles | `admin:write` |
| `/admin/account` | Your account: role, TOTP state, change password | any admin |

## User search

| Rule | Value |
|---|---|
| ADM-8 | Search by exact: member id, email, first name (prefix), Google/Apple subject, report id. Email and subject search need `user:read_private`. |
| ADM-9 | Filters: status (`onboarding`, `active`, `paused`, `hidden`, `suspended`, `banned`, `deleted`), plan (`free`, `premium`, SUB-48), has open report, flagged. |
| ADM-10 | Results are paged (25), sorted by newest. Deleted accounts appear with a "deleted" mark and no content, only their moderation history. |

## User detail

Sections:

1. **Member**: name, language, joined date, last active (`users.last_active_at`).
2. **Status**: current state and when it ends; active sanctions.
3. **Account** (`user:read_private`): email, linked Google/Apple identities, devices and sessions, sign-up IP.
4. **Subscription**: `PREMIUM` or not, store, renewal, status ([Subscriptions](/specs/boilerplate/subscriptions)).
5. **Activity counters**: conversations, messages sent, gallery photos, reports made/received, blocks made/received.
6. **Moderation history**: a chronological list of reports received (reason, outcome), reports made, warnings, suspensions, bans, restores, and who did it. Built from the [audit log](/specs/boilerplate/moderation#audit-log) and reports.
7. **Actions** (by permission): warn, suspend N days, ban, restore, add to ban list.

| Rule | Value |
|---|---|
| ADM-11 | Opening the evidence of a report or a chat snapshot is an explicit click and is logged (`evidence_viewed`, [Moderation](/specs/boilerplate/moderation) MOD-27). |
| ADM-12 | Admins have no way to read a conversation that has no report attached; there is no "browse all chats" screen. |
| ADM-13 | Action forms require the reason and note from [Moderation](/specs/boilerplate/moderation#actions) MOD-16 and show a confirm step stating the effect ("This ends sessions and hides the member"). |
| ADM-14 | Optimistic locking: if the case changed since it was opened (another moderator acted), the action fails with `CONFLICT` and reloads. |

## API

Operations of the `admin` module. Admin tokens carry `typ = admin` and a session id; every
operation below except the sign-in steps needs one. `adminMe` returns the role and its permissions
for the UI (ADM-7).

| Operation | Needs | Notes |
|---|---|---|
| `adminSignIn(input: { email, password })` → `{ totpRequired, totpSetupRequired, challengeId }` | – | `challengeId` is a 5 min token. Wrong credentials, unknown email and a disabled account all answer `INVALID_CREDENTIALS`. |
| `adminVerifyTotp(input: { challengeId, code })` → `{ session }` | – | `code` is a 6-digit authenticator code (±1 step) or a recovery code (single use). |
| `adminSetupTotp(input: { challengeId })` → `{ otpauthUri, secret }` | – | First sign-in only (`totpSetupRequired`). Nothing else works for that admin until it is confirmed. |
| `adminConfirmTotp(input: { challengeId, code })` → `{ session, recoveryCodes }` | – | Activates the authenticator, issues 10 recovery codes (shown once, stored hashed). |
| `adminRefresh(input: { refreshToken })` → `{ session }` | – | Rotates the refresh token; the session still ends 12 h after sign-in. Reusing a rotated token revokes the session. |
| `adminSignOut`, `adminChangePassword(input: { currentPassword, newPassword })`, `adminMe` → `{ admin }` | any admin | Changing the password ends the admin's other sessions. An invited admin has `mustChangePassword` (ADM-20); `adminSignIn` returns it too. |
| `adminUsers(input)` | `user:read` | ADM-8..10. Cursor paged, 25 by default. Searching by email or Google/Apple subject without `user:read_private` → `FORBIDDEN` + `permission_denied`. A report id finds the reported member. |
| `adminUser(input: { id })` → `{ user }` | `user:read` | User detail sections 1–6. Emails (account and sign-in methods) are masked, and devices, sessions and IPs are left out, without `user:read_private`. |
| `adminAuditLog(input)` | `audit:read` | Filters `actorId`, `targetUserId`, `action`, `from`, `to`; newest first, cursor paged. Read only (MOD-26). |
| `adminAccounts` → `{ accounts }`, `adminCreateAccount(input: { email, role })`, `adminSetAccountRole`, `adminDisableAccount`, `adminEnableAccount`, `adminResetTotp` | `admin:write` | ADM-3. Creating an admin returns a one-time temporary password and also mails it to the invitee (ADM-21). Every change is audited. |

| Rule | Value |
|---|---|
| ADM-15 | Failures are counted per account across password and TOTP steps: 5 in 15 min lock it for 15 min (`ADMIN_LOCKED`, with `until`). The count is atomic: one `UPDATE … SET failed_attempts = failed_attempts + 1 … RETURNING` both counts and reads it, so concurrent wrong attempts can never all see a count below the limit. Sign-in, failed sign-in, lock, TOTP enrolment / reset, password change, admin create / role / disable / enable and `permission_denied` are all audited. |
| ADM-16 | An admin cannot change their own role or disable themselves (ADM-5), and the last active `admin` cannot be demoted or disabled (`LAST_ADMIN`). Disabling an admin or resetting their TOTP ends their sessions. |
| ADM-17 | The moderation history in user detail is the audit events whose `targetUserId` is the member (written by moderation actions), shown with the acting admin, plus the reports received and made. |
| ADM-18 | The first admin is created by `pnpm --filter api seed` (`cmd/seed`) from `ADMIN_EMAIL` and `ADMIN_PASSWORD` (≥ 12 characters); it is a no-op when the email exists. |
| ADM-19 | `adminUser` also returns the member's sanctions (warn / suspend / ban / restore with reason, note, expiry) and whether they are on the ban list. |
| ADM-20 | An admin with `mustChangePassword` signs in and passes TOTP as usual, but the sign-in result and `adminMe` carry `mustChangePassword: true` and every operation except `adminChangePassword`, `adminMe` and `adminSignOut` returns `PASSWORD_CHANGE_REQUIRED` (403) until the password is changed. |
| ADM-21 | `createAdminAccount` queues an `admin-invite` mail (EN, temporary password and a link to `/admin`) to the new admin through the mail queue. A queueing failure does not undo the account: `inviteEmailQueued` is false and the inviting admin hands the password over. |
| ADM-22 | The only staff authentication is the admin one. The old staff `signIn` / `verifyTwoFactor` / `resendTwoFactorEmail`, `me` / `myAccess`, `admin*` user and role operations and `twoFactor*` mutations no longer exist. |

## Console (web)

Routing and the admin session cookie: [Web shell](/specs/boilerplate/web-shell#access-rules).

| Rule | Value |
|---|---|
| ADM-23 | Sign-in is email + password, then the authenticator code (a recovery code is accepted in the same field). On first sign-in (`totpSetupRequired`) the console shows the QR of the `otpauthUri` and the secret in groups of four, asks for a code, then shows the 10 recovery codes once with Copy and an "I have saved my recovery codes" check before entering. `CHALLENGE_EXPIRED` starts again at email + password. |
| ADM-24 | An admin with `mustChangePassword` (ADM-20) is held on `/admin/account` with "Change your password to continue" until `adminChangePassword` succeeds (new password ≥ 12 characters, typed twice, different from the current one); then the console opens. A `PASSWORD_CHANGE_REQUIRED` answer to any console call sends the admin there too. |
| ADM-25 | User detail action buttons follow the member's status and the admin's permissions: Warn, Suspend, Ban on a live account; Restore on suspended, hidden or banned; none on deleted. The form asks for a reason key (`fake_profile`, `harassment`, `inappropriate_messages`, `inappropriate_photos`, `offline_behavior`, `spam_scam`, `underage`, `other`), the days for a suspension (1–90, default 7) and the note (ADM-13), then a confirm step stating the effect. The page reloads after the action. |
| ADM-26 | The audit log is a table (date, action, actor, entity, target member) filtered by actor id, target member id, action and a date range (whole local days). A row opens its before / after as a field-by-field diff with changed fields highlighted. |
| ADM-27 | Admin accounts lists every admin with role, status, lock, TOTP state and last sign-in. Inviting shows the temporary password once with Copy, and says whether the invite email was queued (ADM-21). Role change is inline; disable and TOTP reset ask for confirmation. The signed-in admin's own row has no controls (ADM-16). |
| ADM-28 | The console home shows tiles for open reports, auto-hidden members, pending appeals and the admin's own claims (MOD-92), each with the age of its oldest item; a tile links to its queue only with the queue's permission. The report queue keeps the API order (auto-hidden targets first, MOD-31), filters by status tab (open / actioned / dismissed, with counts) and reason, and opens a report with its reason filter kept. Opening an open report with `report:resolve` claims it (MOD-12; refreshed while the tab is visible, released on leave); a report claimed by someone else is read-only with "Being reviewed by …". Detail shows reporter and reported member (linked to user detail), reason, details, context, the other reports against the member, sanctions and the evidence snapshot (member, chat transcript with both sides and times, photos). Dismiss asks for the outcome and a note; Take action opens the ADM-25 dialog with the reason prefilled from the report and resolves the report with that action, stating that every open report against the member closes. After a decision, or on Next, the console moves to the first open report in queue order that no other moderator holds, with the same reason filter. |
| ADM-29 | (withdrawn) |
| ADM-30 | App config (`/admin/settings`) edits, per platform (iOS, Android), the minimum and latest version (`major.minor.patch`, latest not below minimum) and the store URL (http(s)), plus maintenance: switch, EN and VI message, optional end time in the admin's local time (shown to members, it does not end maintenance by itself). An empty field clears the value. Saving asks for confirmation, naming each effect, when it turns maintenance on or raises a minimum version (set from nothing or higher). |
| ADM-31 | Legal documents (`/admin/legal`) shows the current version and date per type (Terms, Privacy, Community Guidelines) and locale (EN, VI); a locale with no document of its own reads "Not published". The editor picks type, locale and version (default today, `YYYY-MM-DD`; it suggests the other locale's version so both go out together, APP-8), starts empty or from the current text, and has Write / Preview tabs with the same Markdown renderer as the public pages. Publishing asks for confirmation; for Terms and Privacy the editor and the confirm step warn that members must accept again (APP-11). `VERSION_EXISTS` is shown as an error. |
| ADM-32 | Support inbox (`/admin/support`) lists tickets in the API's order (safety first, then oldest), open ones by default, filterable by status and category, 25 per page. A row opens a side panel with category, status, received date, requester email, a member link when the requester was signed in, platform and app version, language, message and the admin note. With `support:reply`, an open ticket can be closed with a note; "Email this note to the requester" requires the note (APP-19), and `NO_RECIPIENT` is shown when there is no address. |
| ADM-33 | The flags screen (`flag:review`) lists open flags (MOD-39) with type tabs (all, or one type, kept in the URL), the member linking to user detail with their status, the flag type and urgency, the raw details and age. Dismiss asks for confirmation; for an auto-hide it says the member becomes visible again. The home shows an open-flags tile, and the auto-hidden tile opens the flags screen on `AUTO_HIDDEN`. |
| ADM-34 | Campaigns (`/admin/campaigns`, `campaign:write`) lists campaigns newest first with state, segment, scheduled time and sent / skipped / failed / opened counts. The editor (draft only) has name, segment with the live audience size, EN and VI tabs (subject, preview line, body, optional button), a rendered preview per locale, "Send me a test" per locale, and Schedule (date-time in the admin's local time, or now) with a confirm naming the audience size. A scheduled campaign can be cancelled; a sent one is read-only. |
| ADM-49 | The console never shows a raw enum or id where a label exists: audit actions by name (the key stays in the event drawer), sign-in methods, language (by name), plan, report status and resolution, sanction type and reason, platform. A member referenced from another record (reporter, the other party of a report, a support requester) shows by first name, linking to user detail; the support drawer falls back to the account email when the form had none. "Other reports against <name> (n open)" counts only the reports listed under it. |

## Metrics dashboard

Phase: 🔵 Post-MVP (NOL-84).

The database view of product health. PostHog stays the tool for funnels and
cohorts ([Engineering](/specs/boilerplate/engineering)); this dashboard is built
only from our own tables, so it works without PostHog.

### Daily aggregates

A nightly job writes one `DailyMetric` row per (day, metric, dimension); the
dashboard reads only those rows, never the live tables.

| Rule | Value |
|---|---|
| ADM-40 | **Business day**: a calendar day in `Asia/Ho_Chi_Minh` (UTC+7, no daylight saving), for every metric and every member regardless of their own time zone. The console shows dates as plain days in that zone and says so ("Days in Vietnam time, UTC+7"). |
| ADM-41 | The `metrics` lane runs the `metrics.daily` job every day at 00:30 business time (a queue schedule, ENG-486, so it fires once whatever the number of API instances). It writes the day that just ended and rewrites the day before it (late writes, retries). Writes are upserts on (date, metric, dimension key): rerunning a day never duplicates. |
| ADM-42 | When the table is empty (fresh environment) the API queues one backfill of the last 90 days at start-up. A backfill and the rewrite of the day before only recompute **event** metrics; **snapshot** metrics (DAU, WAU, MAU) can only be measured for the day that just ended and are left as they are. |
| ADM-43 | (withdrawn: the boilerplate has no sample members, so no metric excludes any) |

Metrics (all counts are of members unless stated; a dimension row is written
next to the total, which has an empty dimension key):

| Metric | Kind | Definition | Dimensions | Period value |
|---|---|---|---|---|
| `DAU` | snapshot | Members whose `lastActiveAt` is in the day, read at 00:30 the next morning; members active again between midnight and the run are counted for the day too (small, accepted over-count). | `platform`: members with a session (`sessions.lastUsedAt`) used that day on IOS / ANDROID / WEB; a member on two platforms counts on both. | average |
| `WAU` / `MAU` | snapshot | Members with `lastActiveAt` in the 7 / 30 days ending that day. | – | last day |
| `SIGN_UPS` | event | Members created that day. | `platform` of their first session. | sum |
| `ONBOARDING_COMPLETIONS` | event | `onboardingCompletedAt` in the day. | – | sum |
| `FIRST_MESSAGES` | event | Conversations whose first message was sent that day. | – | sum |
| `MESSAGES` | event | Messages sent that day. | – | sum |
| `REPORTS` | event | Reports filed that day. | – | sum |
| `BANS` | event | `BAN` moderation actions that day. | – | sum |
| `ACTIVE_SUBSCRIPTIONS` | event | Members holding `PREMIUM` (SUB-48) at the end of the day, counted once. | `store`: APP_STORE / GOOGLE_PLAY. | last day |
| `REVENUE` | event | Gross revenue estimate: PRODUCTION store transactions (first purchase or renewal) whose `purchasedAt` is in the day and that are not revoked, at the price the store reported (App Store `price` / `currency`; Google Play line item `recurringPrice`). Before store commission and tax, refunds after the day not subtracted. A transaction without a price is skipped and logged. | `store` × `currency` (one row per pair; no total row, currencies are never added together). | sum |

| Rule | Value |
|---|---|
| ADM-44 | `REVENUE` needs `revenue:read` (the `admin` role). Without it the console hides the revenue tile, chart and CSV columns, and asking the API for it returns `FORBIDDEN` + `permission_denied` (ADM-6). |

### API

| Operation | Needs | Notes |
|---|---|---|
| `adminMetrics(input: { from, to, metrics, platform })` | `metrics:read` (+ `revenue:read` for `REVENUE`) | `from` / `to` are business days (`YYYY-MM-DD`), inclusive, `from ≤ to`, at most 366 days, `to` not after today (otherwise `INVALID_RANGE`). Returns `timeZone`, the range, the previous period (same length, ending the day before `from`), and per metric and dimension a `series` of `{ date, value }` (every day of the range, 0 where no row), its period value and the previous period's. |

| Rule | Value |
|---|---|
| ADM-45 | `platform` filters the metrics that have a `platform` dimension (`DAU`, `SIGN_UPS`) to that platform's rows; the other metrics ignore it and the series says `platformApplied: false`, which the console shows as "All platforms". |
| ADM-46 | Change vs previous period is `(value − previous) / previous`; with a previous value of 0 the console shows "New" instead of a percentage. |

### Console (web)

| Rule | Value |
|---|---|
| ADM-47 | `/admin/metrics` has a date range (presets Last 7 / 30 / 90 days ending yesterday, default 30, or custom from / to), a platform filter (All, iOS, Android, Web), a KPI tile per metric (period value, change vs previous period, green up / red down, red up for reports and bans) and a line chart per metric over the range, one line per dimension where it has them (sign-ups by platform, subscriptions by store, revenue by store and currency). A day with no aggregate yet reads 0; the page notes that the latest day appears after 00:30. |
| ADM-48 | Export CSV downloads what is on screen: one row per day and metric dimension (`date,metric,dimension,value`), file name `go-ts-boilerplate-metrics-<from>-<to>.csv`. Revenue rows are only there with `revenue:read`. |

## Acceptance

1. A moderator cannot see the ban button; calling `ban` as a moderator returns `FORBIDDEN` and writes a `permission_denied` audit entry.
2. A Moderator suspending for 7 days works; banning is rejected and can only be escalated.
3. Sign-in to `/admin` requires TOTP; a member JWT cannot call any `admin_*` operation.
4. User detail shows every report, sanction and the acting admin for the member.
5. A moderator searching by email returns `FORBIDDEN`.
6. After the nightly job, `/admin/metrics` shows yesterday's sign-ups, conversations started and messages equal to a direct count in the database for that business day; a moderator sees no revenue and `adminMetrics(metrics: [REVENUE])` as a moderator returns `FORBIDDEN`.
