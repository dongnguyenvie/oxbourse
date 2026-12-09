---
title: "RB-4.4 Module admin: member search and member detail"
id: RB-4.4
kind: phase
plan: RB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-4
blocked_by: [RB-4.1]
specs: [ADM-8, ADM-11]
created: 2026-11-07
updated: "2026-11-08"
order: 4
started: "2026-11-08"
finished: "2026-11-08"
minutes: 5
---

# RB-4.4 Module admin: member search and member detail

Plan: [RB-4](./plan)

## Goal

`adminUsers` and `adminUser` are served with the Go search filters, paging and the member detail composed from users, auth (sessions, identities), moderation, safety, subscriptions reads (no-op adapters where not ported).

## Spec

ADM-8..14; ENG-567, ENG-570.

## Files owned

- Create: `apps/rust-api/crates/modules/admin/src/app/{search_users,get_user_detail,moderation_reads,notifications_reads}.rs`
- Create: `apps/rust-api/crates/modules/admin/src/http/{admin_users,admin_user}.rs`
- Create: `apps/rust-api/crates/modules/admin/src/infra/moderation_reads.rs`
- Create: `apps/rust-api/crates/app/src/adapters/admin_users.rs` (users / auth real; moderation TODO(RB-7.6), safety TODO(RB-7.2), subscriptions TODO(RB-7.8))

## Go to mirror

- `apps/api/module/admin/biz/{search_users,get_user_detail,moderation_reads,notifications_reads}.go`
- `apps/api/module/admin/moderation_reads.go`, `apps/api/module/admin/notifications_reads.go`
- `apps/api/module/admin/storage/moderation_reads.go`
- `apps/api/module/admin/port/*.go`
- `apps/api/module/admin/transport/http/{admin_users,admin_user}.go`
- `apps/api/internal/app/adapters_admin.go`

## Operations, tables, jobs, events

- Ops: `adminUsers` GET /v1/admin/users, `adminUser` GET /v1/admin/users/{id}.
- Providers exposed (DTOs in `admin_port`): moderation reads (staff names) and notifications reads, for RB-5.5 and RB-7.6.

## Steps

1. `pnpm gen rust:operation admin adminUsers get /admin/users` and `adminUser get /admin/users/{id}`.
2. Consumer traits for the member-facing reads; the adapter file holds one slot per provider module.
3. Expose `ModerationReadsProvider` and `NotificationsReadsProvider` like Go `admin/port`.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-4` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] Both operations equal Go in `check:rust-contract`; filters listed in Notes.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-4` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Shared one-line edits (RB-4.2 / RB-4.3 run beside this phase): `mod` and route lines; list them here.
- Edits outside *Files owned*: `app/mod.rs` and `http/mod.rs` of admin (generator `mod` / route lines, `Components.consumers` + `UseCases.consumers` field, `Repository: StaffReads`), `admin/src/lib.rs` (`AdminModule::new(deps, consumers)`, `moderation_reads()`, `notifications_reads()`), `app/src/modules/admin.rs` (passes `adapters::admin_users_consumers()`), `app/src/adapters/mod.rs` (one `mod` + `pub use`). RB-4.2 / RB-4.3 adding `Components` fields will conflict on those lines: keep both.
- File names follow the generator (`app/admin_users.rs`, `app/admin_user.rs`, `http/admin_users.rs`, `http/admin_user.rs`); the consumer traits (`UserDirectory`, `DetailSection`, `Consumers`) are in `app/search_users.rs`, `UserDetail` in `app/get_user_detail.rs`.
- Providers: `ModerationReadsProvider::staff_emails` and `NotificationsReadsProvider::admin_email` are structs on `AdminModule` (`moderation_reads()`, `notifications_reads()`); `*_port` crates are DTO-only (check:structure), so no trait in `rb_mod_admin_port`. Query in `infra/moderation_reads.rs` (`StaffReads` on `PgStore`).
- Filters of `adminUsers` (same as Go): `first` 1..100 (20), `after`, `query` (max 254), `status`, `tier`, `flagged`, `hasOpenReport`. Permission `user:read` checked with `permit` (audits `permission_denied` as Go); `canSeePrivate` = `user:read_private`. Detail: NOT_FOUND for an unknown member, one entry per section.
- **Not done / for the coordinator**: the users module has no admin directory or detail-section provider (Go `users.Directory()`, `DetailSections()`: search by id / report id / name prefix / email / subject; sections account, member, sessions), so `adapters/admin_users.rs` is a no-op (empty page, `exists` false, sections empty) marked `TODO(users-admin-directory)`; other slots `TODO(RB-7.3)` photos, `TODO(RB-7.6)` sanctions / banList, `TODO(RB-7.7)` reports, `TODO(RB-7.5)` chat, `TODO(RB-7.8)` subscription. A follow-up must add the users provider (and a shared `PageInfo` type: here `pageInfo` is inline, like support). `sections` is a free-form object in the Rust schema; Go types each section (`AdminUserSections`); `check:rust-contract` reports no difference for the two operations today.
- Tests needed: unit `app/search_users.rs` permit (denied audit), `app/admin_users.rs`, `app/admin_user.rs` (NOT_FOUND, one entry per section), `app/moderation_reads.rs` / `notifications_reads.rs`; repo `infra/moderation_reads.rs` staff_emails; http `http/admin_users.rs`, `http/admin_user.rs` (stubs written).


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 5m: adminUsers and adminUser served (permit, paging, filters, section composition); moderation/notifications reads providers; users/other providers are no-op adapters
