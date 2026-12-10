---
title: OXB-15 Code review round 2
description: Review of master after plans OXB-1 to OXB-12 and the round 1 fixes; what is good, what is systemic, counts by severity, owner decisions.
---

# OXB-15 Code review round 2

Scope: `origin/master` at `44fa1344` (every plan OXB-1 to OXB-12 and the round 1 fixes OXB-14), with
the focus on code added since round 1: wallet (OXB-6), futures v1 and v2 (OXB-8, OXB-10), copy trading
(OXB-9), faucet (OXB-11), more index sources (OXB-12), binary and paper, and the OXB-14 refactors.
Seven areas: structure, money safety, API contract, web (with the OXB-13 demo flows), style, security,
spec vs code. Every finding was checked in the code before it became a ticket; the file:line evidence,
the expected behaviour and the rule are in the phases of [OXB-15](./plan).

## Counts

| Severity | Findings | Meaning |
|---|---|---|
| P0 | 5 | money or security bug |
| P1 | 25 | correctness or contract (any broken demo flow) |
| P2 | 46 | consistency or structure |
| P3 | 19 | style |

P0:

- A futures order whose append fails or whose ack is lost releases its hold; the stored command still
  fills, the projector cannot post it and stops the shard's settlement (OXB-15.1; the spot fix of
  OXB-14.1 was not carried to futures).
- A liquidation episode stays `in_flight` forever after one error between the decision and the append,
  or a missed order end: the member is never liquidated again until a restart (OXB-15.2).
- One ADL row (null shard and seq) makes the copy mirror's fill query fail to decode: the lead's later
  closes are never copied (OXB-15.6).
- The sweep's gas top-up (hot wallet → deposit address) is credited to the member as an ETH deposit
  (OXB-15.8).
- Binary exposure is shared by the real and paper books: free paper stakes let real exposure pass the
  house cap without bound (OXB-15.13).

P1:

- Futures: no sweeper for stale `pending` orders (15.1); margin at fill can be below the leverage the
  order was held for (15.4); cross funding payers never pay from `available` (15.3); a late mark step
  skips a whole funding interval (15.3); two fired reduce-only orders can flip a one-way position (15.4).
- Copy trading: failed closes are never retried (15.6); a detached wallet pays profit share again
  (15.7); suspending a portfolio does not stop copying (15.7).
- Wallet: reorged ERC-20 deposits can be credited twice (15.8); withdrawal gas is never posted, so
  reconciliation drifts after the first withdrawal (15.9); no staff operation for a stuck withdrawal
  (15.9); `UNTRADED_DEPOSIT` is always raised (15.10).
- Staff calls denied in wallet, faucet and support write no audit row (15.12); no rate limit on
  futures, binary and copy-desk order operations (15.16).
- A future-dated feed tick freezes a source price in the index (15.14); the market-maker quotes
  nothing after a restart (15.15).
- Web demo flows: spot price shown 100× (15.17); futures chart empty, no open orders or cancel, no nav
  link (15.18); the lead desk crashes once the lead holds a position and members cannot apply as a lead
  (15.19); admin shows cross positions as isolated (15.21).
- Contract: four copytrading admin operation ids are PascalCase and all 32 copytrading operations list
  no problem response (15.23).

Demo flows (OXB-13): sign-up and onboarding, faucet top-up, transfer, binary and "withdrawal blocked
while the faucet is on" (server refuses first with 403 `WITHDRAWALS_DISABLED_DEMO`; the web disables
the button and says why) work end to end by reading. Spot works but shows the wrong price; futures and
copy (lead side) are broken as listed.

Tests: `cargo test --workspace` on a freshly migrated `TEST_DATABASE_URL`: 980 passed, 0 failed,
163 ignored (147 generated "test ticket" stubs with no ticket id, OXB-15.32). Gates: every
`check:*` script passes, `openapi.yaml` regenerates byte for byte, `pnpm --filter web check-types`,
`check:api:web` and `check:i18n` (1619 keys, EN/VI parity) pass.

## What is good

- The pure engines are deterministic and integer: the risk engine (`oxb_engine_risk`) uses checked
  i128 and `BTreeMap` only, rounds as EXC-11 says (bankruptcy, funding, partial liquidation), and the
  index core is a pure weighted median with outlier, quorum and breaker rules that replay on the grid.
- Apply-once markers everywhere money moves on a schedule: funding and ADL (`ON CONFLICT DO NOTHING`
  in the posting transaction), binary settlement (`FOR UPDATE SKIP LOCKED`, status guard, ledger key
  per order), copy profit share (unique period index, high-water mark only rises, CHECK constraints).
- Futures decisions are recorded with their marks before their commands (RSK-54); the projector parks
  permanent refusals with a staff alert instead of looping.
- Wallet signing: bytes, hash and nonce stored under the row and nonce locks before sending; the remote
  signer builds the transaction itself and refuses high-`s` or non-recovering signatures; production
  config refuses the mock signer, the test xpub and the faucet.
- Copy follow limits hold under races (advisory lock + `FOR UPDATE` + partial unique index), and copy
  plans are replay-safe (plan written with its margin move).
- Web: Orval everywhere, no literal UI text, BigInt money in wallet, faucet and binary, careful
  idempotency keys in wallet and faucet, SEC-9 step-up dialog on withdrawals.

## What is systemic

- **Fixes not carried to sibling modules.** Round 1 fixed the unknown-append hold (spot), wrapped
  single answers and per-operation problem responses (spot), the idempotency-key renewal (web spot)
  and the audited staff check; futures, copytrading, wallet, faucet and binary still have the old
  shape (OXB-15.1, .12, .18, .23 to .25). A round-1 fix should name the other modules with the same
  pattern, or land as a shared helper.
- **`oxb_app` adapters are the new module boundary leak.** The owner decided `oxb_app` is wiring
  only, but copytrading's adapters run SQL on five futures tables, `users` and `copy_wallets`, and
  hold a posting rule and the close loop; `check:structure` does not scan `crates/app`, so nothing
  stops it (OXB-15.26).
- **Failure paths and recovery of long-running loops.** The happy paths are careful; what happens
  after one error is not: liquidation `in_flight`, the funding grid point, the binary advance job, the
  copy close and the max-loss pass all stop or skip silently (15.2, .3, .6, .13).
- **Gates check less than the rules say.** `check:schema-names` misses operation-id case, the admin
  path, response names and missing problem responses; `check:structure` misses `crates/app` and
  `app → infra`; `check:docs` misses non-existent paths (15.25, .26, .28, .30).
- **Helpers copied per module.** `default_first` ×11, the `Idempotency-Key` parser ×5, `member_id` ×6,
  the require-and-audit block ×8 (15.12, .27).
- **Plans left open.** OXB-2.13, OXB-8.7, OXB-9.10 and OXB-12.7 are still `blocked`, and OXB-13.1 waits
  on OXB-12.7; OXB-8.7's note lists work (risk loop, triggers, re-hold) that has since landed. The owner
  should close or re-scope them before the demo video.

## Decisions for the owner

1. **Margin at fill (OXB-15.4)**: cap the opening lots of a fill at what its hold covers, or re-admit
   an order (and a fired trigger) when the position it was held against changes.
2. **ENG-582 (OXB-15.28)**: keep "use cases reach the database through a repository trait" (then
   about 80 files in four modules move) or allow infra free functions inside a use case transaction.
3. **PAP-2 / PAP-4 (OXB-15.29, withdrawn)**: withdraw the paper shards and `DEMO_MODE` rules in favour of the
   faucet design, or plan them.
4. **Faucet credits after the faucet (OXB-15.11)**: keep faucet-granted balances non-withdrawable
   forever, or accept that switching the flag off makes them withdrawable.
5. **Copy suspension (OXB-15.7)**: suspension detaches every wallet (taking the detach share), or only
   stops new copies while the lead's reducing fills are still mirrored.
