---
title: "OXB-15.7 Copy wallets: detached wallets pay no more share, suspension stops copying, sweeps wait for in-flight copies"
id: OXB-15.7
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-7
blocked_by: [OXB-15.6]
specs: [CPY-14, CPY-27, CPY-28, CPY-33, CPY-50]
created: 2026-12-10
updated: "2026-12-10"
order: 7
started: "2026-12-10"
finished: "2026-12-10"
minutes: 4
---

# OXB-15.7 Copy wallets: detached wallets pay no more share, suspension stops copying, sweeps wait for in-flight copies

Plan: [OXB-15](./plan)

## Goal

A wallet's profit share is taken at most as CPY-33 says, a suspended portfolio stops copying, and no sweep takes margin a copy in flight needs.

## Owner decision (2026-12-10)

Suspending a lead stops new copies, but the lead's reducing and closing fills are still mirrored to existing copies; there is no mass detach.

## Spec

CPY-14, CPY-27, CPY-28, CPY-33, CPY-50; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/copytrading/src/app/unfollow_lead_trader.rs:37-56` accepts any wallet not `closed` (`infra/copy_wallets.rs` `open_wallet_for_update`: `status <> 'closed'`) and with `closePositions: true` and positions open sets `Unfollowing`, including from `detached`; `close_wallet` (`:91`) tests the current status; `settle_profit_shares_job.rs:62-64` settles `Unfollowing` wallets. Unfollow `false` (detach share taken), then unfollow `true`: the daily job charges shares on post-detach profit and the close takes another `close-<id>` share. CPY-33: "a detached wallet pays no further share and its close takes none".
- **P1** `apps/rust-api/crates/modules/copytrading/src/app/moderate_portfolio.rs:72-76` only sets the portfolio status (`:17`: "the copier side of it lands with the mirroring engine", no ticket); `infra/mirrors.rs:21-25` fans out every portfolio and filters only `w.status = 'active'` (`:166`). A suspended lead's fills keep being mirrored and wallets keep paying daily shares to it (CPY-50).
- **P2** The batch commits the margin move in `prepare_batch` (`mirror.rs:684`) then places orders without the wallet lock; `apps/rust-api/crates/app/src/adapters/copytrading_ledger_accounts.rs:154` `refund` calls `sweep_free` with no flat/pending check, from the daily settlement and from unfollow. A settlement between commit and placement sweeps the margin back and the copy fails (CPY-27).

## Expected

A detached wallet keeps `detached` (or settlement skips it when a `detach-<id>` period exists); suspension detaches the wallets (taking the detach share) or fan-out skips suspended portfolios and moves their wallets out of `active`, as CPY-50 is amended; sweeps skip wallets with a pending copy plan or take the copier lock.

## Files owned

- Modify: `apps/rust-api/crates/modules/copytrading/src/app/{unfollow_lead_trader,moderate_portfolio,settle_profit_shares_job}.rs`, `apps/rust-api/crates/modules/copytrading/src/infra/copy_wallets.rs`, `apps/rust-api/crates/modules/copytrading/src/infra/mirrors.rs` (`mirrored_portfolios`, fan-out filter), `apps/rust-api/crates/app/src/adapters/copytrading_ledger_accounts.rs`, `apps/specs/specs/oxbourse/copy-trading.md` (CPY-33, CPY-50)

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
- 2026-12-10 in-progress → done (Dong Nguyen) in 4m: Detached wallets stay detached on a second unfollow (no daily or close share); a suspended portfolio fans out only the reducing part of lead fills (no new copies, closes still mirrored, no detach, CPY-50 amended); no refund or profit-share sweep while a copy is in flight (daily settlement retries, unfollow waits as unfollowing). 3 DB tests fail before, pass after.
