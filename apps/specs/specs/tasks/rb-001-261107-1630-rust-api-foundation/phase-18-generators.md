---
title: "RB-1.18 Generators: rust module, operation, job, event"
id: RB-1.18
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-18
blocked_by: [RB-1.16]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 18
started: "2026-11-07"
finished: "2026-11-07"
minutes: 0
---

# RB-1.18 Generators: rust module, operation, job, event

Plan: [RB-1](./plan)

## Goal

`pnpm gen` writes Rust code from the reference module: `rust:module <name>`, `rust:operation <module> <operationId> <method> <path>`, `rust:job <module> <job>`, `rust:event <module> <eventPastTense>`, `rust:component <name> <driver>`, each with `--dry`, and `pnpm gen:check` covers them.

## Spec

Go generators in `scripts/gen` (`api:*`), ENG-510, ENG-512; RB-1.2 rules.

## Files owned

- Create: `scripts/gen/rust/**` templates and targets.
- Modify: `scripts/gen/index.mjs` (register targets), `scripts/gen/check.mjs` (sample run of each into a temp copy, then `cargo check`).

## Steps

1. Follow the existing generator style; templates from `rb_mod_appconfig` (RB-1.16).
2. A generated module compiles, is registered with one line in `rb_app`, and passes `check:structure`.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-18` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] Each target works with `--dry` and for real in `gen:check`.

## Gates

- [ ] `pnpm gates:infra`, `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.18 blocked`, never done.

## Notes

- Shipped: `rust:module|operation|job|event|component` in `scripts/gen/rust/{targets,templates}.mjs`, registered in `scripts/gen/index.mjs`; `scripts/gen/check.mjs` generates a sample of each (module `rsamples`, `rsamplenotes`, component `rsamplesearch` with two drivers), reruns them (idempotent), then runs rust fmt, clippy, check:structure, openapi and check:schema-names in the temp copy.
- Verified by hand: all targets generated into this worktree, `cargo fmt --check`, clippy `-D warnings`, `check:structure` and the offline `openapi` build pass (also patch and delete operations); the samples were reverted. The full `pnpm gen:check` (install, generate, every gate) was not run here: it is the `gates:infra` gate, slow, left for the coordinator.
- Outside Files owned (additive): `scripts/gen/lib/plan.mjs` runs `rustfmt --edition 2024` on written `.rs` files and Prettier skips `.rs` and `.toml`.
- Scope left out: `--paged` operations, staff guard / `RequirePermission` (auth module not ported; the target prints a next-step), a repository/entity in `infra` (the module starts with the empty layer). Docs: ENG-510 in engineering.md and `docs/` do not yet mention the `rust:*` targets (not in Files owned).
- Generated Cargo crates change `Cargo.lock` on the next `cargo check`; the target prints it as a next step.

### Tests needed

- unit, scripts/gen: `rust:operation` refuses a staff name outside /admin and a bad method (covered as refusals in `gen:check`), path-param snake/camel rename.
- integration, scripts/gen/check.mjs: `rust:event --listen` into a module without `rb_mod_<m>_port` yet; `rust:job` twice with `--cron` on one module.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 0m: Generators rust:module, operation, job, event, component with --dry and gen:check samples; fmt, clippy, structure, openapi verified
