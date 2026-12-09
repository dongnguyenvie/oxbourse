---
title: "RB-3.2 Module users core: account, onboarding, locale, directory, AuthMember provider"
id: RB-3.2
kind: phase
plan: RB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-2
blocked_by: [RB-3.1]
specs: [ACC-100, ACC-180, ACC-190]
created: 2026-11-07
updated: "2026-11-07"
order: 2
started: "2026-11-07"
finished: "2026-11-07"
minutes: 9
---

# RB-3.2 Module users core: account, onboarding, locale, directory, AuthMember provider

Plan: [RB-3](./plan)

## Goal

`rb_mod_users` and `rb_mod_users_port` exist (generator), serve `me`, `updateOnboarding`, `completeOnboarding`, `updateLocale`, `members`, `member` behind `MemberAuth`, publish `users.onboarded`, and expose the `AuthMember` provider (find, create, set name, touch last active) auth will adapt.

## Spec

ACC-20 (member status), ACC-100..108 (users API), ACC-180..183 (onboarding), ACC-190..195 (directory), APP-1..7 (locale); ENG-582, ENG-583, ENG-586, ENG-589.

## Files owned

- Create: `apps/rust-api/crates/modules/users/**`, `apps/rust-api/crates/modules/users_port/**` (`pnpm gen rust:module users`; the port crate is created by the first `pnpm gen rust:event users …`)
- Create: `apps/rust-api/crates/app/src/modules/users.rs` (generator)

## Go to mirror

- `apps/api/module/users/model/*` (entities, constants, errors, events)
- `apps/api/module/users/biz/{my_account,update_onboarding,complete_onboarding,update_locale,member_directory,members,first_name,auth_reads}.go`
- `apps/api/module/users/storage/{users,store,auth_reads}.go`
- `apps/api/module/users/transport/http/{me,update_onboarding,complete_onboarding,update_locale,member_directory,member,schemas,routes}.go`
- `apps/api/module/users/port/{port,auth_reads,events}.go`

## Operations, tables, jobs, events

- Ops: `me` GET /v1/me, `updateOnboarding` PATCH /v1/me, `completeOnboarding` POST /v1/me/onboarding/complete, `updateLocale` PUT /v1/me/locale, `members` GET /v1/members, `member` GET /v1/members/{memberId}.
- Tables: `users` (read / write).
- Events: `users.onboarded` (topic + payload in `users_port`, `pnpm gen rust:event users onboarded`).
- Consumer traits (no-op until ported): photos first photo URLs `TODO(RB-7.3)`, safety blocked ids `TODO(RB-7.2)`, auth consent check `TODO(RB-3.3)`.

## Steps

1. `pnpm gen rust:module users`; then `pnpm gen rust:operation users <op> <method> <path relative to /v1>` for the six operations (e.g. `pnpm gen rust:operation users me get /me`); `pnpm gen rust:event users onboarded` creates `users_port`.
2. Domain: the `users` row entity (every column the Go storage reads), member status, constants and errors over the shared codes; the Go `first_name` rules.
3. Repository on `users` in `infra/` (runtime `sqlx::query_as`, `Conn`); directory paging `{ data, pageInfo }` on `first` / `after` like Go (cursor encoding identical).
4. Use cases one per file; `completeOnboarding` publishes `users.onboarded` in its transaction (`pnpm gen rust:event users onboarded`).
5. `users_port`: `AuthMember` DTO and the onboarded topic / payload; `app/auth_members.rs`: the provider struct (`AuthMembersProvider`) RB-3.3 adapts.
6. Handlers with `MemberAuth`, schemas with the Go names (`#[schema(as = …)]`), problem codes as Go.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The six operations appear in `pnpm --filter rust-api openapi` equal to Go (`pnpm check:rust-contract`).

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

Shipped: `rb_mod_users` and `rb_mod_users_port`; the six operations equal to Go (`pnpm check:rust-contract`: 10 operations match); `users.onboarded` (payload `{userId}`) published inside the `completeOnboarding` transaction; `AuthMembersProvider` (find, create, set_name, touch_last_active) from `UsersModule::auth_members()` for RB-3.3 to adapt.

Decisions:
- Go puts `MemberAuth` then `ConsentGuard` on all six operations; the `ConsentedMember` extractor (`http/schemas.rs`) does the same in that order.
- The directory cursor is the Go JSON (`{"At","ID"}`), so either API reads the other's cursors.
- huma validations done by hand with a 422 `VALIDATION_FAILED`: `firstName` max 100, `first` 1..50, `query` max 100.
- `completeOnboarding` drives `db.begin()` / commit itself: `in_tx` cannot borrow `self` in its closure.
- The consent trait is `ConsentCheck` in `app/ports.rs`; RB-3.7 creates the `accounts.rs` one.

New dependencies (exact pins, workspace): `regex 1.13.1` (the Unicode first-name patterns), `unicode-normalization 0.1.26` (NFC / NFKC / NFD for the first-name and social-handle rules). Both were already in `Cargo.lock`.

Outside *Files owned* (additive): `crates/app/src/adapters/{users_auth,users_photos,users_safety}.rs` and their `mod` lines in `adapters/mod.rs`; `async-trait` in `crates/app/Cargo.toml`. Consumer traits are no-ops: photos `TODO(RB-7.3)`, safety blocked ids `TODO(RB-7.2)`, auth consent `TODO(RB-3.3)` (returns true).

Tests needed (stubs are `#[ignore]` next to the code):
- unit `domain/first_name.rs`: Unicode, length, social-handle cases.
- unit `app/members.rs`, `app/member.rs`, `app/consent.rs`: paging newest first, malformed cursor, blocked members dropped, `CONSENT_REQUIRED`.
- repo `infra/store.rs`: `list_directory` filters and keyset; `create_auth_member` conflict; `touch_last_active` once per window.
- integration `app/publish_onboarded.rs`: one outbox row that rolls back with the transaction.
- http, one per operation in `http/*.rs`: contract and problem codes (401, 403 `CONSENT_REQUIRED`, 404, 422).


## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 9m: users module: six operations equal to Go, users.onboarded, AuthMembersProvider; consumer traits no-op
