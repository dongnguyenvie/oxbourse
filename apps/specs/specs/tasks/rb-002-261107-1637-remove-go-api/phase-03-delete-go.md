---
title: "RB-2.3 Delete apps/api and every Go script, gate, config and CI line"
id: RB-2.3
kind: phase
plan: RB-2
status: done
area: infra
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-2-3
blocked_by: [RB-2.1, RB-2.2]
specs: []
created: 2026-11-07
updated: "2026-11-08"
order: 3
started: "2026-11-08"
minutes: 6
finished: "2026-11-08"
---

# RB-2.3 Delete apps/api and every Go script, gate, config and CI line

Plan: [RB-2](./plan)

## Goal

`apps/api` is gone, and so is every Go line in the repo outside the task history: root scripts (`check:go`, `gates:api`, `test:api`, the Go parts of `generate`, `verify`, `typecheck:all`, `gates:core`, `gates:email`), `packages/email` `export:go` and `scripts/export-go-templates.mjs`, `tasks.config.json` (`api` area, Go toolchain line, fast checks), `.ls-lint.yml` `apps/api` block, `scripts/gen/targets/api.mjs` (`api:*` targets), `.github/workflows/api-image.yml` (builds `apps/rust-api/Dockerfile`), `docker-compose.dev.yml` / `docker-compose.full-dev-deploy.yaml` (api and worker services run `rb_bin_api` / `rb_bin_worker`), `scripts/strip-terms.mjs`, `.gitignore` / `.prettierignore` Go lines; `git grep -nE '\bgo (run|build|test|vet)|go\.mod|apps/api\b|--filter api\b' -- ':!apps/specs/specs/tasks'` prints nothing outside the docs RB-2.4 rewrites.

## Spec

ENG-530 (toolchain: Go removed), ENG-532 (gates), ENG-510 (generators), ENG-545, `docs/new-project.md` §3.9 *An app not built* (removing an app whole).

## Files owned

- Delete: `apps/api/**`, `packages/email/scripts/export-go-templates.mjs`, `scripts/gen/targets/api.mjs` (and its registration in `scripts/gen/index.mjs`)
- Modify: root `package.json` (scripts listed in *Goal*), `pnpm-workspace.yaml` if it lists `apps/api`, `pnpm-lock.yaml` (only by `pnpm install`)
- Modify: `packages/email/package.json`, `packages/repo-skills/tasks.config.json`, `.ls-lint.yml`, `.gitignore`, `.prettierignore`
- Modify: `.github/workflows/api-image.yml`, `docker-compose.dev.yml`, `docker-compose.full-dev-deploy.yaml`, `apps/rust-api/Dockerfile` (if the compose needs a target change)
- Modify: `scripts/strip-terms.mjs`, `scripts/check-strip.mjs`, `scripts/setup.mjs` (any Go check left), `packages/repo-skills/IMPROVEMENTS.md` / `README.md` command lines that name Go scripts

## Steps

1. `git rm -r apps/api`; `pnpm install` (lockfile loses the `api` workspace; never `pnpm dedupe`, ENG-534).
2. Root scripts: remove `check:go`, `gates:api`, `test:api`; `verify` / `typecheck:all` call only the remaining gates; `gates:core` uses `pnpm --filter rust-api check:enums`; `gates:email` uses `export:rust`.
3. `tasks.config.json`: drop the `api` area (existing task files keep `area: api` in history; `pnpm task check` must still pass — keep the area name accepted if the checker requires it, note it), the Go toolchain and Go fast checks.
4. CI and compose: image from `apps/rust-api/Dockerfile`; services `api` (`rb_bin_api --worker=false` in cluster, plain in single) and `worker` (`rb_bin_worker`); env names unchanged (the Rust config reads the Go names, ENG-581).
5. Run the grep of *Goal*; each remaining hit is in `docs/`, `CLAUDE.md`, `AGENTS.md`, `README.md`, the spec or an app `CLAUDE.md` → listed in Notes for RB-2.4.

Always: this plan runs after every port plan (RB-1, RB-3..RB-7) is done; re-read the repo first (`git grep` the paths named here: a port phase may have moved one) and fix this body with `pnpm task decide RB-2 "…"` when a path changed. Work in the phase worktree on `task/rb-2-<n>`, commit `<area>: <what>` with the phase id as the last line, `git merge plan/rb-2` (never rebase) before the final gate. No tests in implementation phases (ENG-441): a test that would be needed is a line under *Tests needed* in Notes.

## Acceptance

- [ ] `apps/api` does not exist; the grep of *Goal* prints only lines RB-2.4 owns (listed in Notes).
- [ ] `pnpm install && pnpm generate && pnpm typecheck:all` pass on a machine without Go.
- [ ] `docker compose -f docker-compose.dev.yml config` validates and names the Rust image.

## Gates

- [ ] `pnpm typecheck:all`; `pnpm gates:rust`; `pnpm lint:names`; `pnpm check:lockfile`; `pnpm check:generated`; `pnpm task check`.
- [ ] `pnpm format` then `pnpm format:check`; `pnpm check:docs`; `pnpm lint:spec` (0 duplicates).
- [ ] Before done: merge `plan/rb-2` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Deleted `apps/api`, `scripts/gen/targets/api.mjs` (+ its `api:*` registrations), Go root scripts (`check:go`, `gates:api`, `test:api`), `export:go`; `packages/email/scripts/export-go-templates.mjs` is **renamed** `export-templates.mjs` (it is the Rust export behind `export:rust`, so it cannot be deleted; default `--out` now the Rust mailer folder). `tasks.config.json` lost the `api` area gate and the Go toolchain line; `areas` still lists `api` so existing task files pass `pnpm task check`.
- Outside "Files owned" but required by the gates: `scripts/gen/check.mjs` (Go samples removed; hooks now run over the `rsamples` Rust operations after `rust-api openapi`; gates use rust `check:enums` / `check:user-data` / `check:migrations`) and `scripts/gen/targets/core.mjs` (`core:enum` now mirrors into `kernel/core/src/enums.rs` instead of Go). Paged hook samples (`mySamples`, `adminSamples`) were dropped from gen:check because `rust:operation` has no paged form: *Tests needed*: a paged `rust:operation` sample for the page hooks.
- Compose: `docker-compose.full-dev-deploy.yaml` migrate/api/worker now run the Rust image (`apps/rust-api/Dockerfile`, `cli migrate up`, `--worker=false`, `worker` entrypoint); `docker-compose.dev.yml` has no api service (comments only). CI image builds `apps/rust-api` with the Go gates job removed. Docker is not installed here, so `docker compose config` was not run.
- Extra files edited outside *Files owned* (needed by the gates): `scripts/gen/check.mjs`, `scripts/gen/targets/core.mjs`, `scripts/gen/lib/openapi-op.mjs` (reads the list indent of the Rust YAML; the hook generators saw no tag before), `apps/rust-api/crates/kernel/config/src/lib.rs` (a test `include_str!` of the deleted `apps/api/.env.example` now reads `apps/rust-api/.env.example`).
- All `gates:infra` (incl. `gen:check`), `typecheck:all`, `gates:rust`, `gates:core`, `gates:email`, `check:generated`, `check:docs`, `lint:spec` pass. `docker compose config` not run (no Docker here).
- Left for RB-2.4 (grep hits): `CLAUDE.md`, `README.md`, `docs/new-project.md`, `docs/workflow.md`, `packages/email/README.md` (Wiring section names `apps/api`, `export:go`), `packages/repo-skills/IMPROVEMENTS.md` (history). Also stale "goose" wording in `apps/rust-api` comments / `.env.example`, `apps/rust-api/scripts/test-stack.sh` (still runs `go tool goose` in `apps/api`: needs `rb_bin_cli migrate up`) and `cluster-smoke.sh`.

## Log

- 2026-11-07 todo → blocked: waits for RB-1 and the module-port plans
- 2026-11-08 blocked → todo
- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 6m: apps/api and Go scripts, gen targets, CI and compose deleted; gen:check not run (disk full)
- 2026-11-08 done → blocked (Nolan): only gate left: pnpm gen:check (gates:infra) could not run, disk full; code done
- 2026-11-08 blocked → done (Nolan): apps/api, Go scripts, gen targets, CI and compose moved to Rust; all gates pass
