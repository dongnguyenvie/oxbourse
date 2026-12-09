---
title: "OXB-2.8 Crate oxb_kernel_money: minor units, Decimal prices, rounding modes, and the TS money helpers"
id: OXB-2.8
kind: phase
plan: OXB-2
status: done
area: core
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-8
blocked_by: [OXB-1.1]
specs: [EXC-10, EXC-11, EXC-12, LED-52]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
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

- Create: `apps/rust-api/crates/kernel/money/**` (crate `oxb_kernel_money`), `packages/core/src/lib/money.ts`
- Modify: `apps/rust-api/Cargo.toml` (workspace dep `rust_decimal`, shared root file), `apps/rust-api/Cargo.lock`, `packages/core/src/lib/index.ts`, `apps/specs/specs/oxbourse/exchange.md` (EXC-12), `apps/specs/specs/oxbourse/ledger.md` (LED-52)

## Steps

1. No generator covers a kernel crate: hand-write `crates/kernel/money` (`Amount` i128 minor units with checked ops and string serde, `Scale` ≤ 36, `Rounding` Up/Down with the EXC-11 constants, `Rounded` with remainder, `Price::on_tick` / `snap`, `to_display` / `from_display`), `#![deny(clippy::float_arithmetic)]`.
2. `packages/core` `money.ts`: bigint helpers mirroring the crate (`parseMinor`, `formatMinor`, `toDisplay`, `fromDisplay` with optional `Rounding`, `isOnTick`); no decimal dependency added.
3. Spec EXC-12 and LED-52 name the helpers.

## Acceptance

- [x] `cargo clippy -p oxb_kernel_money -- -D warnings` clean; float arithmetic denied in the crate.
- [x] `@repo/core` exports the money helpers; `fromDisplay(toDisplay(m, s), s) === m` by construction.

## Gates

- [x] `pnpm gates:core`

## Notes

- Round-trip and rounding tests are left to the test phase OXB-2.13 (ENG-441: tests only in test tickets).
- `rust_decimal =1.40.0` added to the shared workspace `[workspace.dependencies]`; merge conflicts there are additive.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: oxb_kernel_money (Amount i128, Scale, Rounding, Price on tick, display round-trip, float_arithmetic denied) and @repo/core money.ts bigint helpers; spec EXC-12, LED-52
