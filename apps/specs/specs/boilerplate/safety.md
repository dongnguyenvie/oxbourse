---
title: Safety
description: Block, report (reasons, evidence snapshots, auto-hide), user flags and rate limits.
order: 22
prefixes: [SAF]
covers: 'Block, report reasons and evidence snapshots, auto-hide, user flags, report, sign-up and message rate limits'
---

# Safety

Applies principle 2 (*block beats everything*) and principle 3 (*negative actions
are never revealed*). Phase: 🟢 MVP. Moderator handling of reports is in
[Moderation](/specs/boilerplate/moderation).

## Block

| Rule | Value |
|---|---|
| SAF-1 | A member can block any other member from the member page (reached from the member directory), the chat header and the photo gallery viewer. |
| SAF-2 | A block is symmetric in effect (P2.1): neither side ever sees the other again. |
| SAF-3 | A block removes the pair from: the member directory (`GET /v1/members`), the conversation list, chat ([Chat](/specs/boilerplate/chat) CHA-25), photo gallery reads ([Photos](/specs/boilerplate/photos) PHO-9), push ([Notifications](/specs/boilerplate/notifications#quiet-rules)), and member lookups by id (`NOT_FOUND`, P2.2). Opening a conversation with a blocked member (`POST /v1/conversations`) is refused by the conversation gate with `CHAT_NOT_ALLOWED` (CHA-123, CHA-124). The filter is applied in the database query (P2.5). |
| SAF-4 | (withdrawn) |
| SAF-5 | The blocked member is told nothing (P3.1). Their client sees the conversation close and the member become unavailable, exactly as for a deleted account (P3.2). |
| SAF-6 | **There is no unblock in the MVP** (P2.6). A blocked pair stays blocked. Blocks are deleted only by the account purge (P2.7, ACC-61). |
| SAF-7 | Blocking an already-blocked member is a no-op that returns success. Blocking yourself returns `INVALID_TARGET`. |
| SAF-8 | A ban hashes the banned member's identities into the ban list ([Moderation](/specs/boilerplate/moderation#ban-list)); that is separate from member-to-member blocks. |

## Block contacts

Withdrawn: contact blocking is not part of the boilerplate.

| Rule | Value |
|---|---|
| SAF-47 | (withdrawn) |
| SAF-48 | (withdrawn) |
| SAF-49 | (withdrawn) |
| SAF-50 | (withdrawn) |
| SAF-51 | (withdrawn) |
| SAF-52 | (withdrawn) |
| SAF-53 | (withdrawn) |
| SAF-54 | (withdrawn) |
| SAF-55 | (withdrawn) |
| SAF-56 | (withdrawn) |
| SAF-57 | (withdrawn) |

## Report

### Reasons

| Key | EN label | VI label |
|---|---|---|
| `fake_profile` | Fake account / not a real person | Tài khoản giả / không phải người thật |
| `inappropriate_photos` | Inappropriate photos | Ảnh không phù hợp |
| `inappropriate_messages` | Inappropriate or offensive messages | Tin nhắn không phù hợp hoặc xúc phạm |
| `harassment` | Harassment or threats | Quấy rối hoặc đe dọa |
| `spam_scam` | Spam, scam or selling something | Spam, lừa đảo hoặc rao bán |
| `underage` | Appears to be under 18 | Có vẻ dưới 18 tuổi |
| `offline_behavior` | Bad behaviour in person | Hành vi xấu ngoài đời |
| `other` | Something else | Lý do khác |

An optional free-text note (max 500 characters) is allowed with any reason and
required for `other`.

### Rules

| Rule | Value |
|---|---|
| SAF-9 | Report entry points: the member page, the chat header menu and the photo gallery viewer. |
| SAF-10 | A report **also blocks** the target (SAF-1–SAF-5 apply immediately) in the same transaction. The reporter cannot choose to report without blocking. |
| SAF-11 | One open report per (reporter, target); reporting again within 30 days adds the new reason to the existing report instead of a second row. |
| SAF-12 | **From a chat**: the report attaches the last **50** messages of the conversation (both sides, in order, with timestamps and photo links) as an immutable evidence snapshot, plus the conversation id. Evidence is kept even though the conversation is closed by SAF-10 and outlives the normal message retention for as long as the report is open or actioned. |
| SAF-13 | (withdrawn) |
| SAF-14 | The reporter sees only "Thanks, we'll review this". They get no outcome message in the MVP. The target is never told (principle 3). |
| SAF-15 | Reports are rate limited: max 10 per reporter per day. Beyond that `RATE_LIMITED`. |
| SAF-16 | A report with `underage` auto-hides the target immediately (SAF-20, P1.5) and raises the queue item to `urgent` ([Moderation](/specs/boilerplate/moderation#queues)). |
| SAF-17 | Reports from a member who is themselves banned, or who filed 5+ reports in the last 30 days that moderators dismissed as `not_a_violation`, are still stored but sorted lower and do not count toward auto-hide (SAF-19). |

## Auto-hide

| Rule | Value |
|---|---|
| SAF-18 | A member is **auto-hidden** when they have open reports from **3 distinct members** within a rolling 30 days. |
| SAF-19 | Counted: reports from distinct reporters who are not excluded by SAF-17. Multiple reports by one reporter count once. |
| SAF-20 | Auto-hide sets the member's status to `hidden` ([Accounts](/specs/boilerplate/accounts#member-status)): removed from the member directory, and nobody can open a new conversation with them; existing conversations are unchanged and still work (CHA-28). |
| SAF-21 | The hidden member sees no banner and no explanation; their app behaves normally except that they stop appearing to other members (principle 3). |
| SAF-22 | The auto-hide ends only when a moderator resolves the case: `dismiss` or `restore` lifts it; `warn`, `suspend`, `ban` apply their own state ([Moderation](/specs/boilerplate/moderation#actions)). Reports resolved as `not_a_violation` no longer count toward SAF-18. |
| SAF-23 | Auto-hide creates an `urgent` queue item "auto-hidden member". Target time to first review: 24 h. |

## Anti-spam

| Rule | Value |
|---|---|
| SAF-24 | (withdrawn) |
| SAF-25 | **Message rate limits**: as [Chat](/specs/boilerplate/chat#rate-limits) CHA-30 and CHA-31. |
| SAF-26 | (withdrawn) |
| SAF-27 | (withdrawn) |
| SAF-28 | (withdrawn) |
| SAF-29 | A device or IP creating more than 3 accounts in 24 h gets `RATE_LIMITED` at sign-up. Email OTP request limits are ACC-9 (10 per email per rolling 24 h, 30 per IP per hour). |

## Profile text rules

Withdrawn: there are no profile fields in the boilerplate. Offensive content is handled by
reports.

| Rule | Value |
|---|---|
| SAF-30 | (withdrawn) |
| SAF-31 | (withdrawn) |
| SAF-32 | (withdrawn) |

## API

Module `safety`. Tables: `blocks`, `reports`, `report_snapshots`, `user_flags`.

| Operation | Notes |
|---|---|
| `blockUser(input: { userId })` | SAF-1..7. Returns `{ ok: true }`, also when already blocked. Emits `safety.blocked`, on which chats closes the pair's conversation (CHA-25). Errors: `INVALID_TARGET` (self), `NOT_FOUND` (no such account). No `unblockUser` (SAF-6). |
| `reportUser(input: { userId, reason, details?, context, conversationId? })` | SAF-9..17. `reason` is the upper-case key of the table above (`FAKE_PROFILE`, …, `OFFLINE_BEHAVIOR`, `OTHER`); `context` is `MEMBER \| CHAT`. Returns `{ ok: true }` ("Thanks, we'll review this"). Errors: `DETAILS_REQUIRED` (`OTHER` without a note), `RATE_LIMITED` (SAF-15), `NOT_FOUND` (a `conversationId` the two do not share), `INVALID_TARGET`. Without `conversationId`, `MEMBER` uses the pair's conversation if one exists. |

Implementation rules not stated above:

| ID | Rule |
|---|---|
| SAF-33 | The report row, its evidence and the block are written in one transaction; closing the pair's conversation follows right after commit (the block is already visible to every check, so nothing can slip through in between). |
| SAF-34 | Evidence (`report_snapshots`) is a snapshot taken before the block: the target's display name and every non-deleted gallery photo (PHO), plus the last 50 messages when there is a conversation (unsent ones included with their content and `unsentAt`). Each photo is **copied** in object storage under `evidence/<uuid>/…`, so a photo deletion, the chat message purge or the ACC-61 purge cannot remove it; a failed copy keeps the original key with `copied: false`. A repeat report merged by SAF-11 adds a new snapshot row. A snapshot whose conversation was already purged says `purged: true`. |
| SAF-35 | Queue priority is stored on the report (`NORMAL \| URGENT`): `URGENT` for `UNDERAGE` and `HARASSMENT`, and for every open report on a member once they are auto-hidden. |
| SAF-36 | Low-trust reports (SAF-17) are marked `low_trust` at filing time. They neither count toward SAF-18 nor trigger the SAF-16 underage hide (so the hide cannot be used as a weapon by a reporter moderators keep dismissing). |
| SAF-37 | Auto-hide sets `ACTIVE` → `HIDDEN`. A member who is `PAUSED` at that moment stays paused; the open `AUTO_HIDDEN` flag keeps them out of the member directory even after they unpause. Moderation lifts it with `SafetyService.liftAutoHide` (`HIDDEN` → `ACTIVE`, flag resolved). |
| SAF-38 | Flags (`user_flags`, one unresolved per member and type): `RATE_LIMITED` is raised when a member hits the daily report cap (SAF-15) or the daily chat message cap (CHA-30); `AUTO_HIDDEN` is SAF-16 / SAF-18 (`urgent`). Other modules may raise their own flag types through `module/safety/port` (moderation's `PHOTO_REJECTIONS` is not used in the boilerplate). |
| SAF-39 | All hard rate limits (SAF-15, SAF-29 and the CHA-30 / CHA-31 message limits) live in one config, `RATE_LIMITS` in the safety module; chats reads its numbers from it. The error is `RATE_LIMITED` with `resetsAt`. |
| SAF-40 | Other modules ask through a `Blocks` trait they declare in their own `app/` (users for the member directory and lookups, chats, photos, notifications; ENG-583), which an adapter in `crates/app` satisfies from the safety module's `SafetyProvider` with `is_blocked(a, b)` (either way) / `blocked_ids(user_id)`. The member directory also excludes auto-hidden members through the `hidden` status. |
| SAF-41 | The account purge deletes the member's blocks (P2.7). Reports and evidence are kept for moderation. |

Events (after commit): `safety.blocked`, `safety.reported` (with reasons), `safety.autoHidden`, `safety.flagged`.

## Mobile client

| Rule | Value |
|---|---|
| SAF-42 | Entry points: **Report {name}** and **Block {name}** on the member page and the photo gallery viewer's menu, and in the conversation header's ⋯ menu. **Profile → Settings → Safety** links the in-app Community Guidelines page (APP-14a). |
| SAF-43 | **Block**: a confirm dialog ("You won't see each other again … They won't be told. This can't be undone.") then `blockUser`. `NOT_FOUND` counts as done (the member is gone anyway). |
| SAF-44 | **Report**: reason list (the eight reasons above, in that order) → note step (optional, required for "Something else", 500 characters, says the member will also be blocked) → `reportUser` with `context` `MEMBER` or `CHAT` (+ `conversationId`) → confirmation "Thanks, we'll review this" that says the member is blocked and will not know. The reason step links the Community Guidelines (closing the sheet, nothing is sent). |
| SAF-45 | After a block, or when the report confirmation closes, the member leaves the client at once: the member directory row, the conversation row and unread count, and any open gallery. The member page and the conversation then leave. While the report confirmation is up, the screen underneath stays even though the server already closed the conversation. |
| SAF-46 | A rejected report (`RATE_LIMITED`, `DETAILS_REQUIRED`, network) keeps the note step open with the message; a failed block shows a toast. |

## Acceptance

1. After A blocks B, neither appears in the other's member directory, conversation list or chat; B's requests for A by id, for A's photo gallery and to open a conversation with A return `NOT_FOUND`.
2. Reporting B from a chat blocks B and stores the last 50 messages (or all if fewer) as evidence.
3. Three reports from three distinct members within 30 days hide the member from the member directory; three reports from one member do not.
4. An 11th report by one member in a day returns `RATE_LIMITED` and raises a `RATE_LIMITED` flag.
