---
title: Moderation
description: Report and flag queues, warn / suspend / ban / restore sanctions, member notices, appeals, the ban list and the audit log.
order: 23
depends_on: ['boilerplate/safety']
prefixes: [MOD]
covers: 'Report and flag queues, claims, warn / suspend / ban / restore, member notices, appeals, ban list (identity hashes), audit log'
---

# Moderation

Phase: 🟢 MVP. Reports and flags come from [Safety](/specs/boilerplate/safety);
screens and permissions are in [Admin](/specs/boilerplate/admin). The boilerplate has no
automatic photo or video screening and no selfie verification: member photos
([Photos](/specs/boilerplate/photos)) are moderated through reports only.

## Photo pipeline

Withdrawn: the boilerplate has no photo screening (no classifier, no `needs_review`, no photo
queue).

| Rule | Value |
|---|---|
| MOD-1 | (withdrawn) |
| MOD-2 | (withdrawn) |
| MOD-3 | (withdrawn) |
| MOD-4 | (withdrawn) |
| MOD-5 | (withdrawn) |
| MOD-6 | (withdrawn) |
| MOD-7 | (withdrawn) |
| MOD-8 | (withdrawn) |
| MOD-9 | (withdrawn) |
| MOD-10 | (withdrawn) |
| MOD-11 | (withdrawn) |
| MOD-29 | (withdrawn) |
| MOD-30 | (withdrawn) |
| MOD-91 | (withdrawn) |

## Video pipeline

Phase: 🔵 Post-MVP (NOL-67).

Withdrawn: the boilerplate has no profile videos.

| Rule | Value |
|---|---|
| MOD-71 | (withdrawn) |
| MOD-72 | (withdrawn) |
| MOD-73 | (withdrawn) |
| MOD-74 | (withdrawn) |
| MOD-75 | (withdrawn) |

## Queues

| Queue | Fed by | Default priority | Target first-response time |
|---|---|---|---|
| Reports | open reports, grouped by target | normal; `urgent` for `underage`, `harassment`, or auto-hide | 24 h normal, 4 h urgent |
| Flags | open user flags (`RATE_LIMITED`, `AUTO_HIDDEN`, SAF-38) | normal; `urgent` for auto-hide | 48 h |

| Rule | Value |
|---|---|
| MOD-12 | Items are **claimed** by one moderator at a time (30 min lock, auto-release on idle). Others see "being reviewed by {name}". |
| MOD-12a | `adminClaimQueueItem(type: REPORT, id)` takes the claim or refreshes the caller's own for another 30 min (the admin screen calls it again while the item stays open; an idle tab lets it lapse). It needs `report:resolve`, the permission that decides the item. When someone else holds a live claim it fails with `CLAIMED` and the holder. `adminReleaseQueueItem` drops the caller's own claim. Queue rows and the report detail carry `claim { moderatorId, moderatorName, claimedAt, expiresAt }`; `moderatorName` (and an appeal's `action.actorName`) is the staff `AdminAccount` email, since admin accounts have no name. Deciding an item someone else holds fails with `CLAIMED`; any decision ends the claim (resolving with an action ends the claims on every report it closes). Flags have no claims in the MVP. |
| MOD-13 | Ordering: `urgent` first, then oldest first. |
| MOD-14 | Each item shows what the moderator needs: for reports, the reason(s), notes, evidence snapshot, the target's account summary, the target's earlier reports and sanctions. Reporter identity is shown to moderators, never to the target. |
| MOD-15 | Resolving an item requires choosing an action (below) or `dismiss`. A report resolved as `dismiss` is stored with `not_a_violation` or `no_action`. |

## Actions

| Action | Effect | Notes |
|---|---|---|
| `dismiss` | Closes the item. Lifts auto-hide if no other open reports remain. | Reason `not_a_violation` makes the reporter's reports count lower (SAF-17). |
| `warn` | Records a warning; the member sees a one-time dialog with a generic message and the Community Guidelines link on next open, dismissed with OK. | 3 warnings in 90 days: the case page prompts the moderator to suspend. |
| `suspend` | Suspends for **N days** (1–90, chosen by the moderator). Status `suspended` (ACC status table): all sessions are revoked; sign-in returns `ACCOUNT_SUSPENDED` with `until`, and the app shows "Your account is suspended until {date}"; the member is out of the member directory and their chats are unreachable for the other side while it lasts; no pushes. Ends automatically at `until`; nothing else changes. |
| `ban` | Permanent. Status `banned`: all sessions revoked, the member removed from the member directory and their chats closed to the other side. Every identity is added to the ban list (below). |
| `restore` | Lifts a suspension, ban or auto-hide. Removes the ban-list entries created by that ban. |

| Rule | Value |
|---|---|
| MOD-16 | All sanction actions require a written note (≥ 10 characters) and a reason key. The member is shown a generic message, not the moderator's note. |
| MOD-17 | Actions are atomic with their audit entry (one transaction). |
| MOD-18 | A moderator who confirms an `underage` report bans the member with reason key `underage`; the identities enter the ban list for good (ACC-70). |
| MOD-19 | A banned or suspended member can appeal the sanction once ([Appeals](#appeals), MOD-80..MOD-90). The support form ([App settings](/specs/boilerplate/app-settings#support)) stays open for anything else. |

| Rule | Value |
|---|---|
| MOD-31 | Report queue order: target auto-hidden first, then `urgent`, then the target's open-report count, then low-trust last, then oldest. `adminResolveReport` with `DISMISS` closes that report only (stored `no_action` unless `not_a_violation` is chosen) and lifts the auto-hide when no open report on the target remains. With `ACTION` it applies the chosen sanction and closes **every** open report on the target as `actioned` with the sanction as resolution, in the same transaction. |
| MOD-92 | `adminReportQueue` also filters by one `reason` (reports whose reasons include it). `adminModerationQueueCounts` (any admin) returns the report count per status, members with an open auto-hide flag, the oldest open report date, and the caller's live claims, for the admin home and the queue's status tabs. |
| MOD-39 | `adminFlagQueue(type)` (`flag:review`) lists unresolved flags (`RATE_LIMITED`, `AUTO_HIDDEN`, and any type another module raises, SAF-38) urgent first, then oldest, with the member's name and status and the flag's `details`. `adminDismissFlag(id)` (`flag:review`) closes one open flag with resolution `DISMISS`, audited as `flag.dismiss`; dismissing `AUTO_HIDDEN` also lifts the hide (SAF-22). A closed flag fails with `ALREADY_RESOLVED`. Sanctions are taken on the user page and close the auto-hide flag there (MOD-32). `adminModerationQueueCounts.openFlags` counts every unresolved flag. |
| MOD-32 | Any sanction (warn, suspend, ban, restore) closes an open auto-hide flag; `warn` and `restore` also move `hidden` back to `active`. A suspension ends through a delayed job at `until`, backed by an hourly sweep, audited with actor `system` and reason `suspension_expired`. A suspension or ban of a member pending deletion is written to the status kept for restore (ACC-62). |
| MOD-33 | Warnings reach the member through `myModerationNotices` (unacknowledged warnings, oldest first; no reason or note) and `acknowledgeModerationNotice` (the OK). |
| MOD-34 | Each sanction needs its permission (`user:warn`, `user:suspend`, `user:ban`, `user:restore`) on top of `report:resolve` when taken from a report. Queues need `report:read` (`flag:review` for flags); the chat snapshot in a report needs `evidence:read`. |
| MOD-35 | (withdrawn) |

### Member notices (apps)

| Rule | Value |
|---|---|
| MOD-36 | Mobile checks `myModerationNotices` on open and on every return to the foreground while the member is in the main app (past onboarding). Web checks it when the member app layout mounts (after sign-in) and whenever the tab regains focus. A failed check shows nothing and retries on the next trigger. |
| MOD-37 | Each warning is a blocking dialog, oldest first, one at a time: title "A warning from our moderators", the generic message (with the warning's date, in the member's language; never the moderator's reason or note, MOD-16), a **Read the Community Guidelines** link (mobile: the in-app page, the dialog hides while it is open and comes back on return; web: `/community-guidelines` in a new tab) and **I understand**, which calls `acknowledgeModerationNotice` and shows the next one. No other way closes it; a failed acknowledge keeps it open with "Couldn't save that". |
| MOD-38 | Suspend and ban revoke every session, so the apps fall back to the sign-in screen on the next refresh. The next sign-in attempt returns `ACCOUNT_SUSPENDED` (with `until`) or `ACCOUNT_BANNED`, shown on the sign-in screen ("Your account is suspended until {date}." / "This account has been banned for breaking our Community Guidelines."). |

## Appeals

Phase: 🔵 Post-MVP (NOL-80). A member who is banned or suspended appeals the sanction from the
sign-in error screen; a moderator upholds or overturns it; the member hears back by email.

```
sign-in → ACCOUNT_BANNED / ACCOUNT_SUSPENDED + appealToken
        → banned screen (reason category, Community Guidelines, appeal form)
        → submitBanAppeal(token, message) → PENDING
        → moderator: UPHOLD (sanction stays) | OVERTURN (restore) → email to the member
```

| Rule | Value |
|---|---|
| MOD-80 | **Eligibility.** One appeal per sanction action: the member's current `BAN`, or `SUSPEND` while it lasts. A ban with reason key `underage` cannot be appealed in the app (age disputes need ID checks through the support form; its ban-list entries stay for good, MOD-18). A ban-list hit with no member behind it (an entry added by hand, MOD-23) has nothing to appeal. Warnings are not appealable. |
| MOD-81 | **How a banned member authenticates.** They cannot hold a session, so the sign-in itself is the proof: an OTP, Google, Apple or Facebook sign-in refused with `ACCOUNT_BANNED` or `ACCOUNT_SUSPENDED` carries, next to `until`, `appealStatus` (`NONE`, `PENDING`, `UPHELD`, `OVERTURNED`, `UNAVAILABLE`), `reasonCategory` (the sanction's reason key, e.g. `harassment`; null for a hand-added entry) and, only when `appealStatus` is `NONE`, an `appealToken`. The token is random (32 bytes, base64url), stored in the cache as its SHA-256 for **30 minutes**, bound to the member and the sanction action, and **single-use**. Cache down: no token this time, signing in again retries. A session refresh refusal carries none of this. |
| MOD-82 | `submitBanAppeal(input: { appealToken, message, locale? })` needs no session. `message` is 20–2000 characters (trimmed). It burns the token and creates a `BanAppeal` (`PENDING`) for that action, returning `{ id, status, sanctionType, createdAt }`. A second appeal for the same action fails with `ALREADY_APPEALED`; an unknown, expired or used token with `APPEAL_TOKEN_INVALID`; a sanction that was lifted meanwhile with `NOT_ELIGIBLE`; a message out of range with `MESSAGE_LENGTH`. Rate limit: **5 submissions per IP per hour** (`RATE_LIMITED`). |
| MOD-83 | **SLA.** Appeals are worked oldest first, target first response **72 h**. A suspension that ends before the decision ends normally; its appeal stays in the queue and is decided like any other (an overturn then only clears the record and sends the mail). |
| MOD-84 | **Admin queue** `adminAppealQueue(status = PENDING, first, after)` (`report:read`): oldest first; each item shows the member (name, current status), the appeal message and date, the original action (type, reason key, moderator note, date, `until`, acting moderator), the member's reports (up to 20 newest, with reasons, status and a link to the report case where the evidence is, MOD-27 logs viewing it) and the ban-list entry count of that action. No claims in this version (like flags). `adminModerationQueueCounts.pendingAppeals` counts the `PENDING` appeals. |
| MOD-85 | **Decision** `adminDecideBanAppeal(input: { appealId, decision: UPHOLD \| OVERTURN, note })` (`report:resolve`; `OVERTURN` also needs `user:restore`). The note (≥ 10 characters) is internal, never shown to the member (MOD-16). A decided appeal fails with `ALREADY_RESOLVED`. |
| MOD-86 | **Overturn** runs `restore` (moderation.md Actions) with reason key `appeal_overturned` and the note, in the same transaction as the appeal update: status back to `active` (or `onboarding`), the ban-list entries that ban wrote are removed (MOD-22). If the member is no longer sanctioned (suspension over, already restored) only the appeal is closed. |
| MOD-87 | **Audit.** Both decisions write `appeal.uphold` / `appeal.overturn` (entity `Appeal`, the appeal id, before/after status, the note, the action id); an overturn also writes the `user.restore` entry of the restore. The submission is not an admin action and is not audited; the row keeps the submitting IP. |
| MOD-88 | **Email.** After the decision commits, the member gets the `appeal-decided` mail (EN / VI by the appeal's locale, else the member's): overturned → "your account is restored, you can sign in again"; upheld → "the decision stands", with the Community Guidelines link. Generic text only, never the note. A member without a real email (phone-only, ACC-152) gets no mail and sees the outcome as `appealStatus` on the next sign-in attempt. A failed mail never fails the decision. |
| MOD-89 | **Apps.** Mobile: a refused sign-in with either code opens the **banned screen** (`/(auth)/banned`) instead of an inline error: title ("Your account is banned" / "Your account is suspended until {date}"), the reason category label ("Reason: Harassment"; unknown keys read "Other"), a **Community Guidelines** link (the in-app page), and by `appealStatus`: the appeal form (message box with a counter, Send) when a token is present; "Your appeal is being reviewed. We'll email you." for `PENDING`; "Your appeal was reviewed and the decision stands." for `UPHELD`; "Appeals aren't available for this decision. Contact support." with the support link for `UNAVAILABLE`. After sending: "Thanks. We'll review your appeal within 3 days and email you." Web: the same page at `/appeal` (unprefixed like sign-in, state kept in memory only, never in the URL); opened directly without a refused sign-in it shows "Sign in to appeal" with the sign-in link. |
| MOD-90 | Retention: appeals are kept with the moderation history (5 years, MOD-26) and survive the account purge like the actions. |

Errors: `APPEAL_TOKEN_INVALID`, `ALREADY_APPEALED`, `NOT_ELIGIBLE`, `MESSAGE_LENGTH`, `RATE_LIMITED`, `NOT_FOUND`, `ALREADY_RESOLVED`, `NOTE_REQUIRED`.

## Selfie verification

Withdrawn: the boilerplate has no selfie verification, verified badge or face check.

| Rule | Value |
|---|---|
| MOD-60 | (withdrawn) |
| MOD-61 | (withdrawn) |
| MOD-62 | (withdrawn) |
| MOD-63 | (withdrawn) |
| MOD-64 | (withdrawn) |
| MOD-65 | (withdrawn) |
| MOD-66 | (withdrawn) |
| MOD-67 | (withdrawn) |
| MOD-68 | (withdrawn) |
| MOD-69 | (withdrawn) |
| MOD-70 | (withdrawn) |

## Ban list

The storage and checks are defined in [Accounts](/specs/boilerplate/accounts#ban-list)
(ACC-70 to ACC-74): identities are stored as HMAC hashes of the canonical email,
`google:<sub>` and `apple:<sub>`; a hit returns `ACCOUNT_BANNED` and creates no user.
This spec adds the moderation side:

| Rule | Value |
|---|---|
| MOD-20 | `ban` writes the ban-list entries (ACC-70) in the same transaction as the sanction and the audit entry. Phone hashes join the list when phone sign-in ships (post-MVP). |
| MOD-21 | The admin ban-list screen shows only the hash prefix, the identifier type (email, phone, sign-in identity), the date, the acting admin (`actorEmail`, the AdminAccount's email), the reason key and the banned member id (the list cannot be reversed into an email). Newest first, 50 per page. Add and remove are offered only with `ban_list:write`. |
| MOD-22 | Entries are removed by `restore` (those created by that member's bans, except reason `underage`, MOD-18) or manually by an `admin` with a note, both audited. A value already on the list keeps its original row. |
| MOD-23 | Adding an entry by hand (e.g. an email known to be abusive) takes the type, the raw value, a reason key (the sanction reasons, MOD-16) and a note (10+ characters), hashes the value, and never stores it. Requires role `admin`. Removing one by hand asks for a note in a confirm step (MOD-22). |
| MOD-24 | Deleting an account never clears a ban (ACC-64); the ban-list rows and audit trail survive the purge (ACC-61). |

## Audit log

| Rule | Value |
|---|---|
| MOD-25 | Every moderator and admin action is logged: actor, action, target type and id, reason key, note, before/after status, related report ids, timestamp, IP. |
| MOD-26 | The log is **append-only**: no update or delete via any API. Retained for 5 years. |
| MOD-27 | Viewing a member's evidence or chat snapshot is also logged (`evidence_viewed`). |
| MOD-28 | A member's moderation history on the user detail page is built from this log plus reports ([Admin](/specs/boilerplate/admin#user-detail)). |

## Acceptance

1. Suspending a member for 7 days revokes sessions, sign-in returns `ACCOUNT_SUSPENDED` with `until`, and after 7 days they can sign in again without any action.
2. A banned email, or a Google/Apple subject of the banned member, cannot sign up or sign in and gets `ACCOUNT_BANNED` (ACC-71).
3. Every action in 1–2 produces an audit entry; no endpoint can edit or delete one.
4. `restore` removes the ban-list entries created by that ban.
