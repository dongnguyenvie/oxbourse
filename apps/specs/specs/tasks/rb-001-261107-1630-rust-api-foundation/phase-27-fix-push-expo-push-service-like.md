---
title: "RB-1.27 Fix: push: Expo push service like Go, drop FCM/APNs"
id: RB-1.27
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-27
blocked_by: []
fixes: RB-1.20
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 27
started: "2026-11-07"
finished: "2026-11-07"
minutes: 0
---

# RB-1.27 Fix: push: Expo push service like Go, drop FCM/APNs

Plan: [RB-1](./plan) · found by [RB-1.20](./phase-20-tests)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: rb_infra_push has an expo driver over reqwest with the Go request shape, batching, ticket and receipt handling and error mapping (read apps/api/component/push/expo/expo.go), plus the log driver for offline/tests; rb_app builds it like apps/api/internal/app/deps.go (expo with EXPO_ACCESS_TOKEN, empty token allowed as in Go); FCM/APNs code, the a2 pin and PUSH_PROVIDER removed from config, .env.example and drivers
- Actual: rb_infra_push sends through FCM / APNs picked by PUSH_PROVIDER, but the Go API sends through the Expo push service with EXPO_ACCESS_TOKEN (apps/api/component/push/expo), and the mobile app registers Expo push tokens: FCM/APNs drivers and PUSH_PROVIDER

## Files owned

- Modify: apps/rust-api/crates/infra/push (expo driver, fcm/apns removed), crates/app/src/drivers.rs, crates/kernel/config/src/groups.rs, Cargo.toml, engineering.md ENG-587

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-1.20.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] pnpm gates:rust

## Notes

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 0m: ExpoSender (reqwest, Go request shape, chunks 100/1000, tickets, receipts, status errors) replaces FCM/APNs; log driver kept; rb_app always builds Expo with EXPO_ACCESS_TOKEN (empty allowed); a2 pin, PUSH_PROVIDER, Provider removed. Tests needed (unit): request shape/omitempty/chunking, ticket mapping, receipts chunking (ignored stubs in lib.rs).
