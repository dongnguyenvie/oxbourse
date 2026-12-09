---
title: "OXB-2.1 Secrets: .gitignore patterns, env example audit, gitleaks allowlist of the public test mnemonic"
id: OXB-2.1
kind: phase
plan: OXB-2
status: todo
area: infra
model: haiku
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.1]
specs: [SEC-1, SEC-2, SEC-4]
created: 2026-12-09
updated: 2026-12-09
order: 1
---

# OXB-2.1 Secrets: .gitignore patterns, env example audit, gitleaks allowlist of the public test mnemonic

Plan: [OXB-2](./plan)

## Goal

`.gitignore` covers SEC-1, every env example holds fake values, and `gitleaks dir .` / `gitleaks git .` are clean.

## Spec

SEC-1, SEC-2, SEC-4; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: `pnpm gates:infra`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
