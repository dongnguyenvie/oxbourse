---
title: OXB-3.6 Reconciliation job and ledger metrics
id: OXB-3.6
kind: phase
plan: OXB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-6
blocked_by: [OXB-3.3]
specs: [LED-50, WAL-27, OBS-3]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-3.6 Reconciliation job and ledger metrics

Plan: [OXB-3](./plan)

## Goal

Hourly and on-demand reconciliation records runs and drift, raises the metric and an admin alert.

## Spec

LED-50, WAL-27, OBS-3; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261209170600_ledger_reconciliation.sql` (generator `rust:migration ledger reconciliation`, renamed to a phase-own timestamp), `apps/rust-api/crates/modules/ledger/src/{domain/jobs.rs,domain/reconcile.rs,infra/reconcile.rs,infra/metrics.rs,app/reconcile_job.rs,app/publish_reconciliation_drifted.rs}` (generators `rust:job ledger reconcile --cron`, `rust:event ledger reconciliationDrifted`)
- Modify: `apps/rust-api/crates/modules/ledger/{Cargo.toml,src/lib.rs,src/app/mod.rs,src/domain/mod.rs,src/infra/mod.rs}` (one `mod` line each), `apps/rust-api/crates/modules/ledger_port/{Cargo.toml,src/lib.rs}` (event payload), `apps/rust-api/crates/app/src/metrics.rs` (render the process-wide registry), `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/ledger.md` (LED-50 metric name, LED-53)

## Steps

1. `pnpm gen rust:migration ledger reconciliation`, `pnpm gen rust:job ledger reconcile --cron "5 * * * *"`, `pnpm gen rust:event ledger reconciliationDrifted`.
2. Migration: `ledger_reconciliation_runs` and `ledger_reconciliation_drifts` (no member id).
3. Domain: checks `book_net`, `balance_cache`, `locked_holds`, run status, drift totals; job payload `{ runId? }`.
4. Infra: the checks in one read-only repeatable-read snapshot, run and drift writes, run reads; the reconciliation series in the process-wide Prometheus registry, rendered by `MetricsSet`.
5. Use cases: `run_reconcile` (job), `request_reconciliation` (staff, queues a run), `reconciliation_runs` (page), `reconciliation_run` (with drift); drift publishes `ledger.reconciliationDrifted` in the run's transaction.
6. Spec LED-53.

## Acceptance

- [x] Hourly `ledger.reconcile` and a staff request record a run, check book net, cached balances and locked holds in one snapshot, and never write a ledger table (LED-50, LED-53)
- [x] Drift is stored per check / asset / book / account, raises `oxb_ledger_reconciliation_drift{check,asset,book}`, publishes `ledger.reconciliationDrifted` and logs `alert=ledger_reconciliation_drift`
- [x] A replayed staff job does nothing; a failed run is recorded `failed`

## Gates

- [x] `pnpm gates:rust`

## Notes

- Admin HTTP operations are not in this phase: `adminLedgerReconciliationRuns`, `adminLedgerReconciliationRun`, `adminRunLedgerReconciliation` (XAD-31) need a new `PermissionKey` (kernel `enums.rs`, `packages/core`, admin role grants), outside this phase's files. The use cases they call exist (`UseCases::{request_reconciliation, reconciliation_runs, reconciliation_run}`); OXB-3.10 (or a rust ticket before it) adds them.
- Not yet checked (their owners add a check label): chain balances vs ledger (WAL-27, wallet plan) and engine holds vs ledger holds (engine plans). `RECON_TOLERANCE` belongs to the chain check.
- No staff notification listens to `ledger.reconciliationDrifted` yet (notifications / admin alert owner).
- `Metrics.reconciliation_drift` (`oxb_reconciliation_drift{asset}`, `crates/infra/observability`) is unused; the ledger series replace it, it can be removed by its owner. A process with the worker role only serves no `/metrics` (pre-existing, `run.rs`), so the series show on a process that also serves HTTP or in `single`.
- `pnpm generate` fails at web `api:generate` on the plan branch (orval: unresolved `ReportsSectionData`, `Action`), before this phase; Rust gates do not need it.
- The SQL was not run against Postgres here (fast checks only); OXB-3.11 covers it.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: ledger.reconcile hourly + staff request; checks book_net, balance_cache, locked_holds in one snapshot; runs/drifts tables; oxb_ledger_reconciliation_* metrics; ledger.reconciliationDrifted event; LED-53. Admin ops left (permission key)
