---
title: "OXB-14.40 Fix: admin module operations carry the admin tag"
id: OXB-14.40
kind: phase
plan: OXB-14
status: done
area: api
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-38
blocked_by: []
fixes: OXB-14.15
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-10
updated: "2026-12-10"
order: 40
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-14.40 Fix: admin module operations carry the admin tag

Plan: [OXB-14](./plan) · found by [OXB-14.15](./phase-15-contract-names-foobarrequest-response-across-modules)

## Bug

- Failing test: pnpm --filter rust-api check:schema-names (a tag names an existing module)
- Expected: every tag is a module folder name or admin- plus one
- Actual: 18 admin-module operations carry the tags admin-accounts, admin-auth, admin-audit and admin-metrics, which name no module: ENG-58 says one tag per module, staff operations admin-<owning module>, and the admin module owns staff accounts, sessions, the audit log and the metrics: admin-accounts, admin-auth, admin-audit, admin-metrics name no module

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-14.15.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (the gate command of the area (pnpm gates:<area>); pnpm format:check (markdown is formatted by hand)); OXB-14.15 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: the 16 admin-module operations on staff auth, accounts, audit and metrics carry the module tag admin; admin-users stays (the users module owns the data); check:schema-names refuses a tag that names no module; orval, check:api:web and the web imports follow
