---
title: "OXB-2.4 cargo-deny, MSRV, clippy pedantic profile and missing_docs for library crates"
id: OXB-2.4
kind: phase
plan: OXB-2
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.1]
specs: [SEC-10, OSS-6, OSS-7, OSS-8]
created: 2026-12-09
updated: 2026-12-09
order: 4
---

# OXB-2.4 cargo-deny, MSRV, clippy pedantic profile and missing_docs for library crates

Plan: [OXB-2](./plan)

## Goal

`deny.toml`, `rust-version`, workspace lints and a gates:rust step for cargo deny are in place and green.

## Spec

SEC-10, OSS-6, OSS-7, OSS-8; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
