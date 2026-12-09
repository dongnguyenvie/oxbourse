---
title: "OXB-6.1 Crate oxb_infra_chain: EVM JSON-RPC client, ERC-20 logs, chain id guard"
id: OXB-6.1
kind: phase
plan: OXB-6
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-1
blocked_by: [OXB-2.9]
specs: [WAL-1]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-6.1 Crate oxb_infra_chain: EVM JSON-RPC client, ERC-20 logs, chain id guard

Plan: [OXB-6](./plan)

## Goal

Client reads blocks, logs and balances and refuses other chain ids.

## Spec

WAL-1; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/infra/chain/` (Cargo.toml, src/lib.rs, client.rs, transport.rs, types.rs, hex.rs)
- Modify: `apps/rust-api/Cargo.lock` (new crate; the workspace globs `crates/infra/*`)

## Steps

1. Create crate `oxb_infra_chain` with a `RpcTransport` trait and an HTTP driver (reqwest, JSON-RPC 2.0).
2. `ChainClient`: `eth_chainId` guard at construction (Sepolia 11155111 only; other ids need `allow_mainnet` and the `mainnet` build feature, WAL-1), `block_number`, `block`, `native_balance`, `erc20_balance`, `transfer_logs` (ERC-20 `Transfer`, optional recipient filter, `removed` logs skipped).

## Acceptance

- [x] Client refuses any chain id but Sepolia (WAL-1); reads blocks, ERC-20 transfer logs and balances.

## Gates

- [x] `pnpm gates:rust`

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: oxb_infra_chain: HTTP JSON-RPC client, Sepolia-only chain id guard (mainnet needs flag + feature), blocks, ERC-20 Transfer logs, balances
