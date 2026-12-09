---
title: "OXB-2.14 Bump dependencies flagged by cargo-deny (rsa, rustls 0.21 via aws-sdk-s3, zip, lettre, serde_json) and drop their deny.toml ignores"
id: OXB-2.14
kind: phase
plan: OXB-2
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-2-14
blocked_by: []
specs: [SEC-1, OSS-1, EXC-21, OBS-1]
created: 2026-12-09
updated: "2026-12-09"
order: 14
started: "2026-12-09"
finished: "2026-12-09"
minutes: 16
---

# OXB-2.14 Bump dependencies flagged by cargo-deny (rsa, rustls 0.21 via aws-sdk-s3, zip, lettre, serde_json) and drop their deny.toml ignores

Plan: [OXB-2](./plan)

## Goal

<!-- One or two sentences: the state of the repo when this phase is done. -->

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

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

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 16m: rsa 0.10.0, zip 9.9.0, lettre 0.11.25, serde_json 1.0.157, aws-sdk-s3 1.164.0 (drops rustls 0.21, hyper 0.14, h2 0.3); 25 deny.toml ignores removed; gates:rust green
