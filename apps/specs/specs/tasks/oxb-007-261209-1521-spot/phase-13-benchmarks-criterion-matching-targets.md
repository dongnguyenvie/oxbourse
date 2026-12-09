---
title: "OXB-7.13 Benchmarks: criterion matching targets"
id: OXB-7.13
kind: phase
plan: OXB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-13
blocked_by: [OXB-7.2]
specs: [SPT-22, EXC-27]
created: 2026-12-09
updated: "2026-12-09"
order: 13
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-7.13 Benchmarks: criterion matching targets

Plan: [OXB-7](./plan)

## Goal

cargo bench meets EXC-27 or records the gap.

## Spec

SPT-22, EXC-27; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/matching/benches/matching.rs`
- Modify: `apps/rust-api/Cargo.toml` (criterion pin), `apps/rust-api/crates/engines/matching/Cargo.toml` (dev-dependency, `[[bench]]`), `apps/rust-api/Cargo.lock`

## Steps

1. Pin `criterion =0.8.2` (no default features) in the workspace and add it as a dev-dependency of `oxb_engine_matching`.
2. Write `benches/matching.rs`: groups place-resting, cancel, match-IOC and a 50/30/20 mix on a seeded 10 k-order book, then a gate that times every command of the mix and exits non-zero below 80 % of the EXC-27 targets (200 k orders/s, p99 ≤ 1 ms).

## Acceptance

- [x] `cargo bench -p oxb_engine_matching --bench matching` runs the groups and prints the EXC-27 gate line.

## Gates

- [x] `pnpm gates:rust` green.
<!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

Local run (Apple M4, not the 8-core x86 reference): ~12 M commands/s on the mix, p99 209 ns per command; both targets met with wide margin. Re-run on reference hardware for the recorded figure. Run a single group with `cargo bench -p oxb_engine_matching --bench matching -- <filter>` (the `--bench matching` flag keeps the lib harness from seeing criterion flags).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: criterion matching benches (place, cancel, match, mix) with EXC-27 80% gate
