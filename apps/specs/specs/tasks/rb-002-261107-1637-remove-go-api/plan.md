---
title: "RB-2 Remove the Go API: Rust contract and schema, delete apps/api"
id: RB-2
kind: plan
priority: P1
owner:
specs: []
mode: coordinated
planBranch: plan/rb-3
created: 2026-11-07
order: 2
updated: "2026-11-08"
---

# RB-2 Remove the Go API: Rust contract and schema, delete apps/api

## Overview

The last plan of the port: when every module runs on the Rust API, the clients move to the Rust
contract, the schema moves to sqlx migrations, and `apps/api` (Go) is deleted with every script,
gate, config and CI line that names it. Nothing Go is left in `apps/`.

**Starts only after the port.** Every phase is `blocked` until RB-1 and the module-port plans are
done: RB-2.1 and RB-2.2 are blocked by RB-1.20 and the closing test phase of each port plan
(RB-3.12 users + auth, RB-4.8 admin, RB-5.8 files / support / notifications, RB-6.2 realtime, RB-7.11
demo modules + storeverify). When they are all done the coordinator re-reads the repo, corrects
paths in these bodies (`pnpm task decide RB-2 …`) and moves the phases to `todo`.

## Spec

RB-1.2 Rust rules; ENG-562 (withdrawn stubs, never deleted rows); ENG-400 (one baseline);
`docs/new-project.md` §3.9 *An app not built* (removing an app whole).

## Design

Four units, in dependency order:

1. **Contract switch** (RB-2.1): Orval inputs → `apps/rust-api/openapi.yaml`; `generate` stops building Go;
   the Go comparison (`check:rust-contract`, `go_parity.rs`) is retired, the schema-name check stays.
2. **Schema switch** (RB-2.2): one sqlx baseline equal to the goose schema (no deployed DB, ENG-400),
   `rb_bin_cli migrate` / `seed`, `check:migrations` and `check:user-data` as Node tools in
   `apps/rust-api/tools`, testkit / setup / smoke on sqlx. Runs beside RB-2.1 (disjoint files except root
   `package.json`: RB-2.1 owns `generate` / `typecheck:all`, RB-2.2 owns `check:migrations`; the coordinator
   merges the two script blocks).
3. **Delete Go** (RB-2.3): `apps/api`, Go scripts, gates, generator targets, CI and compose services.
4. **Spec and docs** (RB-2.4): withdrawn stubs for Go-only rules (ENG-562), Rust wording for the rest,
   `apps/rust-api/CLAUDE.md`.

Then **tests** (RB-2.5) on a fresh clone without Go.

Alternatives considered for the schema: (a) keep goose with SQL files (needs the Go binary or a goose
port: rejected, the goal is no Go); (b) sqlx migrations replaying the five goose files (keeps history
nobody deployed); (c) one squashed sqlx baseline (chosen: ENG-400, no deployed database yet).

## Sizing

| Unit | Size | Phase |
|---|---|---|
| Orval inputs, generate, client checks, retire Go comparison | ~15 files, small edits | RB-2.1 |
| sqlx baseline, cli migrate / seed, two checks ported, setup / smoke / testkit | baseline ~600 SQL lines, 2 Node checks, cli | RB-2.2 |
| Delete `apps/api`, scripts, gates, CI, compose | 1 delete + ~15 files | RB-2.3 |
| Spec withdrawals and docs rewrite | engineering.md (~40 rules touched) + 14 docs | RB-2.4 |
| Full suite on Rust only | — | RB-2.5 |

Waves: RB-2.1, RB-2.2 → RB-2.3 → RB-2.4 → RB-2.5.

## Decisions

- 2026-11-07 (owner): there must be a task that removes Go from `apps/`; this plan is it.
- 2026-11-07: the Rust API keeps the folder `apps/rust-api` (no rename back to `apps/api`).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [RB-2.1](./phase-01-clients-rust-contract) | Clients on the Rust contract: Orval inputs and API checks | infra | sonnet | no | RB-1.20, RB-3.12, RB-4.8, RB-5.8, RB-6.2 |
| [RB-2.2](./phase-02-sqlx-migrations) | Schema on sqlx migrations: one baseline, cli migrate, Rust seed | rust | opus | no | RB-1.20, RB-3.12, RB-4.8, RB-5.8, RB-6.2 |
| [RB-2.3](./phase-03-delete-go) | Delete apps/api and every Go script, gate, config and CI line | infra | sonnet | no | RB-2.1, RB-2.2 |
| [RB-2.4](./phase-04-spec-docs-no-go) | Spec and docs without Go: withdraw Go rules, rewrite guides | docs | sonnet | no | RB-2.3 |
| [RB-2.5](./phase-05-tests) | Tests: full suite and web smoke on the Rust API only | test | sonnet | no | RB-2.1, RB-2.2, RB-2.3, RB-2.4, RB-3.17, RB-3.22, RB-5.12, RB-7.15, RB-7.16, RB-7.17, RB-7.18 |
<!-- phases:end -->

## Success criteria

- [ ] `apps/api` does not exist and `git grep -nE '\bgo (run|build|test)|go\.mod|apps/api\b'` prints nothing outside
      the task history (ENG-530).
- [x] Web and mobile generate their API layer from `apps/rust-api/openapi.yaml` (ENG-23, ENG-131, ENG-572).
- [x] The schema is one sqlx baseline that equals the goose schema; `check:migrations` and `check:user-data`
      run without Go (ENG-400, ENG-129).
- [ ] `pnpm install && pnpm run setup && pnpm verify && pnpm typecheck:all` pass on a machine without Go;
      `pnpm e2e:web` passes against `rb_bin_api` (ENG-532).
- [ ] The spec has no live Go rule (withdrawn stubs, ENG-562) and `pnpm check:docs` passes (ENG-536).

## Out of scope

- Renaming `apps/rust-api` to `apps/api` (decided: the folder stays). New features.

## Open questions

- None at dispatch; the coordinator re-checks the bodies against the repo when the port plans close.
