---
title: "OXB-7.19 Fix: Listen key calls refuse the ccxt client's unsigned form"
id: OXB-7.19
kind: phase
plan: OXB-7
status: in-progress
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-19
blocked_by: []
fixes: OXB-7.14
specs: [SPT-1, SPT-4, EXC-22, XAP-30]
created: 2026-12-09
updated: "2026-12-09"
order: 19
started: "2026-12-09"
started_at: "2026-12-09T13:21:23.715Z"
---

# OXB-7.19 Fix: Listen key calls refuse the ccxt client's unsigned form

Plan: [OXB-7](./plan) · found by [OXB-7.14](./phase-14-test-book-property-tests-replay-determinism)

## Bug

- Failing test: packages/compat-contract/tests/compat-contract.test.mjs › user data stream: the ccxt listen key call
- Expected: publicPostUserDataStream() answers { listenKey }
- Actual: XAP-32 requires a ccxt client of the layout to run the user stream, but XAP-35 makes the listen key calls signed requests: the client sends POST/PUT/DELETE /api/v3/userDataStream with the API key header alone (the layout's form), and the compat API answers 400 -1102 'signature' missing, so no ccxt client can open a user stream. Decide in the spec (accept the API-key-header form for listen keys with the TRADE scope, or a documented deviation with a client override) and make the compat API and XAP-35 agree with XAP-32.: 400 {code:-1102, msg:"Mandatory parameter 'signature' was not sent, was empty/null, or malformed."}

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-7.14.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-7.14 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
