---
title: OXB-14.37 wallet and faucet read the asset registry through a port
id: OXB-14.37
kind: phase
plan: OXB-14
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P2
owner:
branch:
blocked_by: []
specs: [ENG-567, ENG-583]
created: 2026-12-10
updated: 2026-12-10
order: 37
---

# OXB-14.37 wallet and faucet read the asset registry through a port

Plan: [OXB-14](./plan)

## Goal

`oxb_mod_wallet` and `oxb_mod_faucet` no longer query `assets` / `asset_networks` with sqlx; each declares the asset lookup it needs in its own `app/` and `oxb_app` adapts the assets module, and their lines leave `TABLE_EXCEPTIONS` in `tools/check_structure/check-structure.mjs`.

## Spec

ENG-567, ENG-581, ENG-583. Found merging master into plan/oxb-14: master's wallet plan reads the asset registry directly (chain_watch, deposits, recon, sweeps, withdrawal_send, infra/mod.rs; faucet infra/mod.rs).

## Files owned

- Modify: `apps/rust-api/crates/modules/wallet/src/**`, `apps/rust-api/crates/modules/faucet/src/**`, `apps/rust-api/crates/modules/assets_port/src/**`, `apps/rust-api/crates/app/src/adapters/{wallet_*,faucet_*}.rs`, `apps/rust-api/tools/check_structure/check-structure.mjs` (the three exception lines)

## Steps

1. Per module, a consumer trait in `app/` for the asset and network fields it reads; DTOs in `assets_port`.
2. Adapters in `oxb_app` over the assets module.
3. Replace the sqlx joins; drop the exception lines.

## Acceptance

- [ ] `node apps/rust-api/tools/check_structure/check-structure.mjs` passes without the wallet and faucet exceptions
- [ ] wallet and faucet behaviour unchanged

## Gates

- [ ] `pnpm gates:rust`

## Notes

## Log
