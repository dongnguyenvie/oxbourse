---
title: "OXB-6 On-chain wallet on Sepolia: deposits, withdrawals, signer"
id: OXB-6
kind: plan
priority: P1
owner:
specs: [WAL-0, WAL-10, WAL-20, WAL-30]
mode: coordinated
planBranch:
created: 2026-12-09
order: 6
---

# OXB-6 On-chain wallet on Sepolia: deposits, withdrawals, signer

## Overview

Deposits to HD addresses with confirmations and reorg handling, withdrawals with holds, approval, idempotent signing and nonces, sweeps and hot/cold, all through a signer interface.

## Spec

Spec: `apps/specs/specs/oxbourse/` — WAL-0, WAL-10, WAL-20, WAL-30 and the rules each phase lists.

## Design

<!-- Modules, models, operations, screens; which generators run. When several designs are real,
     2–3 options with trade-offs and the one chosen. Link the architecture docs, do not repeat them. -->

## Sizing

<!-- Size first, then the phases: list the units of work (modules, screens, operations, docs) with a
     rough size each; one phase = one unit a worker finishes in one sitting (one module or one
     vertical slice, not two). The phase count follows from this list, not from a fixed number. Note
     which units can run in parallel (waves of 3–4 workers) and which phase builds the generators and
     checks the others use. -->

## Decisions

- Sepolia only (WAL-1); mock signer in repo, real keys only in an external signer (WAL-30, SEC-5).

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-6.1](./phase-01-crate-oxb-infra-chain-evm-json) | Crate oxb_infra_chain: EVM JSON-RPC client, ERC-20 logs, chain id guard | rust | sonnet | no | OXB-2.9 |
| [OXB-6.2](./phase-02-crate-oxb-infra-signer-signer-trait) | Crate oxb_infra_signer: Signer trait, mock driver, remote driver | rust | opus | no | OXB-2.9 |
| [OXB-6.3](./phase-03-hd-deposit-addresses-from-xpub) | HD deposit addresses from xpub | rust | opus | no | OXB-3.2 |
| [OXB-6.4](./phase-04-chain-watcher-deposits-confirmations-reorg-window) | Chain watcher: deposits, confirmations, reorg window, crediting | rust | opus | no | OXB-6.1, OXB-6.3, OXB-3.4 |
| [OXB-6.5](./phase-05-withdrawals-request-checks-whitelist-hold-approval) | Withdrawals: request, checks, whitelist, hold, approval states | rust | opus | no | OXB-3.3 |
| [OXB-6.6](./phase-06-withdrawal-signing-path-nonce-allocator-signed) | Withdrawal signing path: nonce allocator, signed tx stored before broadcast, confirm | rust | opus | no | OXB-6.2, OXB-6.5, OXB-6.1 |
| [OXB-6.7](./phase-07-sweeps-with-gas-top-up-and) | Sweeps with gas top-up and hot/cold limits | rust | opus | no | OXB-6.2, OXB-6.4 |
| [OXB-6.8](./phase-08-chain-reconciliation-liabilities-vs-hot-cold) | Chain reconciliation: liabilities vs hot, cold and unswept balances | rust | sonnet | no | OXB-6.4, OXB-3.6 |
| [OXB-6.9](./phase-09-web-deposit-and-withdraw-screens-with) | Web: deposit and withdraw screens with OTP step-up | web | sonnet | no | OXB-6.3, OXB-6.5 |
| [OXB-6.10](./phase-10-admin-withdrawals-queue-with-four-eyes) | Admin: withdrawals queue with four-eyes | web | sonnet | no | OXB-6.5 |
| [OXB-6.11](./phase-11-test-anvil-end-to-end-deposit) | Test: Anvil end-to-end deposit, withdraw, reorg | test | opus | no | OXB-6.1, OXB-6.2, OXB-6.3, OXB-6.4, OXB-6.5, OXB-6.6, OXB-6.7, OXB-6.8, OXB-6.9, OXB-6.10, OXB-6.12 |
| [OXB-6.12](./phase-12-fix-native-transfer-gas-from-eth) | Fix: Native transfer gas from eth_estimateGas, not a fixed 21000 | rust | haiku | no | — |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-
