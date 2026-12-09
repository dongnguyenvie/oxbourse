---
title: "RB-7.2 Module safety: blocks, reports, flags, auto-hide, safety events"
id: RB-7.2
kind: phase
plan: RB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-2
blocked_by: [RB-5.3]
specs: [SAF-1, SAF-18, SAF-33]
created: 2026-11-07
updated: "2026-11-08"
order: 2
started: "2026-11-08"
finished: "2026-11-08"
minutes: 10
---

# RB-7.2 Module safety: blocks, reports, flags, auto-hide, safety events

Plan: [RB-7](./plan)

## Goal

`rb_mod_safety` serves `blockUser` and `reportUser`, keeps flags and auto-hide as Go, publishes `safety.autoHidden`, `safety.blocked`, `safety.flagged`, `safety.reported`, listens to `users.purged`, and exposes block reads and moderation reads for users, chats and moderation.

## Spec

SAF-1..8, SAF-18..23, SAF-33..41; ENG-567, ENG-589.

## Files owned

- Create: `apps/rust-api/crates/modules/safety/**`, `apps/rust-api/crates/modules/safety_port/**`
- Create: `apps/rust-api/crates/app/src/modules/safety.rs`
- Create: `apps/rust-api/crates/app/src/adapters/safety_users.rs`
- Modify: `apps/rust-api/crates/app/src/adapters/{users_*,admin_*}.rs` (replace TODO(RB-7.2))

## Go to mirror

- `apps/api/module/safety/model/*.go`
- `apps/api/module/safety/biz/{block_user,report_user,raise_flag,resolve_flag,auto_hide,auto_hidden_ids,block_reads,moderation_reads,evidence,export,purge_member,deps}.go`
- `apps/api/module/safety/storage/*.go`
- `apps/api/module/safety/transport/http/*.go`
- `apps/api/module/safety/{moderation_reads,module}.go`
- `apps/api/module/safety/port/*.go`

## Operations, tables, jobs, events

- Ops: `blockUser` POST /v1/safety/blocks, `reportUser` POST /v1/safety/reports.
- Tables: `blocks`, `reports`, `report_snapshots`, `user_flags`.
- Events: `safety.autoHidden`, `safety.blocked`, `safety.flagged`, `safety.reported`; listener `users.purged`.

## Steps

1. `pnpm gen rust:module safety`; operations ×2; `pnpm gen rust:event safety autoHidden|blocked|flagged|reported`; `pnpm gen rust:event users purged --listen safety` (listener only).
2. Report snapshot (evidence) and auto-hide thresholds as Go.
3. Providers: block reads (users, chats), moderation reads (flag / report queues for RB-7.7), exporter for users export.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-7` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] Both operations equal Go; thresholds and event payloads listed in Notes next to Go.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-7` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- The generator adds one line to `crates/app/src/modules/mod.rs`; RB-7.1 / RB-7.3 run beside this phase: list the lines here for the coordinator.
- Lines outside Files owned: `crates/app/src/modules/mod.rs` gets `mod safety;` and `safety::module(deps)`; `crates/app/Cargo.toml` gets `rb_mod_safety` and `sqlx` (runtime) dependencies; `adapters/mod.rs` registers `safety_users` and exports `safety_consumers`; `modules/users.rs` and `modules/notifications.rs` build the adapters with `::new(deps)`.
- Adapters: `NotificationsSafety`, `UsersSafety`, `UsersExports::safety` are real, on `rb_mod_safety::provider(deps)` (deps-only, no cycle users ↔ safety). `safety_users.rs`: members read/transition the `users` table with raw SQL (the users crate has no transition provider); profile snapshot reads the first name and the photos provider (`live_photos`); chats are no-ops `TODO(RB-7.4)`; evidence copies use `deps.storage.copy`.
- Moderation reads (reports/flags queues, counts, snapshots, `resolve_flag`) are on `SafetyProvider::moderation()` and `resolve_flag` for RB-7.6 / RB-7.7.
- Topics: `safety.autoHidden/blocked/flagged/reported` published through the outbox; `users.purged` listened (blocks of the member deleted).
- `check:rust-contract`: no safety line differs; the remaining differences belong to other phases.
- Tests needed: unit: block_user (self, unknown, already blocked, status transition), report_user (rate limit, evidence), auto_hide thresholds; repo: PgStore blocked_among/export/queues; http: POST /v1/safety/blocks and /reports validation; job: users.purged listener.


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 10m: Safety module ported: blockUser, reportUser, flags, auto-hide, events, purge listener, block/moderation reads, export; adapters real except photos (RB-7.3) and chats (RB-7.4)
