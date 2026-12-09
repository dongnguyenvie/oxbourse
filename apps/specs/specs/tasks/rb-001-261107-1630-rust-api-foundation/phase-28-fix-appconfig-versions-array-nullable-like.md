---
title: "RB-1.28 Fix: appconfig: versions array nullable like the Go contract"
id: RB-1.28
kind: phase
plan: RB-1
status: done
area: rust
model: haiku
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-28
blocked_by: []
fixes: RB-1.20
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 28
started: "2026-11-07"
finished: "2026-11-07"
minutes: 2
---

# RB-1.28 Fix: appconfig: versions array nullable like the Go contract

Plan: [RB-1](./plan) · found by [RB-1.20](./phase-20-tests)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: the schema of the versions field in rb_mod_appconfig http DTOs matches apps/api/openapi.yaml exactly (nullable), and the handler serialises an empty list the way Go does (read the Go handler: null vs []); pnpm --filter rust-api openapi shows the same schema
- Actual: the appconfig legal versions array is not nullable in the Rust OpenAPI while the Go contract (apps/api/openapi.yaml) marks it nullable: non-nullable array

## Files owned

- Modify: `apps/rust-api/crates/modules/appconfig/src/http/legal_document_versions.rs`

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-1.20.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] fast checks only (`pnpm gates:rust`); RB-1.20 reruns the tests

## Notes

- No runnable failing test: the Bug entry names none. The only test near this code is the
  `#[ignore]`d stub `legal_document_versions_http` in the same file (a placeholder for RB-1.20).
  Reproduced by reading the Go handler and the regenerated schema instead.
- Go handler (`apps/api/module/appconfig/transport/http/legal_document_versions.go`) builds the list
  with `make(..., 0, n)`, so it sends `[]`, never `null`. The Rust handler now wraps the list in
  `Some(...)`, so it also sends `[]`.
- Schema: `versions` is now `Option<Vec<Version>>` with `required`; `pnpm --filter rust-api openapi`
  gives `type: [array, "null"]` with `items` ref to `Version`, the same as `apps/api/openapi.yaml`.
- Checks run: `pnpm gates:rust` passes; `pnpm --filter rust-api check:contract` passes (4 operations).
- Tests needed (RB-1.20): http, `GET /v1/legal-documents` returns `{"versions": []}` (not null) when
  no version is listed, and the three types with `null` version when unpublished; an openapi
  assertion that `versions` is nullable.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 2m: versions in LegalDocumentVersionsOutputBody is Option<Vec<Version>> (required, nullable in the schema like the Go contract); the handler still sends [] as Go does; pnpm gates:rust and check:contract pass
