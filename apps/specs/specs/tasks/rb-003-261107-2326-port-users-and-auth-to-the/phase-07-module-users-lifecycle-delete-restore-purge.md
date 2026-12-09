---
title: "RB-3.7 Module users lifecycle: delete, restore, purge jobs and users events"
id: RB-3.7
kind: phase
plan: RB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-7
blocked_by: [RB-3.3]
specs: [ACC-60, ACC-61, ENG-129]
created: 2026-11-07
updated: "2026-11-08"
order: 7
started: "2026-11-08"
finished: "2026-11-08"
minutes: 10
---

# RB-3.7 Module users lifecycle: delete, restore, purge jobs and users events

Plan: [RB-3](./plan)

## Goal

`deleteAccount` and `restoreAccount` are served; jobs `users.purge-account`, `users.purge-sweep` (hourly), `users.revoke-apple-grant` run with the Go payloads and retries; `users.deleted`, `users.restored`, `users.purged` are published in the use case transaction, so later modules only add listeners.

## Spec

ACC-60..64, ACC-61 (tombstone), ACC-45..48 (restore), ENG-129 (user data registry), ENG-588, ENG-589.

## Files owned

- Create: `apps/rust-api/crates/modules/users/src/app/{accounts,delete_account,restore_account,purge_account,purge_sweep,revoke_apple_grant}.rs`
- Create: `apps/rust-api/crates/modules/users/src/http/{delete_account,restore_account}.rs`
- Create: `apps/rust-api/crates/app/src/adapters/users_auth.rs` (revoke all sessions, restore token, Apple revoke; RB-3.6 extends it)
- Modify: `apps/rust-api/crates/modules/users/src/{lib.rs,domain/jobs.rs,domain/events.rs}` (job registration, names, topics)
- Modify: `apps/rust-api/crates/modules/users_port/src/events.rs` (topics + payloads)

## Go to mirror

- `apps/api/module/users/biz/{delete_account,restore_account,purge_account,purge_sweep,purge_schedule,revoke_apple_grant}.go`
- `apps/api/module/users/transport/http/{delete_account,restore_account}.go`
- `apps/api/module/users/model/events.go`
- `apps/api/module/users/registry.go`
- `apps/api/module/users/module.go` (job registration, retries, schedules)

## Operations, tables, jobs, events

- Ops: `deleteAccount` POST /v1/me/deletion, `restoreAccount` POST /v1/account-restores.
- Jobs: `users.purge-account` (retry as Go), `users.purge-sweep` (cron `0 * * * *`, schedule id as Go), `users.revoke-apple-grant` (retry as Go).
- Events: `users.deleted`, `users.restored`, `users.purged` (Go payload fields).
- Tables: `users` (status, deletion dates, tombstone), `identities`, `sessions`, `consents`, `data_exports` (purged by users per the registry).

## Steps

1. `pnpm gen rust:operation users deleteAccount post /v1/me/deletion` and `restoreAccount`; `pnpm gen rust:job users purge-account`, `purge-sweep --cron "0 * * * *"`, `revoke-apple-grant`; `pnpm gen rust:event users deleted|restored|purged`.
2. Purge: the users-owned rows of the registry, tombstone of ACC-61, then `users.purged` (other modules purge their rows on that event; their listeners come with their port phases).
3. Delete revokes every session through the auth provider and schedules the purge as Go; restore redeems the restore token.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] Job names, payload JSON and cron equal Go (Notes list them side by side); the two operations equal Go in `check:rust-contract`.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

Jobs, Go and Rust side by side (lane `users`):

| Job | Payload JSON (Go = Rust) | Retries | Cron |
|---|---|---|---|
| `users.purge-account` | `{"userId":"<id>"}`; job id `purge:<userId>:<purgeAt unixMilli>` (a restore cancels it) | 10 attempts, 1 min backoff | none (delayed to `purgeAt`) |
| `users.purge-sweep` | none (`null`) | queue default | `0 * * * *`, schedule id `users.purge-sweep` |
| `users.revoke-apple-grant` | `{"refreshTokenEnc":"<enc>","clientId":"<id>"}` | 10 attempts, 1 min backoff | none |

Events (published in the use-case transaction, ENG-589): `users.deleted`, `users.restored`, `users.purged`, payload `{"userId":"<id>"}`.

Edits outside Files owned: `crates/app/src/adapters/users_auth.rs` (`UsersAuth` also implements `Accounts`), `crates/app/src/modules/users.rs` (`accounts` consumer), `rb_mod_users` re-exports `AuthPayload`, `ClientMeta`, `DeviceInput` from `rb_mod_auth_port` (check:structure refuses an app to port edge).

TODO(RB-3.5) left in `users_auth.rs`: `apple_grant_of`, `revoke_apple_grant` (no Apple grant store or client yet) and `purge_member` (the auth module has no purge call: identities, sessions and consents rows stay after a purge until it gets one). `UsersAuth::accounts()` builds an `AuthModule` lazily on first use (breaks the auth to users to auth cycle); it binds the member validator a second time, which logs a warning and keeps the first. An `accounts_provider(deps, consumers)` helper in `rb_mod_auth`, like `consent_provider`, removes that build.

Schema names: `restoreAccount` responds with `RestoredSession` / `RestoredUser` (same JSON as Go `AuthPayload` / `AuthUser`) because `check:schema-names` forbids the auth module's names a second time; a shared schema in a port needs `utoipa` there.

Tests needed (all `#[ignore]` stubs next to the code):

- job, `app/purge_account.rs`: tombstone, `data_exports` dropped, `users.purged` in one transaction; no-op when restored or purged; reschedule when early.
- unit, `app/purge_account.rs`: `schedule_purge` payload and id.
- job, `app/purge_sweep.rs`: re-enqueues deleted accounts overdue by more than an hour, oldest first, 500 at most.
- job, `app/revoke_apple_grant.rs`: calls the provider, retries on error.
- integration, `app/delete_account.rs`: marks DELETED, keeps the prior status, publishes `users.deleted`, ends sessions, schedules the purge, NOT_FOUND when missing.
- integration, `app/restore_account.rs`: ACTIVE or ONBOARDING, keeps SUSPENDED (`ACCOUNT_SUSPENDED` with `until`), refuses BANNED, `RESTORE_UNAVAILABLE` for a used token or a purged account; rate limit 10 per 10 minutes.
- http, `http/delete_account.rs` and `http/restore_account.rs`: contract, 401, 422, 429 with `Retry-After`.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 10m: deleteAccount and restoreAccount, jobs users.purge-account/purge-sweep/revoke-apple-grant and events users.deleted/restored/purged; Apple grant and purge_member are TODO(RB-3.5) no-ops
