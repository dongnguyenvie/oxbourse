---
title: Chat
description: One-to-one conversations opened through the conversation gate — text and photo messages, unsend, realtime delivery over WebSocket, read receipts, typing indicator, unread counts, ordering, closing rules and rate limits.
order: 20
prefixes: [CHA]
covers: 'Conversation gate, opening a 1-1 conversation, text and photo messages, realtime, read receipts, typing, unread, closing, unsend, rate limits'
---

# Chat

Principles P2 and P3 ([Boilerplate](/specs/boilerplate/_index)) govern this whole
document. Phase: 🟢 MVP. `chats` is a demo module: messages only; who may talk to whom is
decided by the conversation gate (CHA-123), so a fork plugs in its own rule (a match, a follow,
an order) without touching the module.

## Conversation

| Rule | Value |
|---|---|
| CHA-1 | (withdrawn → CHA-124) |
| CHA-2 | A conversation has exactly two members as participants. Nobody else can read or write it; moderators see only the evidence attached to a report ([Moderation](/specs/boilerplate/moderation)). |
| CHA-3 | (withdrawn) |
| CHA-4 | A conversation is `open` or `closed`. A `closed` one is unreachable for both members (CHA-25 to CHA-29). |

## Opening a conversation

| Rule | Value |
|---|---|
| CHA-123 | **Conversation gate**. A conversation is opened only when `ConversationGate.CanMessage(ctx, from, to)` allows it. The port is declared by `chats` in its own `biz` (ENG-475); the default binding in `internal/app/adapters_chats.go` allows every pair unless either member blocked the other ([Safety](/specs/boilerplate/safety#block)). A fork replaces the binding to require its own relation; the module does not change. |
| CHA-124 | `createConversation(input: { memberId })` (`POST /v1/conversations`) opens the 1-1 conversation between the caller and `memberId`, or returns the existing one (unique on the unordered pair, idempotent under concurrent calls). Returns `CreateConversationOutput { conversation }`. The caller's own id → `INVALID_TARGET`; an unknown or not `ACTIVE` member → `NOT_FOUND`; the gate refuses (CHA-123) → `CHAT_NOT_ALLOWED`. |
| CHA-125 | The gate is asked on every `createConversation`, also when the pair already has a conversation: a refusal answers `CHAT_NOT_ALLOWED` and never returns, reopens or reveals the existing one. Sending in an open conversation does not ask the gate; an open conversation is closed only by CHA-25. |

## Messages

| Rule | Value |
|---|---|
| CHA-5 | Message types: `text` and `photo`. One type per message; a photo message has no caption. |
| CHA-6 | Text: 1–1000 characters after trimming leading/trailing whitespace. Empty or whitespace-only is rejected with `MESSAGE_EMPTY`; longer than 1000 with `MESSAGE_TOO_LONG`. |
| CHA-7 | Photo: JPEG, PNG or HEIC (HEIC converted to JPEG on upload); max 10 MB before processing; longer edge resized to max 1600 px; EXIF (including GPS) stripped. Other types are rejected with `PHOTO_UNSUPPORTED`. |
| CHA-8 | One photo per message. A photo message is delivered once its upload is confirmed and processed (CHA-7); there is no automatic screening, and a photo is reported like any message (Safety). |
| CHA-9 | Every message has a client-generated `clientMessageId` (unique per sender, ≤ 64 characters). Sending the same `clientMessageId` again returns the existing message (idempotent retry); reusing it in another conversation is `NOT_FOUND`. |
| CHA-10 | Messages cannot be edited. The sender can unsend a message within 15 minutes (CHA-90). When a member deletes their account their conversations close (CHA-25); messages are purged under CHA-27. |
| CHA-11 | Message status for the sender: `sending` (until the server stored it) → `sent` → `read`. `delivered` (recipient device received it) is Later; the MVP shows `sent` until the recipient reads. |

## Realtime

| Rule | Value |
|---|---|
| CHA-12 | Transport: realtime events over the one WebSocket `/v1/realtime` (ENG-36..38), authenticated with the same JWT as HTTP. Reads and writes stay on HTTP. |
| CHA-13 | Events on the socket (envelope `{ type, data }`, ENG-38): `messageAdded` (the member's own sends included, for their other devices), `messageUnsent` (CHA-92), `typingChanged`, `conversationRead` (read receipts of both members) and `conversationClosed` (CHA-25, ids only). There is no per-conversation subscription: the hub delivers every event to the sockets of its recipient only, and a client that watches one conversation filters by `conversationId`. Delivery checks membership again; a conversation the member cannot reach is `NOT_FOUND` on HTTP (CHA-29). |
| CHA-14 | Events fan out through the `pubsub` component (a shared driver across instances) so any API instance can serve any socket. |
| CHA-15 | On reconnect the client refetches messages with `after: <last known message id>`; no event is assumed to be delivered. The server never relies on the socket for correctness. |
| CHA-16 | When the recipient has no live viewing of the conversation, a push is sent ([Notifications](/specs/boilerplate/notifications)). A client viewing X calls `setConversationViewing` (CHA-121); notifications read the presence through `ChatsService.isViewing` to skip the push (NTF-2). |
| CHA-121 | `setConversationViewing(input: { conversationId, viewing })` (`PUT /v1/conversations/{conversationId}/viewing`): a client with the conversation open sends `viewing: true` at once and every 30 s, and `viewing: false` on leaving. The server keeps a cache key per member and conversation with a 60 s TTL, deleted on `false`; a cache outage is logged and never fails the call. Answers `{ ok }`; `NOT_FOUND` as CHA-29. |
| CHA-122 | (withdrawn → CHA-124) |

## Read receipts, typing, unread

| Rule | Value |
|---|---|
| CHA-17 | `markConversationRead(input: { conversationId, messageId })` stores the reader's `lastReadMessageId`; it only moves forward. All messages up to it become `read` for the sender. |
| CHA-18 | The client calls it when the chat screen is focused and the message is visible. Read receipts cannot be turned off in the MVP. |
| CHA-19 | Typing: `setTyping(input: { conversationId, isTyping })` is throttled to one call per 3 s on the client; the server expires the typing state after 5 s without a refresh and never persists it. Typing is not sent when the other side is blocked or the conversation is closed. |
| CHA-20 | Unread count per conversation = messages from the other member with id > `lastReadMessageId`, counted up to 100 (`UNREAD_COUNT_CAP`): every client shows `99+` above 99, so the cap changes no badge and bounds the work of a long-unread conversation. The app badge = sum over open conversations, capped at display `99+`. Closed conversations count as 0. The conversation list counts only the conversations of its page (ENG-600). |

## List

| Rule | Value |
|---|---|
| CHA-21 | Conversation list is ordered by `lastMessageAt` descending; conversations without messages are excluded (the member who opened one reaches it through `createConversation`). Ties break by conversation id descending. |
| CHA-22 | Each row: the other member's name and first gallery photo ([Photos](/specs/boilerplate/photos)), last message preview (`📷 Photo`, or `Message unsent` in italics), time, unread count. |
| CHA-22a | (withdrawn) |
| CHA-23 | Cursor-based pagination, 30 rows per page. Messages: newest first, 50 per page. |

## Closing

| Rule | Value |
|---|---|
| CHA-24 | (withdrawn) |
| CHA-25 | **Block** (either direction), ban, and account deletion close the conversation (P2.3): it vanishes from both lists and the other member gets only `conversationClosed`, so they cannot tell the reason (P3.1, P3.2). A block cannot be undone in the MVP (P2.6), so a blocked pair never regains the conversation. |
| CHA-26 | **Report** also blocks, so CHA-25 applies. |
| CHA-27 | Closed conversations and their messages are kept for 180 days for moderation evidence, then hard-deleted. They are unreadable to both members throughout. Evidence snapshots attached to reports outlive this ([Safety](/specs/boilerplate/safety#report)). |
| CHA-28 | A suspended or banned member cannot sign in ([Accounts](/specs/boilerplate/accounts#member-status)), so they cannot send. |
| CHA-29 | Sending, reading or setting presence on a closed or non-existent conversation, or one the caller is not part of, fails with `NOT_FOUND` whatever the cause (P3.4), so the reason is never revealed. |

## Icebreakers

| Rule | Value |
|---|---|
| CHA-50 | (withdrawn) |
| CHA-51 | (withdrawn) |
| CHA-52 | (withdrawn) |
| CHA-53 | (withdrawn) |
| CHA-54 | (withdrawn) |
| CHA-55 | (withdrawn) |

## Are you sure?

| Rule | Value |
|---|---|
| CHA-60 | (withdrawn) |
| CHA-61 | (withdrawn) |
| CHA-62 | (withdrawn) |
| CHA-63 | (withdrawn) |
| CHA-64 | (withdrawn) |
| CHA-65 | (withdrawn) |
| CHA-66 | (withdrawn) |

## GIFs

| Rule | Value |
|---|---|
| CHA-70 | (withdrawn) |
| CHA-71 | (withdrawn) |
| CHA-72 | (withdrawn) |
| CHA-73 | (withdrawn) |
| CHA-74 | (withdrawn) |
| CHA-75 | (withdrawn) |

## Voice notes

| Rule | Value |
|---|---|
| CHA-80 | (withdrawn) |
| CHA-81 | (withdrawn) |
| CHA-82 | (withdrawn) |
| CHA-83 | (withdrawn) |
| CHA-84 | (withdrawn) |
| CHA-85 | (withdrawn) |

## Unsend

| Rule | Value |
|---|---|
| CHA-90 | The sender can unsend their own message within **15 minutes** of `createdAt` with `unsendMessage(messageId)`. Later → `UNSEND_EXPIRED`. Someone else's message or an unreachable conversation → `NOT_FOUND` (CHA-29). Unsending twice returns the same result. |
| CHA-91 | For both members the message becomes a placeholder: kind kept, content gone (`text`, `photoUrl` null), `unsentAt` set. The clients show "Message unsent" in italics in place of the bubble, on both sides. It no longer counts as unread (CHA-20); as the last message it previews as `Message unsent`. |
| CHA-92 | Event: `messageUnsent` delivers the placeholder message to both members (same delivery as `messageAdded`, CHA-13). Clients replace the bubble by id; a client that missed it sees the placeholder on the next refetch (CHA-15). A push already delivered is not recalled. |
| CHA-93 | **Evidence retention**: unsending hides the content from members only. The row, its text and its file stay in the database for **180 days** after `unsentAt`, readable only by the report evidence snapshot ([Safety](/specs/boilerplate/safety#report)), which copies them like any message (and marks them `unsentAt`). After 180 days a nightly job scrubs the content (text cleared, photo file released); the CHA-27 purge removes everything when the conversation closes for good. The member's data export does not include unsent messages. |
| CHA-94 | Unsend is offered from the message's long-press menu (mobile) or hover menu (web), only on own messages younger than 15 minutes (`unsendableUntil`), with a confirmation "Unsend this message? It will be removed for both of you." |

## Video call

### Opt-in

| Rule | Value |
|---|---|
| CHA-100 | (withdrawn) |
| CHA-101 | (withdrawn) |
| CHA-102 | (withdrawn) |
| CHA-103 | (withdrawn) |

### Provider

| Rule | Value |
|---|---|
| CHA-104 | (withdrawn) |
| CHA-105 | (withdrawn) |
| CHA-106 | (withdrawn) |
| CHA-107 | (withdrawn) |

### Lifecycle

| Rule | Value |
|---|---|
| CHA-108 | (withdrawn) |
| CHA-109 | (withdrawn) |
| CHA-110 | (withdrawn) |
| CHA-111 | (withdrawn) |
| CHA-112 | (withdrawn) |
| CHA-113 | (withdrawn) |
| CHA-114 | (withdrawn) |
| CHA-115 | (withdrawn) |

### Notifications

| Rule | Value |
|---|---|
| CHA-116 | (withdrawn) |
| CHA-117 | (withdrawn) |

### Clients

| Rule | Value |
|---|---|
| CHA-118 | (withdrawn) |
| CHA-119 | (withdrawn) |
| CHA-120 | (withdrawn) |

## Rate limits

| Rule | Value |
|---|---|
| CHA-30 | Per member: max 30 messages per minute across all conversations, max 20 per minute in one conversation, max 1000 per day. Over the limit → `RATE_LIMITED` with `retryAfterSeconds`. |
| CHA-31 | Photos: max 10 per hour per member. |
| CHA-32 | (withdrawn) |
| CHA-126 | Opening conversations: max 30 `createConversation` calls per hour per member (an existing conversation returned counts too). Over the limit → `RATE_LIMITED` with `retryAfterSeconds`. |

## API

| Operation | Notes |
|---|---|
| `createConversation(input: { memberId })` | CHA-123..125. `POST /v1/conversations`. Returns `CreateConversationOutput { conversation }`. |
| `conversations(first, after)` | CHA-21..23. Each row: `id`, `otherUserId`, `other` (member summary `{ id, name, photoUrl }`, null while not visible), `lastMessage`, `lastMessageAt`, `unreadCount`, `otherLastReadMessageId`. |
| `conversation(input: { conversationId })` | One open conversation (chat screen header). Returns `ConversationOutput { conversation }`. |
| `messages(input: { conversationId, first, before, after })` | Returns `MessagesOutput { data, pageInfo }`, newest first; `before` and `after` are message ids. `before` pages back; `after` returns the oldest page newer than a known id (CHA-15), with `hasPreviousPage` when more remain. |
| `createChatPhotoUpload(input: { contentType, sizeBytes })` | Private presigned PUT (feature `CHAT_PHOTO`); returns `CreateChatPhotoUploadOutput { uploadId, uploadUrl, expiresAt }`. |
| `sendMessage(input: { conversationId, clientMessageId, text?, photoUploadId? })` | Exactly one of `text` / `photoUploadId`. A photo message's `photoUrl` is a signed URL valid 5 minutes, only reachable through the two members' queries. A message carries `unsentAt` and, on own messages, `unsendableUntil`. |
| `unsendMessage(messageId)` | CHA-90..92. Returns the placeholder message. |
| `markConversationRead(input: { conversationId, messageId })` | CHA-17. Returns `MarkConversationReadOutput { receipt }`. |
| `setTyping(input: { conversationId, isTyping })` | CHA-19. Cache key with a 5 s TTL. Returns `{ ok }`. |
| `unreadSummary { conversations, messages }` | CHA-20, for tab badges. |

Every chat operation follows ENG-58..66: one `input`, an `<Op>Output` with named fields (`SendMessageOutput { message }`, `CreateConversationOutput { conversation }`, `MessageAddedOutput { message }`, `ConversationReadOutput { receipt }`); `unsendMessage` takes `input: { messageId }`.

Error codes: `MESSAGE_EMPTY`, `MESSAGE_TOO_LONG`, `PHOTO_UNSUPPORTED`, `UNSEND_EXPIRED`, `CHAT_NOT_ALLOWED` (CHA-124), plus the shared `NOT_FOUND`, `INVALID_TARGET`, `RATE_LIMITED`.

Events (after commit): `chats.messageSent` (once the message is visible to the recipient) with `first` set for the first message of the conversation (analytics `first_message_sent`); `chats.conversationOpened` (CHA-124, ids only, on a new conversation).

Photo processing (HEIC → JPEG, resize, EXIF strip, CHA-7) runs on upload confirm through the `imageproc` component; until it is done the stored original is served through the signed URL only.

## Mobile app

| Rule | Value |
|---|---|
| CHA-40 | **Chat tab**: the conversation list (CHA-21, CHA-22), 30 per page, pull to refresh, refetched on tab focus. The tab badge is `unreadSummary.messages` (CHA-20), `99+` above 99. |
| CHA-41 | The one socket (`messageAdded` for all conversations) stays open while signed in: it moves the conversation to the top with the new preview and bumps its unread count unless that chat is on screen; a message for an unlisted conversation refetches the list and the badge. A socket reconnect or the app returning to the foreground refetches the list, the badge and the open chat (CHA-15). |
| CHA-42 | **Chat screen**: inverted list, newest at the bottom, 50 older messages per scroll-up page, day separators (Today, Yesterday, then the date). Header: the other member's first gallery photo and name; tapping opens their gallery. |
| CHA-43 | Sending: the bubble shows at once (dimmed) with a fresh `clientMessageId` (UUID). On failure it stays with "Not sent. Tap to retry" and a toast; a retry reuses the same `clientMessageId` (CHA-9), and a photo already uploaded is not uploaded again. Text is trimmed and capped at 1000 characters in the field (CHA-6). |
| CHA-44 | Photo: one image from the library, resized to 1600 px on the long edge and re-encoded as JPEG 0.8 on the device (EXIF dropped), then `createChatPhotoUpload` → PUT → `sendMessage`. While the PUT runs the bubble shows a progress bar over the photo (CHA-11). Tapping a photo opens it full screen: pinch to zoom (up to 4x, around the fingers), drag while zoomed, double tap to zoom in and out; a tap while not zoomed closes it. |
| CHA-45 | Typing: `setTyping(true)` at most every 3 s while the field has text, `setTyping(false)` when it is cleared, on send and on leaving. The other side's dots hide on `isTyping: false`, on their next message, or 6 s after the last event (the server sends nothing on expiry). The client calls `setConversationViewing` only while the app is in the foreground, so a backgrounded chat does not count as viewing (CHA-16). |
| CHA-46 | Read: while the screen is focused and the app is in the foreground, the client marks read up to the newest incoming message, again on every new one (CHA-17, CHA-18). "Seen" shows under my newest sent message once the other member's `lastReadMessageId` (from the conversation, `conversationRead` or the message `status`) reaches it, and not while a send of mine is pending. |
| CHA-47 | Closed: a `NOT_FOUND` on any chat call, `conversationClosed`, or my own block drops the conversation from the list and leaves the chat screen with no message (CHA-25..29). |
| CHA-48 | (withdrawn → CHA-127) |
| CHA-49 | (withdrawn) |
| CHA-127 | "Message" on a member directory row ([Accounts](/specs/boilerplate/accounts)) calls `createConversation` and opens its chat screen; `CHAT_NOT_ALLOWED` shows a toast and stays on the list. The web app does the same. |

## Acceptance

1. A member can open a conversation with an active member from the directory and exchange text; opening it again returns the same conversation.
2. When A has blocked B (or B has blocked A), `createConversation` between them fails with `CHAT_NOT_ALLOWED`; with the gate rebound to "always refuse", every `createConversation` fails the same way.
3. A 1001-character message is rejected; a 1000-character one is accepted.
4. After A blocks B, B's `sendMessage` fails with `NOT_FOUND` and B's conversation list no longer shows A.
5. Replaying a `sendMessage` with the same `clientMessageId` creates one message.
6. Marking read up to message N makes the sender's messages ≤ N `read`; marking an older id afterwards changes nothing.
7. The 31st message within a minute is rejected with `RATE_LIMITED`.
8. The conversation list is ordered by latest message; a new message moves its conversation to the top.
