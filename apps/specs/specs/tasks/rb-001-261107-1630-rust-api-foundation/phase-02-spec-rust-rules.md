---
title: "RB-1.2 Spec: Rust API engineering rules"
id: RB-1.2
kind: phase
plan: RB-1
status: done
area: spec
model: opus
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-2
blocked_by: [RB-1.1]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 2
started: "2026-11-07"
finished: "2026-11-07"
minutes: 1
---

# RB-1.2 Spec: Rust API engineering rules

Plan: [RB-1](./plan)

## Goal

`engineering.md` holds the rules of the Rust API so every later phase cites IDs: layout and crates, dependency rules, layers inside a module, ports and wiring, errors and codes, transactions, components and drivers with the chosen libraries, jobs/events on apalis and the outbox, realtime, config, contract conformance, schema ownership during the port, gates and naming (crates `rb_<group>_<name>`; OpenAPI schema names unique across modules, prefixed by module when generic), the sync of shared constants and limits from `packages/core`, library policy (adopted, stable, wrapped, exact pins).

## Spec

New `ENG-<n>` rules (next free numbers, check the end of each table); cross-reference the Go rules they mirror (ENG-350.., ENG-470.., ENG-483.., ENG-488, ENG-569, ENG-575).

## Files owned

- Modify: `apps/specs/specs/boilerplate/engineering.md`; `apps/specs/specs/boilerplate/_index.md` only for a map row.
- Do not touch code or docs.

## Steps

1. One rule per concern listed in *Goal*, content from the plan *Design* and *Decisions*; the Go rules stay (they describe `apps/api` until it is removed).
2. Decide and write the open picks of *Design*: `time` vs `chrono` (pick the one sqlx, utoipa and validator integrate with best), `figment` env layout, problem+json body shape identical to Go (`{ status, code, title, ...extra, details }`).
3. Transactions: Rust has no ctx carrier; the rule is an explicit `&mut Tx` passed to repositories and to port methods that must join the transaction, `Tx::after_commit`, savepoints on nesting.
4. List the new IDs in Notes as a table (rule → topic).
5. `pnpm lint:spec` (0 duplicates).

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-2` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] Every concern of *Goal* has a rule; IDs listed in Notes.

## Gates

- [ ] `pnpm gates:spec`, `pnpm format:check`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.2 blocked`, never done.

## Notes

New section *Rust API* in `engineering.md` (block ENG-580..599; nothing else cites these numbers yet). Go rules untouched.

| Rule | Topic | Mirrors |
|---|---|---|
| ENG-580 | Workspace layout and crate groups | ENG-350, ENG-470 |
| ENG-581 | Crate dependency rules (checked, `cargo metadata`) | ENG-470, ENG-472, ENG-480 |
| ENG-582 | Layers inside a module (`domain` / `app` / `infra` / `http`) | ENG-471, ENG-352, ENG-481 |
| ENG-583 | Ports (`<m>_port`) and consumer traits, non-optional `Providers` | ENG-473, ENG-475, ENG-570 |
| ENG-584 | Wiring (`Deps`, `rb_app`, module files), bins and deploy modes | ENG-488, ENG-571 |
| ENG-585 | `AppError`, codes, problem+json body | ENG-51, ENG-52 |
| ENG-586 | Transactions: explicit `&mut Tx`, savepoints, `after_commit` | ENG-489 |
| ENG-587 | Components and drivers (cargo features) + the library table | ENG-569 |
| ENG-588 | Jobs on apalis 0.7 | ENG-102, ENG-476, ENG-483..486 |
| ENG-589 | Domain events and the outbox relay | ENG-91, ENG-474 |
| ENG-590 | Realtime hub | ENG-36 |
| ENG-591 | Config: dotenvy + figment `Env::raw()`, flat Go names | ENG-73, ENG-74, ENG-576 |
| ENG-592 | Contract conformance, unique / module-prefixed schema names | ENG-58..66 |
| ENG-593 | Schema owned by goose during the port | ENG-400, ENG-120..129 |
| ENG-594 | Rust gates | ENG-532 |
| ENG-595 | Naming: crates `rb_<group>_<name>`, snake_case files | ENG-350, ENG-351 |
| ENG-596 | Shared constants, enums, codes from `packages/core` | ENG-574, ENG-104, ENG-240 |
| ENG-597 | Library policy (adopted, stable, wrapped, exact pins) | ENG-534 |
| ENG-598 | Time (`chrono`) and ids (UUID v7), `Clock` | ENG-90 |
| ENG-599 | HTTP runtime bounds, probes, shutdown, paging | ENG-575, ENG-61 |

Picks (Design open points):
- **chrono, not time**: sqlx, utoipa and serde all support it (RFC 3339 by default, no per-field serde attribute), and apalis-cron / `cron` already pull chrono, so the tree keeps one time crate.
- **figment**: `dotenvy` loads `.env` without overriding the env, then `Env::raw()` (no prefix, no `__` nesting) onto a flat struct; groups via `#[serde(flatten)]`.
- **problem+json**: the shape the Go code actually serialises (`apps/api/common/apperror/problem/problem.go`): `{ type?, title, status, code, detail?, requestId?, errors?, extra? }`, `title` = HTTP status text, extras nested under `extra`, field details under `errors`. ⚠ This differs from the text of ENG-51 (`title: code`, extras as top-level members) and from the brief's `...extra, details`; I followed the Go code because ENG-592 compares against `apps/api/openapi.yaml`. Fixing ENG-51 (or the Go code) is a follow-up for the owner, not done here.
- Workspace lints: only `unsafe_code = "forbid"` is fixed by the rule (RB-1.3 owns the rest).

Edits outside Files owned: front-matter `description` / `covers` of `engineering.md` (same file). `_index.md` not touched.

Tests needed: none (spec only).

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 1m: Rust API rules ENG-580..599 in engineering.md (layout, deps, layers, ports, wiring, errors/problem+json, Tx, components, apalis jobs, outbox, realtime, config, contract, schema, gates, naming, core sync, library policy, chrono+UUIDv7, HTTP runtime)
