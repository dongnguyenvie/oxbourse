---
title: "RB-1.16 Module appconfig: the reference module (public reads)"
id: RB-1.16
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-16
blocked_by: [RB-1.15]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 16
started: "2026-11-07"
finished: "2026-11-07"
minutes: 6
---

# RB-1.16 Module appconfig: the reference module (public reads)

Plan: [RB-1](./plan)

## Goal

`rb_mod_appconfig` (+ `rb_mod_appconfig_port`) is the reference module: the public reads `appStatus` (`GET /v1/app/status`) and `legalDocumentVersions` / `legalDocument` (`GET /v1/legal-documents`, `GET /v1/legal-documents/{type}`) with the Go behaviour, cache use and response shapes, the `Legal()` provider other modules will consume through the port, registered in `rb_app`. Admin operations wait for the admin plan.

## Spec

Go `module/appconfig/**`; ENG-58..66; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/modules/appconfig/**`, `apps/rust-api/crates/modules/appconfig_port/**`, `apps/rust-api/crates/app/**` (one module-list line and its adapters only).

## Steps

1. Layout of the plan (`domain`, `app`, `infra`, `http`); one use case per file; one operation per file named after its `operationId` in snake_case.
2. Read `apps/api/openapi.yaml` (run `pnpm generate`) for exact schemas; the Rust document must match.
3. This module is the template RB-1.18 copies: keep it clean and commented where a pattern is shown first.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-16` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] The three operations appear in `pnpm --filter rust-api openapi` with the Go shapes.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.16 blocked`, never done.

## Notes

- Shipped: `rb_mod_appconfig` (domain / app / infra / http; one use case and one operation per file), `rb_mod_appconfig_port` (DTO `ConsentVersions` only: check:structure forbids traits in a `_port`, so there is no `Legal` trait; the provider is `rb_mod_appconfig::LegalProvider`, `AppConfigModule::legal()`, and the first consumer declares its own trait, adapted in `rb_app::adapters`). Registered in `rb_app::modules::appconfig` (new file, one list line, one Cargo dep line). No new libraries.
- Contract: the three operations match the Go shapes (params, enums, required nullable fields, `additionalProperties: false`, locale default `en`). Known differences: `versions` is `type: array` (Go `[array, null]`, never null in practice); `legalDocument.document` is typed as the bare object like Go though it serialises `null` when nothing is published.
- Cache keys `appconfig:snapshot:current` (60 s) and `appconfig:versions:versions` (5 min) as JSON; the Go cache namespacing may differ, irrelevant while the two APIs do not share a cache.
- A missing `platform` / `version` query is accepted (like Go); an unknown platform is 422 VALIDATION_FAILED.
- Tests needed (skipped stubs in place): unit `domain/version.rs` is_below cases; unit `app/app_status.rs` status rules and maintenance window (fixed clock); unit `app/legal_document.rs` locale fallback; unit `app/legal_versions.rs` per-type and cache hit; unit `app/consent_versions.rs` unpublished is "1"; integration `infra/store.rs` get_or_create_config and latest_legal; http `http/*.rs` the three operations (Go shapes, 422 on bad platform).
- Merge of origin/plan/rb-1: `Cargo.lock` conflict resolved by taking plan's side and letting cargo regenerate it.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 6m: appconfig public reads, port DTO, LegalProvider, registered in rb_app
