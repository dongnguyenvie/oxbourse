---
title: "RB-1.12 infra storage and imageproc: opendal S3 presign, image"
id: RB-1.12
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-12
blocked_by: [RB-1.4, RB-1.5]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 12
started: "2026-11-07"
finished: "2026-11-07"
minutes: 2
---

# RB-1.12 infra storage and imageproc: opendal S3 presign, image

Plan: [RB-1](./plan)

## Goal

`rb_infra_storage` and `rb_infra_imageproc`: upload provider trait (presigned PUT/GET, head, delete, copy) on S3-compatible storage (MinIO in dev) and the image processing the Go API does (decode, orient, resize, re-encode, strip metadata).

## Spec

Go `component/{uploadprovider,imageproc}`; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/infra/storage/**`, `apps/rust-api/crates/infra/imageproc/**`.

## Steps

1. Pick opendal or aws-sdk-s3 by presign support and adoption; write the reason in Notes.
2. Same key layout, expiry and content-type rules as Go.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-12` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] Presign API matches what `module/files` needs (read its biz).

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.12 blocked`, never done.

## Notes

- **Choice: opendal 0.59.5** (already pinned by RB-1.3, feature `services-s3`): one `Operator` gives presign PUT/GET, stat, delete, read, write, copy on S3, MinIO and R2, and other backends later. Trait `ObjectStore` (async-trait) in `rb_infra_storage`, driver `s3::S3Store` behind feature `s3` (default). Keys are logical; the driver adds `S3_KEY_PREFIX` with a trailing `/`. Blank credentials still build the driver.
- **Gap vs Go (decide in RB-1.15 / files module):** opendal's presign-write signs `Content-Type` but has no `content_length` option, so the size is not part of the signature (Go signed it). The `files` module must check the stored size with `head` on confirm. `S3_FORCE_PATH_STYLE` needs no switch (opendal is path-style unless virtual-host is enabled). `app` maps `kernel/config` `Storage` to `S3Options`.
- **imageproc:** `ImageRsProcessor` on `image` 0.25.10 (pinned by RB-1.3): decode JPEG/PNG/WebP, EXIF orientation, bound (never enlarge), blur, JPEG re-encode (quality), no metadata written, 64 MiB / 100 MP limits. Sync API (callers use `spawn_blocking`). **Not carried over:** HEIC/HEIF input (no widely used pure-Rust decoder; needs libheif C) and lossy WebP (the crate encodes lossless only). Decide before the photos module (HEIC clients).
- Outside Files owned: `apps/rust-api/Cargo.toml` adds `async-trait = "=0.1.92"` (object-safe async traits; another infra phase may add the same line: keep one) and `Cargo.lock`.
- **Tests needed:** unit `storage/src/lib.rs` key prefix normalisation; unit `imageproc` orientation + EXIF strip, bounds, unsupported/oversize; integration (MinIO, RB-1.20) `storage/src/s3.rs` presign_put headers and PUT/GET round trip, head of a missing key is NotFound. Stubs are `#[ignore]` in place.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 2m: opendal S3 ObjectStore + image-crate Processor; gaps: no signed length, no HEIC/lossy WebP
