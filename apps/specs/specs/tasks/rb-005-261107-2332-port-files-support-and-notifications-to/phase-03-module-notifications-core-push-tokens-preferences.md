---
title: "RB-5.3 Module notifications core: push tokens, preferences, push delivery, receipts, listeners"
id: RB-5.3
kind: phase
plan: RB-5
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-5-3
blocked_by: []
specs: [NTF-1, NTF-7, NTF-13]
created: 2026-11-07
updated: "2026-11-08"
order: 3
started: "2026-11-08"
finished: "2026-11-08"
minutes: 11
---

# RB-5.3 Module notifications core: push tokens, preferences, push delivery, receipts, listeners

Plan: [RB-5](./plan)

## Goal

`rb_mod_notifications` serves `registerPushToken`, `unregisterPushToken`, `notificationPreferences`, `updateNotificationPreferences`; the push request API (gate by preferences, enqueue `notifications.push`) other modules call; jobs `notifications.push`, `notifications.receipts`, `notifications.purge-stale-tokens`; listeners on `auth.signedOut`, `auth.signedOutEverywhere`, `users.deleted`, `users.purged`.

## Spec

NTF-1..15; ENG-588 (retries), ENG-589 (listeners), ENG-587 (`rb_infra_push`).

## Files owned

- Create: `apps/rust-api/crates/modules/notifications/**`, `apps/rust-api/crates/modules/notifications_port/**` (`pnpm gen rust:module notifications`)
- Create: `apps/rust-api/crates/app/src/modules/notifications.rs`
- Create: `apps/rust-api/crates/app/src/adapters/notifications_users.rs`
- Modify: `apps/rust-api/crates/app/src/adapters/users_exports.rs` (replace TODO(RB-5.3) slot)
- Modify: `apps/rust-api/crates/app/src/adapters/admin_*.rs` (replace TODO(RB-5.3) if RB-4 is on the base)

## Go to mirror

- `apps/api/module/notifications/model/{push_token,preferences,push_text,events,jobs,constants,errors}.go`
- `apps/api/module/notifications/biz/{register_push_token,unregister_push_token,get_preferences,update_preferences,push_gate,push_queue,deliver_push,check_receipts,purge_stale_tokens,on_signed_out,on_user_gone,on_user_purged,deps}.go`
- `apps/api/module/notifications/storage/{push_tokens,preferences,store}.go`
- `apps/api/module/notifications/transport/http/{register_push_token,unregister_push_token,notification_preferences,update_notification_preferences,schemas,routes}.go`
- `apps/api/module/notifications/module.go` (jobs, retries, listeners)

## Operations, tables, jobs, events

- Ops: `registerPushToken` POST /v1/push-tokens, `unregisterPushToken` DELETE /v1/push-tokens, `notificationPreferences` GET /v1/notification-preferences, `updateNotificationPreferences` PATCH /v1/notification-preferences.
- Tables: `push_tokens`, `notification_preferences`.
- Jobs: `notifications.push` (5 attempts, 10 s backoff), `notifications.receipts`, `notifications.purge-stale-tokens` (cron as Go).
- Listeners: `auth.signedOut`, `auth.signedOutEverywhere`, `users.deleted`, `users.purged` (`pnpm gen rust:event auth signedOut --listen notifications` adds only the listener when the topic exists: check, else add `on_*` by hand at the `// gen:jobs` marker).

## Steps

1. `pnpm gen rust:module notifications`; operations ×4; jobs ×3 (rename to the Go names; retries and backoff from `module.go`).
2. Push gate: category → preference key and quiet rules as `push_gate.go`; push text keys localized as `push_text.go` (EN / VI from `packages/core` or the Go table).
3. Delivery through `deps.push` (`rb_infra_push`, Expo driver): ticket ids stored for receipts; invalid tokens dropped as Go.
4. Listeners idempotent (ENG-589): sign-out drops the session token; deleted / purged drop the member rows.
5. `notifications_port`: `PushRequest` DTO and categories other modules send; `NotificationsProvider::send_push(conn, req)` enqueues in the caller transaction.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-5` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The four operations equal Go; job names, retries and push categories listed in Notes next to Go.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-5` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- The generator adds one line to `crates/app/src/modules/mod.rs` and the dependency in `rb_app`; RB-5.1 runs beside this phase: list the lines here, the coordinator merges both.
- Lines outside ownership (the coordinator merges them with RB-5.1):
  - `crates/app/src/modules/mod.rs`: `mod notifications;` after `mod auth;` (alphabetical block)
    and `notifications::module(deps),` after `auth::module(deps),` in the module list.
  - `crates/app/Cargo.toml`: `rb_mod_notifications = { path = "../modules/notifications" }`.
  - `crates/app/src/adapters/mod.rs`: `mod notifications_chats; mod notifications_safety;
    mod notifications_users;` and their `pub use` lines.
  - New adapters outside the owned list, one file per consumer–provider pair (ENG-583):
    `adapters/notifications_safety.rs` (no-op `Blocks`, `TODO(RB-7.2)`) and
    `adapters/notifications_chats.rs` (no-op `Chats`: no conversation, so every message push is
    skipped until `TODO(RB-7.4)`; `is_viewing` / `unread_messages` `TODO(RB-7.5)`).
- `users_exports.rs`: the `TODO(RB-5.3)` is replaced by a comment; the export has no notifications
  file (ACC-141, Go `export.go`), so the `Exports` trait is unchanged.
- Push request API: `NotificationsModule::provider()` returns `NotificationsProvider`, whose
  `send_push(&rb_mod_notifications_port::PushRequest)` enqueues `notifications.push` with Go's
  `PushJob` JSON, the dedupe id (Go `queue.WithID`) and the optional delay. Deviation: the Rust
  queue is not transactional, so a caller enqueues after its commit or from a listener (Go's
  `on_message_sent` already runs as a listener, so RB-7.4 loses nothing). `PREVIEW_MAX` (80) and
  `preview()` live in the port.
- Gate consumers (`app/ports.rs`): `Accounts` (users `safety_reads().shown` for the gate and
  `notifications_reads().mail_members` for the token locale, in `adapters/notifications_users.rs`),
  `Blocks`, `Chats`; same checks and order as Go `push_gate.go`.
- Jobs, retries, schedule, listeners next to Go (`module.go`):

  | Job / listener                                  | Rust                         | Go                           |
  | ----------------------------------------------- | ---------------------------- | ---------------------------- |
  | `notifications.push`                            | 5 attempts, 10 s backoff     | `WithAttempts(5)`, 10 s      |
  | `notifications.receipts` (enqueued +15 min)     | default options              | default options              |
  | `notifications.purge-stale-tokens`              | default, schedule id `notifications-purge-stale-tokens`, `30 3 * * *` | same |
  | lane `notifications`: `auth.signedOut`          | delete the device's tokens (all when no device) | `OnSignedOut` |
  | `auth.signedOutEverywhere`, `users.deleted`     | delete all the member's tokens | `OnUserGone`               |
  | `users.purged`                                  | tokens + preferences (marketing rows: RB-5.4) | `OnUserPurged` |

- Push categories: `NotificationType::NewMessage` (`new_message`) only, as Go; toggle
  `newMessage`, text EN/VI equal to Go `push_text.go`, deep link `boilerplate://chats/<id>`,
  collapse id = conversation (NTF-3, burst key `ntf:msg:<recipient>:<conversation>` 60 s).
- Gates: before the merge of `origin/plan/rb-3`, `pnpm gates:rust`, `pnpm check:rust-contract`
  (38 operations match), `check:enums` and `check:schema-names` passed. After the merge (63ae1d1d),
  everything passes except one clippy error that came in with the base, not with this phase:
  `crates/app/tests/users_auth_flows.rs:655` `clippy::let_and_return` (RB-3.11, identical on
  `plan/rb-3`). The coordinator or RB-3.11 fixes it. Conflict resolution on
  `crates/app/Cargo.toml` and `modules/mod.rs` kept both sides (realtime, files, notifications).
- Tests needed (stubs are `#[ignore = "test ticket: ..."]`):
  - unit `domain/push_token.rs`: `is_expo_token` shapes.
  - unit `domain/push_text.rs`: EN/VI text, Someone fallback, collapse count, photo marker.
  - unit `app/push_gate.rs`: unknown / purged / suspended / blocked members, closed or viewed
    conversation, actor name and recipient locale (Go `push_gate_test.go`).
  - unit `app/provider.rs`: `send_push` payload JSON, dedupe id, delay.
  - repo `infra/store.rs`, `app/register_push_token.rs`, `app/update_notification_preferences.rs`:
    token upsert / move / re-enable, delete, stale purge, disable, preferences upsert.
  - job `app/deliver_push.rs`, `app/check_receipts.rs`, `app/purge_stale_tokens.rs`,
    `app/listeners.rs`: gating, send, dead tokens, receipts schedule, retry, listener deletes.
  - http `http/*.rs`: the four operations (200, 400 `INVALID_PUSH_TOKEN`, 422 lengths / platform /
    unknown field, 401) and Go parity.


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 11m: notifications core: 4 operations equal Go (contract check), push request API (NotificationsProvider::send_push + port PushRequest), jobs push (5x/10s) / receipts / purge-stale-tokens (30 3 * * *), listeners signedOut / signedOutEverywhere / users.deleted / users.purged; base clippy error in users_auth_flows.rs:655 noted
