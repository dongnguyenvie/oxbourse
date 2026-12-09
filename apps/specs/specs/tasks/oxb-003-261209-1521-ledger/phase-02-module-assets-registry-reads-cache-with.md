---
title: "OXB-3.2 Module assets: registry reads, cache with assets.changed event, seed of ETH, USDT, USDC, BTC"
id: OXB-3.2
kind: phase
plan: OXB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-2
blocked_by: [OXB-3.1]
specs: [WAL-2, WAL-3, WAL-4, WAL-6]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 32
---

# OXB-3.2 Module assets: registry reads, cache with assets.changed event, seed of ETH, USDT, USDC, BTC

Plan: [OXB-3](./plan)

## Goal

Registry operations and seed exist; other modules read assets through assets_port.

## Spec

WAL-2, WAL-3, WAL-4, WAL-6; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `crates/modules/assets`, `crates/modules/assets_port`, `crates/app/src/modules/assets.rs`, `migrations/20261209170100_assets_seed_assets.sql`
- Modify: `crates/app/src/modules/mod.rs`, `crates/app/Cargo.toml`, `Cargo.lock` (registration), `specs/oxbourse/wallet.md` (WAL-7)

## Steps

1. `pnpm gen rust:module assets`, `rust:event assets changed`, `rust:operation` listAssets and getAsset, `rust:migration assets seed_assets`.
2. Registry reads, cache with `assets.changed` listener, `AssetsReader` in assets_port, seed migration, WAL-7 in the spec.

## Acceptance

- [x] Reads, cache invalidation and seed exist; other modules read through assets_port.

## Gates

- [x] `pnpm gates:rust`

## Notes

- The ticket body was an empty template; scope taken from the title and WAL-2..6.
- Rust: gates ran on 1.99.1 (the plan's rust-version); `cargo-deny` had to be installed on this machine. `crates/app` registration files merged with OXB-3.3's ledger lines.
- Seed migration has ETH + native Sepolia network and the four assets; USDT/USDC networks need the config contract address and are left to staff (OXB-3.9) or a dev seed. Admin writes will call `publish_changed`.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 32m: assets module: registry reads, cache dropped by assets.changed, AssetsReader port, seed of ETH/USDT/USDC/BTC (+ETH Sepolia network), WAL-7
