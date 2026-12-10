---
title: "OXB-15.8 Wallet chain watch: exchange-sent transfers are not deposits; reorg-stable deposit keys"
id: OXB-15.8
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-15-8
blocked_by: []
specs: [WAL-11, WAL-12, WAL-24, WAL-33, LED-20]
created: 2026-12-10
updated: "2026-12-10"
order: 8
started: "2026-12-10"
finished: "2026-12-10"
minutes: 7
---

# OXB-15.8 Wallet chain watch: exchange-sent transfers are not deposits; reorg-stable deposit keys

Plan: [OXB-15](./plan)

## Goal

Only transfers from outside the exchange are credited, and a reorged deposit re-mined at another position keeps its key and is credited once.

## Spec

WAL-11, WAL-12, WAL-24, WAL-33, LED-20; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P0** `apps/rust-api/crates/modules/wallet/src/app/sweep_job.rs:477-484` sends a gas top-up as a plain ETH transfer from the hot wallet to the member's deposit address; `apps/rust-api/crates/modules/wallet/src/app/chain_watch_job.rs:398-413` records every native transfer to a deposit address as a deposit (only `owners.get(&t.to)` and `succeeded`). Before every ERC-20 sweep the member is credited ETH they never sent (above `min_deposit`, 0.001 ETH seeded) and can withdraw it; WAL-35 reconciliation cannot see it.
- **P1** `apps/rust-api/crates/modules/wallet/src/domain/chain_watch.rs:108-116` keys an ERC-20 deposit `{chain_id}:{tx_hash}:{log_index}` with the block-wide `logIndex` (`apps/rust-api/crates/infra/chain/src/client.rs:347`); `record_deposit` only replaces a `dropped` row. A credited USDT deposit whose block is reorged and whose transaction is re-mined at another position gets a new key and is credited again; the old row only gets `reorged_at`.
- **P2** `apps/rust-api/crates/modules/wallet/src/domain/registry.rs:215-218` accepts any positive confirmation count (the assets HTTP layer up to 10000); WAL-11 caps it at the 64 of the reorg window.

## Expected

Skip transfers whose sender is the hot wallet, a deposit address or a stored sweep transaction (WAL-11, WAL-33); key a log by tx hash and its position within the transaction (or refuse to credit a tx hash with a credited reorged row); cap confirmations at 64.

## Files owned

- Modify: `apps/rust-api/crates/modules/wallet/src/app/chain_watch_job.rs`, `apps/rust-api/crates/modules/wallet/src/domain/{chain_watch,registry}.rs`, `apps/rust-api/crates/modules/wallet/src/infra/chain_watch.rs`, `apps/rust-api/crates/infra/chain/src/client.rs` (log position in tx), `apps/rust-api/crates/modules/assets/src/http/` (confirmations bound), `apps/specs/specs/oxbourse/wallet.md` (WAL-11, WAL-33)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 7m: exchange-sent transfers skipped (hot wallet, deposit address, stored sweep tx); ERC-20 deposit key uses the log position in its tx; confirmations capped at 64 (API, watcher, admin dialog); DB regression test wallet_chain_watch
