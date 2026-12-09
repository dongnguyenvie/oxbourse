---
title: "RB-1.23 Fix: imageproc: HEIC input and lossy WebP like Go"
id: RB-1.23
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-23
blocked_by: []
fixes: RB-1.20
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 23
started: "2026-11-07"
finished: "2026-11-07"
minutes: 0
---

# RB-1.23 Fix: imageproc: HEIC input and lossy WebP like Go

Plan: [RB-1](./plan) · found by [RB-1.20](./phase-20-tests)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: HEIC/HEIF decode through libheif-rs behind a cargo feature heic (on in the Docker image; the Dockerfile installs libheif), lossy WebP through the webp crate with the Go default quality 90; same Format and options API
- Actual: rb_infra_imageproc rejects HEIC/HEIF input and writes only lossless WebP, while the Go API decodes HEIC and writes lossy WebP at quality 90 (component/imageproc/goimage): HEIC unsupported, WebP lossless only

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-1.20.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-1.20 reruns the tests -->

## Notes

- Shipped: lossy WebP via `webp` 0.3.1 (quality 90 default); HEIC/HEIF (ftyp brand check like Go) through `libheif-rs` 3.0.0 behind feature `heic` (off by default: probe/process return Unsupported without it); Dockerfile builds with `rb_infra_imageproc/heic` (libheif-dev) and runs on debian trixie-slim with libheif1.
- Plan-branch fixes needed to compile: Cargo.toml had two `async-trait` keys (kept 0.1.92) and `futures-util` =0.3.31 conflicted with sqlx 0.9 (now =0.3.34).
- Tests needed (unit, imageproc/src/processor.rs): WebP output is lossy (smaller than lossless, VP8 chunk); HEIC fixture decodes with feature heic, is Unsupported without it; HEIC probe reports dimensions.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 0m: Lossy WebP q90 via webp crate; HEIC input via libheif-rs behind feature heic; Dockerfile enables it
