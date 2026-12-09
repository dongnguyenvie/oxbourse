---
title: "RB-1.3 Workspace skeleton: crates, lints, pinned deps, gates"
id: RB-1.3
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-3
blocked_by: [RB-1.1]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 3
started: "2026-11-07"
finished: "2026-11-07"
minutes: 0
---

# RB-1.3 Workspace skeleton: crates, lints, pinned deps, gates

Plan: [RB-1](./plan)

## Goal

`apps/rust-api` is a Cargo workspace whose every crate of the plan layout exists as a compiling stub, with workspace lints, every library of the plan pinned once, pnpm scripts, root gates, ls-lint rules and a Dockerfile, so later phases only fill their own crate.

## Spec

Plan *Design* (layout, libraries, gates).

## Files owned

- Create: `apps/rust-api/{Cargo.toml,Cargo.lock,rust-toolchain.toml,package.json,README.md,.gitignore,.env.example,Dockerfile}`; stub crates (`Cargo.toml` + `src/lib.rs` or `src/main.rs` with a module doc comment): `apps/rust-api/crates/bins/{api,worker,cli}`, `apps/rust-api/crates/kernel/{core,config,db,http,platform,testkit}`, `apps/rust-api/crates/infra/{cache,pubsub,ratelimit,queue,events,mailer,sms,push,storage,imageproc,security,audit,observability,realtime}`, `apps/rust-api/crates/app`, `apps/rust-api/crates/modules/appconfig`.
- Modify: root `package.json` (`check:rust`, `gates:rust`, `check:rust` inside `typecheck:all`), `.ls-lint.yml` (`apps/rust-api`: dirs and `.rs` snake_case), `pnpm-lock.yaml` (importer only), `.prettierignore` / `.dockerignore` / `.gitignore` (`target/`).

## Steps

1. Install Rust stable with rustup if missing (user-level only).
2. Workspace `members = ["crates/*/*", "crates/app"]` (globs, so later crates need no root edit). Crate names `rb-<folder>` with `_` (e.g. `rb_kernel_core`, `rb_infra_queue`, `rb_mod_appconfig`); write the naming in Notes for the spec.
3. `[workspace.lints]`: `unsafe_code = "forbid"`, clippy `all` warn (denied by the gate), `unwrap_used` / `expect_used` warn outside tests; every crate `[lints] workspace = true`.
4. `[workspace.dependencies]`: every library of the plan table at the latest release widely used in production, exact `=x.y.z` (apalis 0.7 line, not 1.0 rc); `default-features = false` where it matters; features listed. Stubs use only what they need yet (none is fine).
5. `package.json` scripts: `dev` (`cargo run -p rb_bin_api`), `format`, `format:check`, `lint`, `typecheck`, `openapi` (`cargo run -q -p rb_bin_cli -- openapi > openapi.yaml`, wired once RB-1.7 exists: until then a script that prints a TODO and exits 0 is not allowed; leave `openapi` out and note it), `test`.
6. Dockerfile: multi-stage (rust slim builder with cargo-chef or a deps layer → distroless cc), builds `api`, `worker`, `cli`.
7. Gates.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-3` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] `pnpm check:rust` green on the stub workspace; every crate of the layout exists.

## Gates

- [ ] `pnpm gates:rust`, `pnpm check:lockfile`, `pnpm format:check`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.3 blocked`, never done.

## Notes

- Crate naming (for the spec): folder `crates/<group>/<name>` becomes `rb_<group>_<name>` with `bins` singular (`rb_bin_api`, `rb_kernel_core`, `rb_infra_queue`, `rb_mod_appconfig`); `crates/app` is `rb_app`.
- Members are `crates/{bins,kernel,infra,modules}/*` plus `crates/app` (the glob `crates/*/*` also matches `crates/app/src`, so it cannot be used).
- Every plan library is pinned exact in `[workspace.dependencies]` (resolved once with `cargo metadata` to validate versions and features, then unused so the stubs stay empty). Latest stable on crates.io; apalis family pinned to 0.7.4 (not the 1.0 line). Notable: sqlx 0.9.0, utoipa 6.0.0, reqwest 0.13.5, jsonwebtoken 11.1.0, rand 0.10.3 (RB-1.2 picks time vs chrono: `time` pinned; drop it if chrono wins).
- `openapi` script left out of `apps/rust-api/package.json` until RB-1.7. Root `check:rust` is in `typecheck:all`; `gates:rust` = `check:rust` + `lint:names` + `format:check`.
- Outside Files owned: `.ls-lint.yml` rule is on `apps/rust-api/crates` (the `rust-api` app folder is kebab-case) and ignores `apps/rust-api/target`.
- Dockerfile not built (no Docker in this phase). `.env.example` is minimal; RB-1.4 extends it.
- Tests needed: none yet (stubs only).

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 0m: Cargo workspace skeleton: 25 stub crates, workspace lints, exact pins, pnpm scripts, ls-lint, Dockerfile; gates:rust green
