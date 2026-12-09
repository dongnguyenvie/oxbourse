---
title: "OXB-2.8 Crate oxb_kernel_money: minor units, Decimal prices, rounding modes, and the TS money helpers"
id: OXB-2.8
kind: phase
plan: OXB-2
status: todo
area: core
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.1]
specs: [EXC-10, EXC-11, EXC-12, LED-52]
created: 2026-12-09
updated: 2026-12-09
order: 8
---

# OXB-2.8 Crate oxb_kernel_money: minor units, Decimal prices, rounding modes, and the TS money helpers

Plan: [OXB-2](./plan)

## Goal

Money types with explicit rounding and round-trip tests exist in Rust and `packages/core`; float arithmetic is denied in their crate.

## Spec

EXC-10, EXC-11, EXC-12, LED-52; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create:
- Modify:

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: `pnpm gates:core`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
