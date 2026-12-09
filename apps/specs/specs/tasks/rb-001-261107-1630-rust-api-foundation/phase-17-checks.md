---
title: "RB-1.17 Checks: contract, enums and shared constants"
id: RB-1.17
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-17
blocked_by: [RB-1.16, RB-1.21]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 17
started: "2026-11-07"
minutes: 1
finished: "2026-11-07"
---

# RB-1.17 Checks: contract, enums and shared constants

Plan: [RB-1](./plan)

## Goal

Checks beside the structure check of RB-1.21: `pnpm check:rust-contract` (every Rust operation matches the Go one: method, path, operationId, tag, parameters, request and 2xx/problem schemas), `pnpm --filter rust-api check:enums` (`ErrorCode`, mirrored enums and the shared constants and limits the API copies from `packages/core` equal their source; prefer generating the Rust constants from `packages/core` when a generator is simpler than a check), and an OpenAPI schema-name collision report; all in `typecheck:all`.

## Spec

Go `tools/{checkstructure,checkopenapi,checkenums}`; ENG-480, ENG-574; RB-1.2 rules.

## Files owned

- Create: the checks beside RB-1.21's tool (same form).
- Modify: `apps/rust-api/package.json`, root `package.json` (`check:rust-contract`, add the three to `typecheck:all` after `pnpm generate`).

## Steps

1. Contract check reads both generated YAML files (both are produced by `pnpm generate`; add `pnpm --filter rust-api openapi` to `generate`).
2. Each check prints a clear diff and exits 1; try one deliberate break per check and revert.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-17` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] The checks pass on the tree and fail on a deliberate break.

## Gates

- [ ] `pnpm gates:rust`, `pnpm typecheck:all`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.17 blocked`, never done.

## Notes

- Three Node checks in `apps/rust-api/tools/` (same form as RB-1.21): `check_contract` (root `pnpm check:rust-contract`), `check_enums` (`pnpm --filter rust-api check:enums`), `check_schema_names` (`pnpm --filter rust-api check:schema-names`). All three are in `typecheck:all` after `check:generated`; `generate` now runs `pnpm --filter rust-api openapi`.
- Contract: every Rust operation (method, path, operationId, tags, parameters, request body, 2xx and problem responses) and every schema it reaches equals the Go one after normalising docs, nullable forms, huma `$schema` and utoipa `propertyNames`; Go operations not ported yet are counted, not failed.
- Enums: all 46 core enums (incl. numeric `SubscriptionPeriod`) and all 98 `codes.rs` codes equal `packages/core`. No shared limits/constants are copied into Rust yet; the `LIMITS` table in `check-enums.mjs` is where a module adds one.
- Schema names: source scan for duplicate `ToSchema` component names (utoipa overwrites silently).
- One deliberate break per check tried and reverted: all fail with a diff.
- Dependency: `yaml` 2.9.1 (devDependency of `apps/rust-api`, exact; already in the lockfile transitively, maintained, ubiquitous) to read both OpenAPI files. Edited outside Files owned: `pnpm-lock.yaml`.
- **Left**: `check:rust-contract` fails on the tree on one real difference, fixed by RB-1.28: `LegalDocumentVersionsOutputBody.versions` is nullable in Go, not in Rust. After RB-1.28 merges, run `pnpm generate && pnpm check:rust-contract` and mark done.
- Tests needed (unit, `apps/rust-api/tools/check_*/*.test.mjs`): each check fails on a seeded diff (changed enum value, unknown error code, duplicate schema name, differing operationId, schema field, nullability).

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → blocked (Nolan): check:rust-contract needs RB-1.28 (versions nullable); re-run and mark done after it merges
- 2026-11-07 blocked → done (Nolan): contract check green after RB-1.28
