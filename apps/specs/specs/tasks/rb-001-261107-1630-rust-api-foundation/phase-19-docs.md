---
title: "RB-1.19 Docs: Rust API architecture and agent guides"
id: RB-1.19
kind: phase
plan: RB-1
status: done
area: docs
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-19
blocked_by: [RB-1.2, RB-1.17, RB-1.18]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 19
started: "2026-11-07"
finished: "2026-11-07"
minutes: 3
---

# RB-1.19 Docs: Rust API architecture and agent guides

Plan: [RB-1](./plan)

## Goal

Docs describe the Rust API end to end: new `docs/rust-api-architecture.md` (layout, layers, ports and wiring, transactions, components and libraries, jobs and events, realtime, errors, contract and schema during the port, checks, generators, worked example `appconfig`, how to port a Go module), `apps/rust-api/CLAUDE.md` and `README.md`, root `CLAUDE.md` (apps row, toolchain, gates), `docs/codebase-summary.md`, `docs/workflow.md`, `docs/new-project.md` (forking this repo), citing the RB-1.2 IDs.

## Spec

RB-1.2 rules; ENG-536.

## Files owned

- Create: `docs/rust-api-architecture.md`, `apps/rust-api/CLAUDE.md`.
- Modify: `apps/rust-api/README.md`, `CLAUDE.md`, `docs/codebase-summary.md`, `docs/workflow.md`, `docs/new-project.md`, `AGENTS.md`.

## Steps

1. Only commands that exist; `pnpm check:docs`.
2. A *Port a Go module* checklist: spec rules first, contract from Go, `pnpm gen rust:module`, use cases, repositories on the same tables, `check:rust-contract`, tests in the plan's test phase.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-19` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] A new agent can port a module from the docs alone.

## Gates

- [ ] `pnpm gates:docs`, `pnpm format:check`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.19 blocked`, never done.

## Notes

- ENG-585 (Rust problem+json) follows what the Go code sends (title = HTTP status text, extras under extra, field details under errors); ENG-51 text says title: code and extras at top level. Reconcile ENG-51 with the real behaviour (spec text only). (from RB-1.2)
- Spec text to reconcile with the code: ENG-585 says INVALID_REQUEST for a schema-refused request, the Go API and Rust send VALIDATION_FAILED; ENG-595 example says rb_module_*, the workspace uses rb_mod_*. (from RB-1.21)
- ENG-586 wording: repositories take rb_kernel_db::Conn, not impl PgExecutor (RB-1.6). (from RB-1.6)
- From RB-1.18: document the rust targets in ENG-510 and the generators section of the docs (pnpm gen rust:module / operation / job / event / component, --dry); gen:check now covers them. (from RB-1.18)

- Tests needed: none (docs only).
- Outside *Files owned*: `apps/specs/specs/boilerplate/engineering.md` (ENG-51, ENG-585, ENG-586, ENG-595 reconciled with the code as the Notes above ask; ENG-510 lists the `rust:*` targets). `pnpm gen --help` text and generators untouched.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 3m: docs/rust-api-architecture.md (layout, layers, ports, tx, components, jobs/events, contract, checks, generators, appconfig example, Port a Go module), apps/rust-api CLAUDE.md+README, root CLAUDE.md, codebase-summary, workflow, new-project, AGENTS.md; spec reconciliations ENG-51/510/585/586/595
