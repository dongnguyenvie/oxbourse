---
title: "RB-5.1 Module files: presigned uploads, confirmation, orphan cleanup, files provider"
id: RB-5.1
kind: phase
plan: RB-5
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-5-1
blocked_by: []
specs: [ENG-342]
created: 2026-11-07
updated: "2026-11-08"
order: 1
started: "2026-11-08"
finished: "2026-11-08"
minutes: 4
---

# RB-5.1 Module files: presigned uploads, confirmation, orphan cleanup, files provider

Plan: [RB-5](./plan)

## Goal

`rb_mod_files` serves `createPresignedUpload` and `confirmFileUpload` with the Go key layout and limits; `files.cleanup-orphans` runs on the Go schedule; a `FilesProvider` (attach, release, read URL, get) serves support, chats, photos and users export.

## Spec

ENG-342; ENG-583, ENG-586, ENG-588.

## Files owned

- Create: `apps/rust-api/crates/modules/files/**`, `apps/rust-api/crates/modules/files_port/**` (`pnpm gen rust:module files`; the port crate by hand like `appconfig_port`)
- Create: `apps/rust-api/crates/app/src/modules/files.rs`

## Go to mirror

- `apps/api/module/files/model/{constants,errors,file,jobs}.go`
- `apps/api/module/files/biz/{create_presigned_upload,confirm_upload,attach,release,read_url,get_file,cleanup_orphans,file,deps}.go`
- `apps/api/module/files/storage/{files,store}.go`
- `apps/api/module/files/transport/http/{create_presigned_upload,confirm_file_upload,schemas,routes}.go`
- `apps/api/module/files/port/port.go`
- `apps/api/module/files/module.go`

## Operations, tables, jobs, events

- Ops: `createPresignedUpload` POST /v1/files/uploads, `confirmFileUpload` POST /v1/files/{id}/confirm.
- Tables: `files`.
- Jobs: `files.cleanup-orphans` (cron as Go: `pnpm gen rust:job files cleanup-orphans --cron "<Go spec>"`).

## Steps

1. `pnpm gen rust:module files`; `pnpm gen rust:operation files createPresignedUpload post /files/uploads`, `confirmFileUpload post /files/{id}/confirm`; the job generator.
2. Storage key format, presign TTL, max sizes and allowed types from `packages/core` / Go constants; confirm uses `deps.storage` HEAD as Go.
3. `FilesProvider` with the Go port methods; DTOs in `files_port`.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-5` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] Both operations equal Go; key layout and TTLs listed in Notes next to Go.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-5` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Lines outside *Files owned* (generator, coordinator merges with RB-5.3): `crates/app/src/modules/mod.rs` (`mod files;` + `files::module(deps),`), `crates/app/Cargo.toml` (`rb_mod_files`), `Cargo.lock`.
- Go layout mirrored: key `files/<userId>/<feature lowercase>[/<folder>]/<uuid><safe ext>`; presign TTL = request `expiresIn` (60..3600) else `S3_PRESIGN_TTL_S` (default 900 s, 15 min if 0); caps 10 MiB photo, 5 MiB support screenshot, 20 MiB request; types jpeg/png/webp/heic (+ pdf/docx accepted by the type check, refused for the photo features); public only for PROFILE_PHOTO; confirm HEADs the object (size and content type must equal the row, else `FILE_MISMATCH`). Job `files.cleanup-orphans` cron `0 * * * *` (UTC), batch 100, age 24 h.
- `FilesProvider` (`rb_mod_files::FilesProvider`, `FilesModule::provider()`): presign, confirm, get, attach, release, read_url over DTOs in `rb_mod_files_port` (`FileRef`, `PresignRequest`, `UploadRef`). No `TODO(RB-5.1)` existed on the base, so no adapter was written; RB-5.2 and RB-7 adapt it in `crates/app/src/adapters/<consumer>_files.rs`.
- Tests needed: unit create_presigned_upload (caps, types, key, public), confirm_file_upload (HEAD mismatch, missing, already confirmed, lost race), run_cleanup_orphans (idempotent, claimed meanwhile); repo PgFiles conditional status moves; http both operations (201 / 200, problem codes).

- The generator adds one line to `crates/app/src/modules/mod.rs` and the dependency in `rb_app`; RB-5.3 runs beside this phase and adds its own: list the lines here, the coordinator merges both.


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 4m: files module: presigned upload, confirm, orphan cleanup job, FilesProvider and files_port; gates:rust and contract green
