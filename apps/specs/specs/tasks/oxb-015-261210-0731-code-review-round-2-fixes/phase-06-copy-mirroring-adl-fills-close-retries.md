---
title: "OXB-15.6 Copy mirroring: ADL fills, close retries, max-loss pass, leverage failures"
id: OXB-15.6
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-15-6
blocked_by: []
specs: [CPY-11, CPY-12, CPY-13, CPY-14, CPY-18, CPY-20, CPY-26, CPY-28, RSK-50, RSK-52]
created: 2026-12-10
updated: "2026-12-10"
order: 6
started: "2026-12-10"
finished: "2026-12-10"
minutes: 17
---

# OXB-15.6 Copy mirroring: ADL fills, close retries, max-loss pass, leverage failures

Plan: [OXB-15](./plan)

## Goal

The mirroring engine keeps following a lead after an ADL, retries closes until the wallet is flat, checks max loss on every wallet, and never opens a copy at the wrong leverage.

## Spec

CPY-11, CPY-12, CPY-13, CPY-14, CPY-18, CPY-20, CPY-26, CPY-28, RSK-50, RSK-52; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P0** Migration `apps/rust-api/migrations/20261210150000_futures_trade_sides.sql:7-21` makes `shard`, `seq`, `event_index` NULL on ADL rows. `apps/rust-api/crates/app/src/adapters/copytrading_mirror.rs:392-402` (`lead_fills`) selects them (`LEFT JOIN c ON c.shard = t.shard … AND (c.shard IS NULL OR …)` always matches a NULL shard) and `FillRow` (`:354-357`) decodes them as non-optional `i32`/`i64`. After the lead is auto-deleveraged once, every `fan_out` of that portfolio fails at decode every 50 ms (only logged): the lead's later closes are never copied and copiers keep leveraged positions the lead closed.
- **P1** `copytrading_mirror.rs:270` keys a close `copy-close:{account}:{symbol}:{size}`; futures `repeat` returns the existing order for a known key (`apps/rust-api/crates/modules/futures/src/app/place_futures_order.rs:258-277`). `check_max_loss` (`apps/rust-api/crates/modules/copytrading/src/app/mirror.rs:954-960`) closes only on the `active → stopped` change, `housekeep` (`:969-983`) never looks at `stopped` wallets, `close_when_flat` (`:1001`) only waits. A reduce-only market close cancelled on a thin book leaves the stopped wallet's position forever; an unfollow with `closePositions: true` resends the same key and stays `unfollowing` forever.
- **P2** `apps/rust-api/crates/modules/copytrading/src/infra/mirrors.rs:252-253` `wallets_in` orders by `updated_at, id LIMIT 1000` and `check_max_loss` never changes `updated_at`: the 2 s max-loss pass checks the same 1,000 wallets forever (CPY-28).
- **P2** `mirror.rs:857-866` records a `set_leverage` error and places the opening order anyway, at the previous leverage with margin sized at the new one (CPY-12). `copytrading_mirror.rs:436` takes `MAX(brackets.max_leverage)`, not the tier for the order's notional (RSK-50).
- **P2** `mirror.rs:395-404` reads the lead balance and leverage at fan-out time for up to 200 fills; after a backlog every copy is sized on today's balance. CPY-11 says "at fill time": fix the code or state fan-out time in CPY-27.

## Expected

ADL rows leave the cursor stream (`t.adl_key IS NULL`) and apply to the lead position as reducing fills under their own key; housekeeping resends closes for `stopped`/`unfollowing` wallets that hold positions, with an attempt number in the key; the max-loss pass pages with a cursor; a failed leverage change skips the opening copy (recorded `failed`); the bracket tier is chosen by notional.

## Files owned

- Modify: `apps/rust-api/crates/app/src/adapters/copytrading_mirror.rs`, `apps/rust-api/crates/modules/copytrading/src/app/mirror.rs`, `apps/rust-api/crates/modules/copytrading/src/infra/mirrors.rs`, `apps/specs/specs/oxbourse/copy-trading.md` (CPY-13, CPY-20, CPY-27)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).
- [ ] Finding 5 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 17m: ADL rows leave the cursor stream and apply once as reducing fills (adl:<adlKey>, copy_mirror_adl_fills); housekeeping resends closes of stopped/unfollowing wallets with an attempt number; max-loss and housekeeping passes page by id; refused leverage change fails the copy without opening; copy leverage capped by the bracket of the notional; CPY-11/27 state lead equity at fan-out time
