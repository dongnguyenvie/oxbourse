---
title: "OXB-8.6 Funding: premium sampling, rate, payments"
id: OXB-8.6
kind: phase
plan: OXB-8
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-6
blocked_by: [OXB-8.2]
specs: [RSK-30, RSK-31, RSK-32, RSK-33]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-8.6 Funding: premium sampling, rate, payments

Plan: [OXB-8](./plan)

## Goal

Funding posts every 8 h with idempotent keys.

## Spec

RSK-30, RSK-31, RSK-32, RSK-33; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/risk/src/funding.rs`,
  `apps/rust-api/crates/app/src/funding/mod.rs`
- Modify: `apps/rust-api/crates/engines/risk/src/lib.rs`, `apps/rust-api/crates/engines/risk/Cargo.toml`
  (comment), `apps/rust-api/crates/app/src/lib.rs`, `apps/rust-api/crates/app/Cargo.toml`
  (`oxb_mod_ledger_port`, `uuid`), `apps/specs/specs/oxbourse/futures.md` (RSK-31, RSK-33)

## Steps

1. Base: `origin/task/oxb-8-2` with `origin/task/oxb-8-3` merged (conflict in the risk `lib.rs`
   resolved; both phases had written an RSK-6, the mark mechanics row is renumbered RSK-8).
2. `oxb_engine_risk::funding`: `FundingConfig`, `premium`, `PremiumSampler` (minute samples, close
   at the funding time, estimate), `funding_payments` (payer ⌈⌉ capped at margin, receiver ⌊⌋),
   `funding_residual`, `Isolated::apply_funding`.
3. `oxb_app::funding`: `FundingFeed::on_mark` over the mark log, `settle`, `FundingEvent` on
   `evt.funding_<symbol>.0` id `funding.<SYMBOL>.<fundingTime>`, `FundingLog` (append, latest,
   history), `FundingDecoder` (ledger entries), `run_funding` over a `FundingPositions` trait.
4. Spec: RSK-31 (rounding, ledger accounts and keys), RSK-33 (mechanics).

## Acceptance

- [x] Rate = clamp(P + clamp(I − P, ±0.05 %), ±0.75 %) on the average of minute premium samples,
      integer 10⁻⁸ (RSK-30, RSK-33).
- [x] Payments longs ↔ shorts, rounded against the payer, residual to the insurance fund, one
      balanced ledger entry per position (RSK-31).
- [x] One event per (symbol, funding time), stored once; no mark at the funding time → skipped and
      recorded (RSK-31, RSK-33).
- [x] History and next-rate estimate available to the operation of OXB-8.7 (RSK-32).

## Gates

- [x] `pnpm gates:rust`

## Notes

- Outside the owned files: the merge renumbered the mark mechanics rule RSK-6 → RSK-8 in
  `futures.md`, `market-data.md` (MKD-23), `crates/app/src/mark/mod.rs` and
  `crates/engines/risk/src/{lib,mark}.rs` (OXB-8.3's margin brackets keep RSK-6).
- For OXB-8.7: `run_funding` is not wired into the risk service; it needs a `FundingPositions`
  over the risk state, which adds each payment to the margin (`Isolated::apply_funding`) and
  rebuilds margins from the funding log after a crash; register `FundingDecoder` with a
  ledger-writer per `evt.funding_<symbol>.0`; serve `fundingRates` from `FundingLog::history` and
  `FundingFeed::estimate`. The payments post to the member's `futures` / `locked` account as the
  isolated margin: confirm it matches how OXB-8.4/8.5 hold position margin in the ledger.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: oxb_engine_risk funding: FundingConfig, premium, PremiumSampler (minute samples, 8h close, estimate), funding_payments (payer ceil capped at margin, receiver floor), residual to insurance, Isolated::apply_funding; oxb_app::funding: FundingFeed over the mark log, settle, FundingEvent on evt.funding_<symbol>.0 once per (symbol, fundingTime), FundingLog history, FundingDecoder ledger entries, run_funding over FundingPositions (not wired, 8.7); spec RSK-31, RSK-33
