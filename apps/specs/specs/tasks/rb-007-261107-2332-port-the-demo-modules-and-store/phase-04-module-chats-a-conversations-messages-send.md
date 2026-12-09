---
title: "RB-7.4 Module chats A: conversations, messages, send, unsend, chat photo uploads"
id: RB-7.4
kind: phase
plan: RB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-4
blocked_by: [RB-7.2]
specs: [CHA-1, CHA-90]
created: 2026-11-07
updated: "2026-11-08"
order: 4
started: "2026-11-08"
finished: "2026-11-08"
minutes: 20
---

# RB-7.4 Module chats A: conversations, messages, send, unsend, chat photo uploads

Plan: [RB-7](./plan)

## Goal

`rb_mod_chats` serves `conversations`, `createConversation`, `conversation`, `messages`, `sendMessage`, `unsendMessage`, `createChatPhotoUpload` with blocks respected, rate limits as Go, realtime events, `chats.conversationOpened`, `chats.messageSent`, `chats.photoPending`, and the notifications listener on `chats.messageSent`.

## Spec

CHA-1..127 (unsend CHA-90..94, rate limits CHA-30..126); ENG-342, ENG-589, ENG-590.

## Files owned

- Create: `apps/rust-api/crates/modules/chats/**`, `apps/rust-api/crates/modules/chats_port/**`
- Create: `apps/rust-api/crates/app/src/modules/chats.rs`
- Create: `apps/rust-api/crates/app/src/adapters/{chats_users,chats_safety,chats_files,chats_admin}.rs`
- Create: `apps/rust-api/crates/modules/notifications/src/app/on_message_sent.rs` (listener, generator)

## Go to mirror

- `apps/api/module/chats/model/*.go`
- `apps/api/module/chats/biz/{conversations,conversation,conversation_view,conversation_state,create_conversation,messages,message_view,send_message,unsend_message,create_chat_photo_upload,media,resolve_photo,delivery,rate_limits,reader,safety_reads,deps}.go`
- `apps/api/module/chats/storage/{conversations,conversation_members,messages,store}.go`
- `apps/api/module/chats/transport/http/{conversations,conversation,create_conversation,messages,send_message,unsend_message,create_chat_photo_upload,realtime,schemas,routes}.go`
- `apps/api/module/chats/port/*.go`
- `apps/api/module/notifications/biz/on_message_sent.go`

## Operations, tables, jobs, events

- Ops: `conversations` GET /v1/conversations, `createConversation` POST /v1/conversations, `conversation` GET /v1/conversations/{conversationId}, `messages` GET /v1/conversations/{conversationId}/messages, `sendMessage` POST /v1/conversations/{conversationId}/messages, `unsendMessage` POST /v1/messages/{messageId}/unsend, `createChatPhotoUpload` POST /v1/chat-uploads/photos.
- Tables: `conversations`, `conversation_members`, `messages`.
- Events: `chats.conversationOpened`, `chats.messageSent` (`--listen notifications`), `chats.photoPending`.

## Steps

1. `pnpm gen rust:module chats`; operations ×7; `pnpm gen rust:event chats conversationOpened`, `chats messageSent --listen notifications`, `chats photoPending`.
2. Rate limits through `deps.ratelimit` with the Go keys and windows; blocks through the safety block reads (RB-7.2).
3. Realtime events with the catalog names (`rb_mod_realtime_port` if on the base, else copied with `TODO(RB-6.1)`).
4. Notifications listener: push through `NotificationsProvider` (RB-5.3) with the Go category and text.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-7` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [x] The seven operations equal Go; rate limit keys and event payloads listed in Notes.

## Gates

- [x] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [x] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [x] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [x] Before done: merge `plan/rb-7` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Operations: the seven equal Go in `pnpm check:rust-contract` (no chats diff; the 19 left belong to admin, support, push tokens, marketing and users). `first` is optional (default 30 conversations, 50 messages, 1..=100, checked by hand as huma does); a bad `after` cursor is NOT_FOUND.
- Rate-limit keys (`deps.ratelimit`, fail open, 429 `RATE_LIMITED` with `retryAfterSeconds`): `chats:rl:min:<uid>` 30/1 min, `chats:rl:conv:<uid>:<conversationId>` 20/1 min, `chats:rl:day:<uid>` 1000/24 h (sendMessage); `chats:rl:photo:<uid>` 10/1 h (createChatPhotoUpload, with the message keys); `chats:rl:open:<uid>` 30/1 h (createConversation).
- Events (camelCase JSON, outbox): `chats.conversationOpened {conversationId, openedBy, memberId}`; `chats.messageSent {messageId, conversationId, senderId, recipientId, kind, text (preview of at most 80 chars, or null), first, createdAt}` (notifications pushes `new_message`); `chats.photoPending {messageId, senderId, storageKey, bucket}` (only when key and bucket exist).
- Realtime: `messageAdded` (`ChatMessageAddedEvent`), `messageUnsent` (`ChatMessageUnsentEvent`) sent to both members best effort; `typingChanged` and `conversationRead` are in the catalog only (senders in RB-7.5).
- Blocks: through `Blocks` / `Gate` adapters on the safety block reads (`adapters/chats_safety.rs`); members through `chats_users.rs`; files through `chats_files.rs`.
- Adapters replaced: `SafetyChats` (safety_users.rs) and `NotificationsChats::conversation_open` are real. Still `TODO(RB-7.5)`: `NotificationsChats::is_viewing` and `unread_messages`.
- `chats_admin.rs` not created: admin counts, metrics and section belong to RB-7.5 with mark read, typing, viewing, unread summary, resolve_photo, retention and export.
- Pages use the shared `rb_kernel_http::PageInfoBody` (merged from plan/rb-3); the merge also fixed `moderation_admin.rs` for the new `admin_users_consumers(&Deps)` signature (shared edit).
- Shared / outside edits: `crates/app/src/modules/mod.rs`, `crates/app/Cargo.toml`, `adapters/{mod.rs,safety_users.rs,notifications_chats.rs}`, `modules/{realtime.rs,notifications.rs}` (registers `ChatsRealtime`, passes `deps` to `NotificationsChats`); notifications `Cargo.toml`, `src/lib.rs`, `src/app/mod.rs`, `src/app/provider.rs` (`enqueue_push` helper) and the generated `on_message_sent.rs`.
- The ticket says merge `plan/rb-7`; the plan branch is `plan/rb-3`.

### Tests needed

- unit, `crates/modules/chats/src/app/*.rs` (stubs `#[ignore = "test ticket: ..."]` in each use case): send (text, photo, duplicate `clientMessageId` returns the first, blocked pair, each rate limit), unsend (window, owner only, already unsent), createConversation (existing pair, block, open limit), conversations / messages paging and `hasNextPage` / `hasPreviousPage`.
- repo, `infra/store.rs`: joined conversation grouping, `create_message` CTE (conflict returns count 0, bumps the conversation), `open_for_pair`, `last_messages`.
- http, `crates/modules/chats/src/http/*.rs`: status codes and problem codes of the seven operations, 422 on `first` out of range.
- job, `notifications/src/app/on_message_sent.rs`: pushes `new_message` only for the first message when not viewing; skipped when the recipient has the type off.
- `chats/src/lib.rs`: router lists the seven operations under tag `chats`.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 20m: chats module A: 7 operations, 3 events, new_message listener
