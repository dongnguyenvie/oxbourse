---
title: "RB-1.26 Fix: wiring leftovers: server timeouts, /docs, DbError to AppError, PUSH_PROVIDER"
id: RB-1.26
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-26
blocked_by: []
fixes: RB-1.20
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 26
started: "2026-11-07"
finished: "2026-11-07"
minutes: 2
---

# RB-1.26 Fix: wiring leftovers: server timeouts, /docs, DbError to AppError, PUSH_PROVIDER

Plan: [RB-1](./plan) · found by [RB-1.20](./phase-20-tests)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: hyper read-header / idle timeouts with the Go values (apps/api/internal/app/http.go, internal/config); /docs serving the OpenAPI UI like Go (or the same route Go has; read it); impl From<rb_kernel_db::DbError> for AppError in rb_kernel_db via map_constraint; PUSH_PROVIDER parsed in rb_kernel_config with the Go values and used by rb_app to pick the push driver
- Actual: RB-1.15 left four wiring items open: no hyper server timeouts, no /docs page, no From<DbError> for AppError, no PUSH_PROVIDER in config: the four items missing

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
- 2026-11-07 in-progress → done (Nolan) in 2m: hyper accept loop with 5s header-read timeout and h2 keep-alive idle 120s (http1 idle wait is bounded by the header timeout; write timeout stays the request deadline middleware); /docs Stoplight page beside /openapi.*; From<DbError> for AppError (INTERNAL); PUSH_PROVIDER (log|fcm|apns, default log) picks the push driver, log refused in production, fcm/apns refuse to boot until config carries their credentials. Go has no PUSH_PROVIDER, only EXPO_ACCESS_TOKEN. Tests needed: http (/docs 200 html, slow header closed after 5s), unit (From<DbError>, push provider selection).
