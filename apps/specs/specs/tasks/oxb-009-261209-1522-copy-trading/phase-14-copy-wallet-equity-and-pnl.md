---
title: OXB-9.14 Copy wallet equity and PnL
id: OXB-9.14
kind: phase
plan: OXB-9
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: oxb-9-14
blocked_by: [OXB-9.7]
specs: [CPY-76, XUI-20, XUI-21]
created: 2026-12-09
updated: "2026-12-10"
order: 14
started: "2026-12-10"
finished: "2026-12-10"
minutes: 54
---

# OXB-9.14 Copy wallet equity and PnL

Plan: [OXB-9](./plan)

## Goal

The copy wallet read model serves equity, realized and unrealized PnL, ROI and profit shares paid (integer minor units) on listMyCopyWallets and getMyCopyWallet, and /app/copy/me shows them; the lead dashboard shows the portfolio's moderationReason.

## Spec

CPY-76 (new), XUI-20, XUI-21 (amended).

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `app/get_my_copy_wallet.rs`, `http/get_my_copy_wallet.rs` (copytrading)
- Modify: copytrading `domain/copy_wallet.rs`, `app/copy_wallet.rs`, `infra/*`, `http/copy_wallet_schemas.rs`, the `CopyAccounts` adapter in `crates/app`, `copy-trading.md`, `trading-web.md`, `my-copies-panel.vue`, `lead-desk-panel.vue`, EN/VI locales

## Steps

1. Spec CPY-76 and the XUI-20/21 changes.
2. `domain::copy_wallet::performance` with unit tests; `CopyAccounts::held` (locked and unrealized at the marks) in the ledger adapter.
3. `CopyWallet` gains margin, unrealizedPnl, equity, realizedPnl, roiBps, profitSharesPaid; `listMyCopyWallets`, `getMyCopyWallet` and the follow, unfollow and update answers fill them.
4. `pnpm generate`; My copies cards show them (EN, VI); the lead dashboard shows `moderationReason`.

## Acceptance

- [ ] The wallet serves the CPY-76 fields; unit tests of the equity math pass.
- [ ] `/app/copy/me` shows them; the lead dashboard shows the moderation reason.

## Gates

- [ ] `pnpm gates:rust`, `pnpm gates:web`, `pnpm check:api:web`, `pnpm lint:spec`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 54m: CPY-76 equity/PnL on listMyCopyWallets+getMyCopyWallet; moderationReason shown on lead dashboard; fixed two ENG-582 imports from 9.7
