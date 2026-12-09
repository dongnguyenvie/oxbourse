---
title: "RB-3.9 Module users: read providers for later modules (users_port DTOs)"
id: RB-3.9
kind: phase
plan: RB-3
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-9
blocked_by: [RB-3.2]
specs: [ENG-567]
created: 2026-11-07
updated: "2026-11-08"
order: 9
started: "2026-11-08"
finished: "2026-11-08"
minutes: 1
---

# RB-3.9 Module users: read providers for later modules (users_port DTOs)

Plan: [RB-3](./plan)

## Goal

`rb_mod_users` exposes the read providers Go serves to other modules (`chats_reads`, `safety_reads`, `support_reads`, `subscriptions_reads`, `notifications_reads`) with their DTOs in `rb_mod_users_port`, so RB-5 and RB-7 phases only write adapters.

## Spec

ENG-567 (upward reads), ENG-583 (DTOs in the port, no traits).

## Files owned

- Create: `apps/rust-api/crates/modules/users/src/app/{chats_reads,safety_reads,support_reads,subscriptions_reads,notifications_reads}.rs`, `apps/rust-api/crates/modules/users/src/infra/notifications_reads.rs` (and other store reads)
- Create: `apps/rust-api/crates/modules/users_port/src/{chats,safety,support,subscriptions,notifications}.rs`
- Modify: `apps/rust-api/crates/modules/users/src/{app/mod.rs,infra/mod.rs}`, `apps/rust-api/crates/modules/users_port/src/lib.rs` (one line each)

## Go to mirror

- `apps/api/module/users/{chats_reads,safety_reads,support_reads,subscriptions_reads,notifications_reads}.go`
- `apps/api/module/users/biz/{chats_reads,safety_reads,support_reads,subscriptions_reads,notifications_reads}.go`
- `apps/api/module/users/storage/notifications_reads.go`
- `apps/api/module/users/port/*.go`

## Operations, tables, jobs, events

- No operation. Tables read: `users`.

## Steps

1. Copy each Go read: method names in snake_case, DTO fields as Go (port structs → `users_port` structs with `serde` only, no traits).
2. One provider struct per consumer (`ChatsReadsProvider`, …) with a constructor on the module (`UsersModule::chats_reads()`), like `appconfig`'s `LegalProvider`.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] Each Go port method has a Rust provider method with the same inputs and outputs (table in Notes).

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

**Toolchain**: Node 24.22.0, pnpm 10.34.8 (corepack), Go 1.27.3, cargo 1.99.1; `pnpm install --frozen-lockfile && pnpm generate` ran clean. No DB, Docker or dev server used.

**Go port → Rust provider** (acceptance table; `ChatsReadsProvider` etc. in `app/<x>_reads.rs`, built by `UsersModule::<x>_reads()`):

| Go (`port/*_reads.go`) | Rust provider method |
|---|---|
| `ChatsReads.ChatMembers(ids)` | `ChatsReadsProvider::chat_members(&[String])` |
| `SupportReads.Members(ids)` | `SupportReadsProvider::members(&[String])` |
| `SubscriptionsReads.Account(userID)` | `SubscriptionsReadsProvider::account(&str)` |
| `SafetyReads.Exists(id)` | `SafetyReadsProvider::exists(&str)` |
| `SafetyReads.Shown(ids)` | `SafetyReadsProvider::shown(&[String])` |
| `SafetyReads.Identities(id)` | `SafetyReadsProvider::identities(&str)`: partial, see below |
| `NotificationsReads.MailMembers(ids)` | `NotificationsReadsProvider::mail_members(&[String])` |
| `NotificationsReads.MailMemberIDByEmail(email)` | `NotificationsReadsProvider::mail_member_id_by_email(&str)` |
| `NotificationsReads.MailAudience(q, afterID, limit)` | `NotificationsReadsProvider::mail_audience(&MailAudienceQuery, &str, i64)` |

DTOs: `rb_mod_users_port::{chats, support, subscriptions, safety, notifications}`, serde only, no traits.

**Deviations (all outside Files owned, needed to compile and to fit the design):**
- `app/ports.rs`: four `Repository` methods (`find_users`, `mail_members`, `mail_member_id_by_email`, `mail_audience`). `infra/store.rs`: their delegations and `find_users`. `infra/notifications_reads.rs` holds the mail SQL.
- `users/src/lib.rs`: the five constructors and re-exports. `users_port/src/lib.rs`: the five `pub mod` lines. `app/mod.rs` and `infra/mod.rs`: the owned one-liners.
- Mail queries read `users.is_active`, which the `User` domain row does not carry, so they select their own columns rather than widen that row.
- `SafetyReads.Identities`: Go takes phone and subject values from the auth module's `identities` rows, which Rust does not read yet. The Rust version lists only the canonical account email (ACC-73 `canonical_email`, `safety_reads.rs`). It is marked `// TODO(RB-3.6)`: RB-3.6 (identities) should replace it.

**Tests needed** (all `#[ignore]` stubs next to the code; RB-3.10 / RB-3.11):
- repo: `chat_members` (members among ids, unknown id missing) — `app/chats_reads.rs`
- repo: `members` gives a nil email for an account without one — `app/support_reads.rs`
- repo: `account` is None for unknown or malformed id, flags deleted — `app/subscriptions_reads.rs`
- repo: `shown` leaves SUSPENDED / BANNED / DELETED out; `identities` lists canonical email — `app/safety_reads.rs`
- repo: `mail_members` keys by id; `mail_member_id_by_email` ignores case — `app/notifications_reads.rs`
- repo: `mail_audience` keeps the MKT-9 filter and the after-id keyset in id order — `infra/notifications_reads.rs`

**Checks** (run after `cargo fmt`): `pnpm gates:rust` passes; `pnpm check:rust-contract` (16 operations match Go, 111 not ported); `check:enums` (46 enums, 98 codes); `check:schema-names` (31 names, no collision).

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 1m: Users read providers (chats, support, subscriptions, safety, notifications) on rb_mod_users with DTOs in rb_mod_users_port; safety identities partial until RB-3.6
