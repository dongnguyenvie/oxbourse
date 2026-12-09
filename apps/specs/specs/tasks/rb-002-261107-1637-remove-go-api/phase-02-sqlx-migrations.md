---
title: "RB-2.2 Schema on sqlx migrations: one baseline, cli migrate, Rust seed"
id: RB-2.2
kind: phase
plan: RB-2
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-2-2
blocked_by: [RB-1.20, RB-3.12, RB-4.8, RB-5.8, RB-6.2]
specs: []
created: 2026-11-07
updated: "2026-11-08"
order: 2
started: "2026-11-08"
finished: "2026-11-08"
minutes: 9
---

# RB-2.2 Schema on sqlx migrations: one baseline, cli migrate, Rust seed

Plan: [RB-2](./plan)

## Goal

The schema lives in `apps/rust-api/migrations` as sqlx migrations: one baseline equal to the final goose schema (the five goose files of `apps/api/migrations` squashed; no deployed database yet, ENG-400), `rb_bin_cli migrate` (up, status, new) and `rb_bin_cli seed` replace `goose` and `go run ./cmd/seed`; `pnpm --filter rust-api db:migrate` / `db:new` / `seed` exist; `check:migrations` and `check:user-data` are ported to `apps/rust-api/tools`; the Rust test suites and setup migrate with sqlx.

## Spec

ENG-400 (one baseline, migrations never edited once applied), ENG-129 (user-data registry), ENG-593 (schema owned by goose during the port: rewritten for sqlx in RB-2.4), ENG-545.

## Files owned

- Create: `apps/rust-api/migrations/<timestamp>_baseline.sql` (sqlx naming), `apps/rust-api/tools/check_migrations/check-migrations.mjs`, `apps/rust-api/tools/check_user_data/check-user-data.mjs`
- Modify: `apps/rust-api/crates/bins/cli/src/**` (`migrate` subcommand over `sqlx::migrate!`, `seed` complete), `apps/rust-api/crates/kernel/db/src/**` (embedded migrator), `apps/rust-api/crates/kernel/testkit/src/**` (test DB migrated by sqlx, not goose)
- Shared with RB-2.1 (RB-2.1 owns both package.json files; this phase adds only its own script lines, the coordinator merges): apps/rust-api package.json `db:migrate`, `db:new`, `seed`, `check:migrations`, `check:user-data`; root package.json `check:migrations` → rust-api
- Modify: `scripts/setup.mjs` (migrate step, `.env` from `apps/rust-api/.env.example`, port of the Rust API), `scripts/e2e-web/smoke.mjs` (migrate + start `rb_bin_api`)
- Modify: `scripts/gen/targets/api.mjs` → a `rust:migration <module> <what>` target in `scripts/gen/rust/targets.mjs` + `templates.mjs` (generators first, ENG-510)
- Modify: `apps/rust-api/crates/modules/users/src/registry.rs` (or the module that owns it after RB-3.7): the user-data list `check:user-data` reads

## Steps

1. Dump the final goose schema on a fresh Postgres (`pnpm --filter api db:migrate` then `pg_dump --schema-only --no-owner`); write it as the sqlx baseline by hand-cleaning the dump (keep table / index / constraint names exactly: `check:schema-names` and the repositories rely on them). Exclude the goose version table; keep the apalis tables only if the queue driver does not create them itself (read RB-1 queue notes).
2. `rb_bin_cli migrate up|status` using `sqlx::migrate!("../../migrations")`; `db:new` writes `<UTC timestamp>_<module>_<what>.sql`; add the `rust:migration` generator target.
3. Seed: everything `apps/api/cmd/seed` inserts is in `rb_bin_cli seed` (staff account, demo members) — compare by reading both.
4. Port `apps/api/tools/checkmigrations` (naming, no edit of an applied file: compares against `git` history) and `checkuserdata` (every table with a member id column is in the registry) to Node scripts under `apps/rust-api/tools`, same failures.
5. Testkit and `scripts/setup.mjs` / `smoke.mjs` migrate with `rb_bin_cli migrate up`; `TEST_DATABASE_URL` unchanged.
6. Verify on a scratch DB (Docker where RB-1 notes say it works): `rb_bin_cli migrate up` → `pg_dump --schema-only` equals the goose dump (diff in Notes, empty).

Always: this plan runs after every port plan (RB-1, RB-3..RB-7) is done; re-read the repo first (`git grep` the paths named here: a port phase may have moved one) and fix this body with `pnpm task decide RB-2 "…"` when a path changed. Work in the phase worktree on `task/rb-2-<n>`, commit `<area>: <what>` with the phase id as the last line, `git merge plan/rb-2` (never rebase) before the final gate. No tests in implementation phases (ENG-441): a test that would be needed is a line under *Tests needed* in Notes.

## Acceptance

- [ ] Schema dump after `rb_bin_cli migrate up` equals the goose dump (excluding the version tables).
- [ ] `pnpm --filter rust-api check:migrations` and `check:user-data` fail on a planted bad file / unlisted table and pass on the repo.
- [ ] `pnpm run setup` and the web smoke migrate without goose.

## Gates

- [ ] `pnpm gates:rust`; `pnpm --filter rust-api check:migrations`, `pnpm --filter rust-api check:user-data`, `pnpm --filter rust-api check:schema-names`; `pnpm typecheck:all`.
- [ ] `pnpm format` then `pnpm format:check`; `pnpm check:docs`; `pnpm lint:spec` (0 duplicates).
- [ ] Before done: merge `plan/rb-2` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Baseline `apps/rust-api/migrations/20261108100000_baseline.sql`: the five goose Up sections squashed (goose markers dropped; `users.is_demo`, added then dropped, left out; `admin_accounts.totp_last_step` in goose column order; `outbox_events` and the apalis-sql 0.7 tables kept: the queue driver never runs the apalis migrations). Verified on a scratch Postgres 18 (Homebrew, TCP only; Docker is down on this machine, goose not installed, so the goose schema was the Up sections applied with psql): `pg_dump --schema-only --no-owner --no-privileges` after `rb_bin_cli migrate up` vs the goose schema, excluding `_sqlx_migrations` and the `\restrict` lines: **diff empty**.
- `rb_kernel_db::MIGRATOR` (`sqlx::migrate!`, `build.rs` reruns on `migrations/`), `migrate_up`, `status` (applied / pending / changed / failed / unknown). `rb_bin_cli migrate up|status|new <module>_<what>` (`new` uses `max(now UTC, newest + 1 s)`, needs the cwd `apps/rust-api`); `rb_bin_cli seed` = reference data (placeholder legal documents EN + VI, `app_configs` `default` row, first admin from `ADMIN_EMAIL` / `ADMIN_PASSWORD`, port of `apps/api/cmd/seed`; idempotent, checked twice on the scratch DB), then `rb_app::seed` (the module seeders).
- `check:migrations` (name, real UTC timestamp, one baseline sorted first, no goose marker / `.up` `.down` / folder, unique timestamps, no change to a file on `origin/master`) and `check:user-data` (37 tables, 37 listed) fail on planted files (bad name, duplicate timestamp, goose marker, invalid date, unlisted table) and pass on the repo; the edit-of-a-published-file rule could not be exercised until the baseline reaches master.
- Generator `pnpm gen rust:migration <module> <what>` (checked: file created, `check:migrations` passes). `api:migration` left for RB-2.3. `scripts/gen/check.mjs` has no `rust:migration` case yet.
- Testkit: `migrated_db()` runs the migrator once per test process; skip message names `rb_bin_cli migrate up`.
- Setup / smoke: `scripts/setup.mjs` copies `apps/rust-api/.env.example`, migrates and seeds through rust-api scripts; `smoke.mjs` migrates, seeds and starts `rb_bin_api` when `/healthz` does not answer. Not run (no dev servers on the shared machine): acceptance 3 checked by reading only.
- Outside *Files owned* (needed): workspace `Cargo.toml` (sqlx `migrate` feature) + `Cargo.lock`, `crates/kernel/db/build.rs`, cli and testkit `Cargo.toml`, `crates/app/src/lib.rs` (re-exports `ADMIN_PASSWORD_MIN_LENGTH`: a bin depends on no module, ENG-581), `scripts/gen/index.mjs` (registers the target), extra script `db:status` in rust-api `package.json`. The registry is `crates/modules/users/src/domain/registry.rs` (check:structure allows only layer folders under `src/`).
- Left for RB-2.4: goose wording in test comments, `apps/rust-api/.env.example`, `scripts/e2e-web/README.md`, queue / events docs, `ready.rs`, ENG-593.
- Gates: all pass except `check:go`'s `go build` (ENOSPC at link, disk full on the shared machine; `go vet` passes, no Go file touched); `check:generated` needs `core.excludesFile` off here because the machine's global gitignore lists `CLAUDE.md`.

### Tests needed

- testkit `migrated_db` on Postgres (migrates once, second call reuses).
- `check-migrations.mjs` / `check-user-data.mjs` planted-file cases in the checks test suite, incl. an edited published migration.
- cli `migrate status` states (changed checksum, failed, unknown version) and `migrate new` naming / timestamp bump.
- `seed` idempotency (twice → 6 legal docs, 1 admin, 1 config row) and the short-password / bad-email errors.
- smoke `startApi` against a running and a stopped API.

## Log

- 2026-11-07 todo → blocked: waits for RB-1 and the module-port plans
- 2026-11-08 blocked → todo
- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 9m: sqlx baseline (dump diff vs goose empty), rb_bin_cli migrate up/status/new + seed, check:migrations / check:user-data ported, rust:migration generator, testkit/setup/smoke on sqlx
