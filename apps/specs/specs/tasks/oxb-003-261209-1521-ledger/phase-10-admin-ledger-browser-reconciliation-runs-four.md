---
title: "OXB-3.10 Admin: ledger browser, reconciliation runs, four-eyes adjustments"
id: OXB-3.10
kind: phase
plan: OXB-3
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-10
blocked_by: [OXB-3.5, OXB-3.6]
specs: [XAD-31, XAD-33, XAD-34, XAD-1, LED-50]
created: 2026-12-09
updated: "2026-12-09"
order: 10
started: "2026-12-09"
finished: "2026-12-09"
minutes: 13
---

# OXB-3.10 Admin: ledger browser, reconciliation runs, four-eyes adjustments

Plan: [OXB-3](./plan)

## Goal

Staff read balances and entries, run reconciliation and create adjustments approved by a second staff member.

## Spec

XAD-31, with the rules it lacked written in the same commit: XAD-33 (read and reconciliation) and
XAD-34 (four-eyes adjustment); XAD-1 keys `exchange:ledger_read` / `exchange:ledger_adjust`.

## Files owned

<!-- Full-stack by coordinator decision: the admin operations did not exist (OXB-3.6 left them). -->

- Create: `apps/rust-api/migrations/20261209170700_ledger_adjustments.sql`;
  `crates/modules/ledger/src/domain/adjustment.rs`, `infra/adjustments.rs`, `app/audit.rs`,
  `app/admin_{request,approve,reject}_ledger_adjustment.rs`, `app/admin_ledger_adjustments.rs`,
  `app/admin_run_reconciliation.rs`, `http/admin_*.rs` (9 operations), `http/admin_schemas.rs`;
  `crates/app/src/adapters/ledger_admin.rs`; `apps/web/app/features/admin-ledger/**`,
  `apps/web/app/pages/admin/ledger.vue`, `apps/web/app/views/admin/ledger/**`.
- Modify: ledger `lib.rs`, `Cargo.toml`, `app/mod.rs`, `domain/mod.rs`, `infra/mod.rs`,
  `http/mod.rs`, `http/list_balances.rs` / `list_ledger_entries.rs` (page constructors);
  `crates/app/src/modules/ledger.rs`, `adapters/mod.rs`; `kernel/core` `enums.rs` / `codes.rs`;
  `admin_port` role table; users `registry.rs`; `packages/core` permission enum, rbac, error codes;
  web `routes.ts`, `nav-icons.ts`, `nuxt.config.ts`, `orval.config.ts` (`admin-ledger` tag),
  `en.json` / `vi.json`; `trading-admin.md`.

## Steps

1. `pnpm gen rust:migration ledger adjustments`; nine `pnpm gen rust:operation ledger admin…`;
   `pnpm gen web:admin-page ledger --permission EXCHANGE_LEDGER_READ --icon BookOpenCheck`.
2. Permissions `exchange:ledger_read` / `.adjust` (admin role), codes `FOUR_EYES_REQUIRED`,
   `ADJUSTMENT_DECIDED`, in `packages/core` and the Rust mirrors.
3. Ledger staff operations (tag `admin-ledger`): `adminLedgerBalances`, `adminLedgerEntries`,
   `adminReconciliationRuns`, `adminReconciliationRun`, `adminRunReconciliation`,
   `adminLedgerAdjustments`, `adminRequestLedgerAdjustment`, `adminApproveLedgerAdjustment`,
   `adminRejectLedgerAdjustment`; permission check with `permission_denied` audit, every write
   audit-logged through the admin `AuditProvider` adapter (ENG-583).
4. `pnpm generate`; web page `/admin/ledger` with tabs Member, Reconciliation, Adjustments.

## Acceptance

- [x] Staff with `exchange:ledger_read` read a member's balances and postings, runs and drift.
- [x] `exchange:ledger_adjust` queues a run now and requests adjustments; a second staff member
      approves (one balanced `adjustment` entry, LED-3) or rejects; the requester cannot (403).
- [x] Every write audit-logged; EN and VI keys for every string.

## Gates

- [x] `pnpm gates:rust`, `pnpm gates:web`, `check:schema-names`, `check:enums`, `check:user-data`,
      `lint:spec` (0 duplicates).

## Notes

- Admin screens show amounts in minor units and asset ids (no asset code / scale): the console has
  no admin assets read yet (OXB-3.9 is blocked on that API); swap in codes when it lands.
- The audit-log action list (`features/admin-audit/admin-audit-actions.ts`) does not list the new
  `ledger.*` actions; the log shows their raw value until a follow-up adds labels.
- Tests (four-eyes rules, approval posting, HTTP contract) are `#[ignore]` stubs for OXB-3.11.
- The migration needs `pnpm --filter rust-api db:migrate` on a database (not run here, no DB).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 13m: Rust admin-ledger ops (balances, entries, reconciliation runs/drift/run-now, four-eyes adjustment request/approve/reject, audit-logged), exchange:ledger_read/adjust keys, adjustments migration, /admin/ledger page with EN/VI; XAD-33/34 in spec
