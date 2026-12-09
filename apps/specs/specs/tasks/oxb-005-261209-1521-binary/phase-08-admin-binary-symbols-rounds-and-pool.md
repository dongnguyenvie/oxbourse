---
title: "OXB-5.8 Admin: binary symbols, rounds and pool P&L"
id: OXB-5.8
kind: phase
plan: OXB-5
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-8
blocked_by: [OXB-5.5]
specs: [XAD-20, XAD-10]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
---

# OXB-5.8 Admin: binary symbols, rounds and pool P&L

Plan: [OXB-5](./plan)

## Goal

Staff edit symbols and browse rounds and pool P&L.

## Spec

XAD-20, XAD-10; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `modules/binary` staff operations (app/admin_binary.rs, infra/admin.rs, http/admin_*.rs), `apps/web` feature `admin-binary`, view and page `admin/binary`.
- Modify: permission `exchange:binary_write` (core enum and RBAC, Rust enum, admin_port), spec admin.md and trading-admin.md (XAD-23..25), admin nav, Orval tags, EN and VI keys.

## Steps

1. Permission, Rust operations (`adminBinarySymbols`, `adminUpdateBinarySymbol`, `adminBinaryRounds`, `adminBinaryPool`), spec rules, regenerate openapi and Orval, then the admin page with symbols, rounds and pool tabs.

## Acceptance

- [x] Symbols editable by `exchange:binary_write` (audited), rounds and pool P&L readable with `metrics:read`.

## Gates

- [x] `pnpm gates:web` and `pnpm gates:rust` green <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

- OXB-5.5 was not merged into the plan branch when this ran; the staff operations are self-contained in `modules/binary` and do not use its operations.
- The mockup has no Binary symbols screen (only a disabled sidebar entry), so the page follows the existing admin tables.
- Audit action is `binary_symbol_update`; a symbol edit applies to rounds that open later.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: Admin binary symbols (edit payout, limits, exposure, enable; audited, exchange:binary_write), rounds browser and pool P&L: Rust ops, openapi/Orval, admin page EN/VI
