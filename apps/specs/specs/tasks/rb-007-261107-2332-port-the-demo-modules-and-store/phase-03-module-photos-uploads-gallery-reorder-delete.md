---
title: "RB-7.3 Module photos: uploads, gallery, reorder, delete"
id: RB-7.3
kind: phase
plan: RB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-3
blocked_by: [RB-5.1]
specs: [PHO-1]
created: 2026-11-07
updated: "2026-11-08"
order: 3
started: "2026-11-08"
finished: "2026-11-08"
minutes: 9
---

# RB-7.3 Module photos: uploads, gallery, reorder, delete

Plan: [RB-7](./plan)

## Goal

`rb_mod_photos` serves the six photo operations with uploads through the files provider, image processing through `rb_infra_imageproc` as Go, position compaction, first-photo reads for users and the exporter.

## Spec

PHO-1..12; ENG-342.

## Files owned

- Create: `apps/rust-api/crates/modules/photos/**`, `apps/rust-api/crates/modules/photos_port/**`
- Create: `apps/rust-api/crates/app/src/modules/photos.rs`
- Create: `apps/rust-api/crates/app/src/adapters/photos_files.rs`
- Modify: `apps/rust-api/crates/app/src/adapters/{users_*,admin_metrics}.rs` (replace TODO(RB-7.3))

## Go to mirror

- `apps/api/module/photos/model/*.go`
- `apps/api/module/photos/biz/{create_photo_upload,confirm_photo_upload,my_photos,member_photos,reorder_photos,delete_photo,compact_positions,first_photos,live_photos,media,files,admin_photos,export,deps}.go`
- `apps/api/module/photos/storage/*.go`
- `apps/api/module/photos/transport/http/*.go`
- `apps/api/module/photos/{export,module}.go`
- `apps/api/module/photos/port/port.go`

## Operations, tables, jobs, events

- Ops: `memberPhotos` GET /v1/members/{memberId}/photos, `myPhotos` GET /v1/photos, `confirmPhotoUpload` POST /v1/photos, `reorderPhotos` PUT /v1/photos/order, `createPhotoUpload` POST /v1/photos/uploads, `deletePhoto` DELETE /v1/photos/{id}.
- Tables: `photos`.
- Listener: `users.purged` if Go registers one (else purge through the registry: check `module.go`).

## Steps

1. `pnpm gen rust:module photos`; operations ×6.
2. Limits (max photos, sizes) from `packages/core`; variants and processing as Go.
3. Providers: first photo URLs (users), admin photos (admin detail), exporter.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-7` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The six operations equal Go.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-7` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- The generator adds one line to `crates/app/src/modules/mod.rs`; RB-7.1 / RB-7.2 run beside this phase: list the lines here.
- `crates/app/src/modules/mod.rs`: `mod photos;` and `photos::module(deps),` after files. `crates/app/Cargo.toml`: `rb_mod_photos`.
- Extra adapters (consumers photos declares): `adapters/photos_files.rs` (real, files provider), `adapters/photos_users.rs` (real, users `safety_reads().shown`), `adapters/photos_safety.rs` (no-op `TODO(RB-7.2)`, blocks); `adapters/users_photos.rs` (first photo) and `adapters/users_exports.rs` (photos part) now use the photos provider, which they build detached (inert consumers) to avoid a users to photos to users loop. `rb_mod_files` re-exports `PresignRequest` since `rb_app` may not depend on ports (check:structure).
- No admin module or `admin_metrics` adapter exists on the base: the provider's `admin_photos` and `live_photos` (moderation) are ready, unwired.
- `check:rust-contract` still lists four Chat event schemas (another phase); none for photos.

### Tests needed

- unit: `domain/photo.rs` content-type extension map; `app/reorder_photos.rs` exact id set (INVALID_ORDER); `app/compact_positions.rs`.
- repo: `infra/store.rs` insert-and-shift, soft delete, first photos by member batch; advisory lock serialises two confirms.
- http: the six operations (validation 422 messages, `PHOTOS_MAX`, `PHOTO_INVALID`, `FILE_UNAVAILABLE`, member hidden or blocked is NOT_FOUND, idempotent confirm).
- stubs: `#[ignore = "test ticket: ..."]` next to each use case and handler.

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 9m: Rust photos module: six operations equal to Go, uploads via files provider, imageproc, compact on delete, first-photo reads and export wired; block check and admin section pending RB-7.2 and admin
