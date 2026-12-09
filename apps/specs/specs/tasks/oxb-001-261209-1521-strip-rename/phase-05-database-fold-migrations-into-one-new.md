---
title: "OXB-1.5 Database: fold migrations into one new baseline"
id: OXB-1.5
kind: phase
plan: OXB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-1-5
blocked_by: [OXB-1.3, OXB-1.4]
specs: [ENG-400]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-1.5 Database: fold migrations into one new baseline

Plan: [OXB-1](./plan)

## Goal

One baseline migration holds the kept tables only; check:migrations and check:user-data pass on an empty database (§3.7).

## Spec

ENG-400; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261209160000_baseline.sql`
- Modify: `apps/rust-api/crates/modules/users/src/domain/registry.rs` (drop rows of removed tables), `apps/rust-api/tools/check_migrations/check-migrations.mjs` (allow the one-time fold)
- Delete: `20261108100000_baseline.sql`, `20261109082622_users_directory_indexes.sql`

## Steps

1. Write one new baseline with the kept tables only; fold the users directory index migration into it.
2. Delete the two old migration files.
3. Drop the rows of removed tables from `registry.rs`.
4. Let `check:migrations` accept the one-time replacement of the published baseline (§3.7).

## Acceptance

- [ ] The baseline has no table of chats, photos, safety, moderation or subscriptions.
- [ ] `check:migrations` and `check:user-data` pass.

## Gates

- [ ] `pnpm gates:rust`

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: One 20261209160000 baseline with kept tables only (directory indexes folded in); registry.rs trimmed; check:migrations allows the one-time baseline replacement
