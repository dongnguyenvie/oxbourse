---
title: "OXB-2.15 Fix: campaign test-send test uses its own admin address"
id: OXB-2.15
kind: phase
plan: OXB-2
status: done
area: test
model: haiku
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-master-flake
blocked_by: []
fixes: OXB-2.13
specs: [SEC-1, OSS-1, EXC-21, OBS-1]
created: 2026-12-10
updated: "2026-12-10"
order: 15
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-2.15 Fix: campaign test-send test uses its own admin address

Plan: [OXB-2](./plan) · found by [OXB-2.13](./phase-13-test-phase-0-contract-suites-and)

## Bug

- Failing test: cargo test --workspace on one shared Postgres
- Expected: the test-send mail goes to the address the test created
- Actual: campaign_test_send_goes_to_the_admins_own_address read the newest admin_accounts row as its own address, so another test creating a staff account in between made the mail go to the wrong address: no mail to the newest admin address (0 of 1)

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-2.13.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (the gate command of the area (pnpm gates:<area>); pnpm format:check (markdown is formatted by hand)); OXB-2.13 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: the test reads the address of the account it created, not the newest admin row
