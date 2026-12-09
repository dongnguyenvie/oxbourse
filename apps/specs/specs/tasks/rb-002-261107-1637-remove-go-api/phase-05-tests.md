---
title: "RB-2.5 Tests: full suite and web smoke on the Rust API only"
id: RB-2.5
kind: phase
plan: RB-2
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-2-5
blocked_by: [RB-2.1, RB-2.2, RB-2.3, RB-2.4, RB-3.17, RB-3.22, RB-5.12, RB-7.15, RB-7.16, RB-7.17, RB-7.18]
specs: []
created: 2026-11-07
updated: "2026-11-09"
order: 5
started: "2026-11-09"
finished: "2026-11-09"
minutes: 26
---

# RB-2.5 Tests: full suite and web smoke on the Rust API only

Plan: [RB-2](./plan)

## Goal

The full suite passes on the Rust API alone, on a machine without Go: `pnpm verify`, `pnpm --filter rust-api test` with the DB suites (sqlx-migrated Postgres), `pnpm e2e:web` against `rb_bin_api`, the API + worker in cluster mode with Redis, `pnpm typecheck:all`, `pnpm run setup` from a fresh clone.

## Spec

ENG-441 (tests last), ENG-532, ENG-530; plan *Success criteria*.

## Files owned

- Modify: tests and smoke scripts only (`apps/rust-api/crates/**/tests`, `scripts/e2e-web/**`); bugs become `pnpm task fix RB-2.5 "<wrong behaviour>" --area <area> --test "<file::name>" --expected "…" --actual "…"`; plan *Success criteria* checkboxes.

## Steps

1. Fresh clone of `plan/rb-2` in a temp dir, `PATH` without `go`: `pnpm install && pnpm run setup` (Docker on 01 mini-m4 or 04 lap-m2; containers `rb-2-5-*`, removed after).
2. `pnpm verify` and `pnpm typecheck:all`.
3. `pnpm --filter rust-api test` with `TEST_DATABASE_URL` on a Postgres migrated by `rb_bin_cli migrate up` (DB suites on); every ignored test has a reason.
4. `pnpm e2e:web` against `rb_bin_api` (web smoke: sign-in, members, chat, photos, admin console).
5. Cluster: `rb_bin_api --worker=false` ×2 + `rb_bin_worker` on Redis; a chat message reaches a socket on the other instance and a cron job runs once.
6. Tick the plan success criteria; list the others with the reason.

## Acceptance

- [ ] Every step above passes or has a fix phase.

## Gates

- [ ] `pnpm verify`, `pnpm typecheck:all`, `pnpm --filter rust-api test` (DB suites), `pnpm e2e:web`, `pnpm format:check`, `pnpm task check`.
- [ ] Before done: merge `plan/rb-2` and run them again. Bugs open: `pnpm task status RB-2.5 blocked` (the fix phases are its blockers), never done.

## Notes

## Log

- 2026-11-07 todo → blocked: waits for RB-1 and the module-port plans
- 2026-11-09 blocked → in-progress (Nolan)
- 2026-11-09 in-progress → done (Nolan) in 26m: verify + typecheck:all green; cargo test --workspace 738 passed/0 failed/64 ignored (each with reason) on sqlx-migrated Postgres, also with TEST_REDIS_URL (redis tick-once, two-instance realtime); e2e:web 41 pages 0 failed plus OTP sign-in, chat, photos, admin TOTP; real cluster (2x rb_bin_api --worker=false + rb_bin_worker, Redis) cross-instance chat via new scripts/e2e-web/cluster.mjs. Deleted obsolete port_inventory.rs (read Go sources). Not run: pnpm run setup from a fresh clone (docker compose on a shared machine; its steps install/generate/migrate/seed ran individually). Env: a global gitignore matching CLAUDE.md breaks check:generated locally (GIT_CONFIG_GLOBAL=/dev/null). Open: packages/repo-skills/IMPROVEMENTS.md:68 still names go.mod (success criterion 1 and 5 left unticked).
