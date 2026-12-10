---
title: "OXB-14.45 Fix: demo leftovers: remove the chat push path and unused no-op providers"
id: OXB-14.45
kind: phase
plan: OXB-14
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-45
blocked_by: []
fixes: OXB-14.26
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-10
updated: "2026-12-10"
order: 45
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-14.45 Fix: demo leftovers: remove the chat push path and unused no-op providers

Plan: [OXB-14](./plan) · found by [OXB-14.26](./phase-26-demo-leftovers-from-the-oxb-1)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: <!-- what the spec / test expects -->
- Actual: demo leftovers: remove the chat push path and unused no-op providers

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-14.26.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-14.26 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: removed the whole push send side (type, provider, port crate, job, gate, receipts, text, deep links, preferences with their operations, web toggle and table), the Chats port, NoChats, NoBlocks and the push member read; kept NoSanctions (ACC-70, ACC-71) and NoTrades (WAL-26); NTF-1/13/14/16-18 and WEB-44a withdrawn
