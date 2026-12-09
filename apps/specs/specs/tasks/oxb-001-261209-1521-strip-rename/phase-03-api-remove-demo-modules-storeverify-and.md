---
title: "OXB-1.3 API: remove demo modules, storeverify and imageproc, rebind ports to no-ops"
id: OXB-1.3
kind: phase
plan: OXB-1
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-1-3
blocked_by: [OXB-1.1]
specs: [EXC-4]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-1.3 API: remove demo modules, storeverify and imageproc, rebind ports to no-ops

Plan: [OXB-1](./plan)

## Goal

The Rust workspace builds without chats, photos, safety, moderation, subscriptions and their infra crates; kept modules bind removed ports to no-op adapters (§3.6).

## Spec

EXC-4; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Delete: `apps/rust-api/crates/modules/{chats,photos,safety,moderation,subscriptions}{,_port}/`,
  `apps/rust-api/crates/infra/{imageproc,storeverify}/`, `crates/app/tests/demo_*.rs`, the adapters
  and registrations of the removed modules in `crates/app/src`
- Create: `apps/rust-api/crates/app/src/adapters/noop.rs`
- Modify: `apps/rust-api/Cargo.toml`, `.env.example`, `crates/app/**`, `crates/kernel/{config,platform}`,
  `crates/modules/{notifications,realtime}` (listeners of removed topics)

## Steps

1. Delete the crates; drop their workspace members and deps (and `webp`, `libheif-rs`, `image`).
2. `crates/app`: drop the module registrations, adapters and metric / detail sources of removed
   modules; bind the kept consumers' ports (auth ban list and appeals, users blocks / photos /
   exports / admin index, notifications blocks / chats) to `adapters/noop.rs`.
3. Drop `Deps.images`, the `Stores` config group and its `APP_STORE_*` / `GOOGLE_PLAY_*` env.
4. Drop `notifications` `chats.messageSent` and `realtime` `moderation.actionTaken` listeners.

## Acceptance

- [x] The workspace builds without the removed crates; kept ports answer as empty / no-op.

## Gates

- [x] `pnpm gates:rust`

## Notes

- Left for later phases: `users` registry rows, `kernel/core` enums / codes and `packages/core` of the
  removed modules (with the baseline in OXB-1.5, `check:enums` / `check:user-data`), the removed
  tables (OXB-1.5), spec and doc citations (OXB-1.7). The ports kept in `users` / `notifications` /
  `auth` (Blocks, Photos, Chats, export slots, ban list) can be trimmed when their callers go.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: demo modules, storeverify, imageproc removed; kept ports on adapters/noop.rs; gates:rust green
