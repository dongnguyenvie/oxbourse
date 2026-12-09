---
title: "RB-1.22 Fix: storage: presign with signed Content-Length on aws-sdk-s3"
id: RB-1.22
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-22
blocked_by: []
fixes: RB-1.20
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 22
started: "2026-11-07"
finished: "2026-11-07"
minutes: 5
---

# RB-1.22 Fix: storage: presign with signed Content-Length on aws-sdk-s3

Plan: [RB-1](./plan) · found by [RB-1.20](./phase-20-tests)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: S3Store on aws-sdk-s3 (widely used): presigned PUT signs Content-Length and Content-Type like Go; GET/head/delete/copy keep the ObjectStore trait unchanged; opendal removed from the workspace if nothing else uses it
- Actual: rb_infra_storage presigned PUT does not sign Content-Length (opendal cannot), so the size limit the Go API enforces at upload (component/uploadprovider/s3/s3.go ContentLength) is lost: opendal presign without Content-Length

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

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 5m: S3Store moved from opendal to aws-sdk-s3 (=1.157.0); presigned PUT signs Content-Type and Content-Length; opendal removed from the workspace. Tests needed (unit): presign_put headers include content-length/content-type and no host; (integration, MinIO): oversized body rejected, head of missing key is NotFound.
