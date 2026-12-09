---
title: "OXB-14.35 Fix: seed reads MM_MEMBER_ID through the typed Config"
id: OXB-14.35
kind: phase
plan: OXB-14
status: todo
area: rust
model: haiku
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
fixes: OXB-14.31
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-10
updated: 2026-12-10
order: 35
---

# OXB-14.35 Fix: seed reads MM_MEMBER_ID through the typed Config

Plan: [OXB-14](./plan) · found by [OXB-14.31](./phase-31-test-regressions-for-the-p0-and)

## Bug

- Failing test: oxb_kernel_config tests::seed_reads_mm_member_id_through_config (ignored until the fix)
- Expected: no std::env::var of a Config variable outside crates/kernel/config
- Actual: The seed CLI reads MM_MEMBER_ID with std::env::var (apps/rust-api/crates/bins/cli/src/seed.rs:130), so a market-maker member id set only in .env is ignored and the PAP-12 funds are skipped; read it through the typed Config (cfg.mm_bot) like the bot does: bins/cli/src/seed.rs reads MM_MEMBER_ID directly

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-14.31.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-14.31 reruns the tests -->

## Notes

## Log
