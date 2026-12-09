---
title: "RB-7.7 Module moderation B: staff queues, claims, flags, reports"
id: RB-7.7
kind: phase
plan: RB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-7
blocked_by: [RB-7.6]
specs: [MOD-12]
created: 2026-11-07
updated: "2026-11-08"
order: 7
started: "2026-11-08"
finished: "2026-11-08"
minutes: 7
---

# RB-7.7 Module moderation B: staff queues, claims, flags, reports

Plan: [RB-7](./plan)

## Goal

The staff queue operations (claim, release, counts, flags, dismiss, reports, report detail, resolve) are served over the safety moderation reads, and `moderation.sweep-claims` releases stale claims as Go.

## Spec

MOD-12..15, MOD-16..35 (resolve paths); ENG-588.

## Files owned

- Create: `apps/rust-api/crates/modules/moderation/src/app/{claim_item,release_item,claims,queue_counts,flag_queue,flags,dismiss_flag,report_queue,reports,reports_section,report_case,resolve_report,sweep_claims}.rs`
- Create: `apps/rust-api/crates/modules/moderation/src/http/{admin_claim_queue_item,admin_release_queue_item,admin_moderation_queue_counts,admin_flag_queue,admin_dismiss_flag,admin_report_queue,admin_report,admin_resolve_report,sections}.rs`
- Create: `apps/rust-api/crates/modules/moderation/src/infra/{moderation_claims,queue_totals}.rs`
- Modify: `apps/rust-api/crates/modules/moderation/src/{lib.rs,domain/jobs.rs}` (job)

## Go to mirror

- `apps/api/module/moderation/biz/{claim_item,release_item,claims,queue_counts,flag_queue,flags,dismiss_flag,report_queue,reports,reports_section,report_case,resolve_report,sweep_claims}.go`
- `apps/api/module/moderation/storage/{moderation_claims,queue_totals}.go`
- `apps/api/module/moderation/transport/http/{admin_claim_queue_item,admin_release_queue_item,admin_moderation_queue_counts,admin_flag_queue,admin_dismiss_flag,admin_report_queue,admin_report,admin_resolve_report,sections}.go`
- `apps/api/module/safety/moderation_reads.go`

## Operations, tables, jobs, events

- Ops: `adminClaimQueueItem` POST /v1/admin/moderation/claims, `adminReleaseQueueItem` POST /v1/admin/moderation/claims/release, `adminModerationQueueCounts` GET /v1/admin/moderation/counts, `adminFlagQueue` GET /v1/admin/moderation/flags, `adminDismissFlag` POST /v1/admin/moderation/flags/{id}/dismiss, `adminReportQueue` GET /v1/admin/moderation/reports, `adminReport` GET /v1/admin/moderation/reports/{id}, `adminResolveReport` POST /v1/admin/moderation/reports/{id}/resolve.
- Tables: `moderation_claims` (+ safety tables through the provider).
- Jobs: `moderation.sweep-claims` (cron as Go).

## Steps

1. Operations ×8 (`admin-moderation`, `AdminAuth`); `pnpm gen rust:job moderation sweep-claims --cron "<Go spec>"`.
2. Claim TTL and queue sections as Go; resolve calls the RB-7.6 action path.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-7` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The eight operations equal Go; claim TTL listed in Notes.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-7` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Claim TTL: 30 minutes (`CLAIM_TTL`); `moderation.sweep-claims` deletes expired claims on the Go cron. `take_claim` is one upsert statement.
- Resolving a report: `adminResolveReport` dismisses (lifting the auto-hide when no open report is left) or sanctions through `act_closing`, which closes every open report of the target as ACTIONED and drops their claims in the decision's transaction. The `evidence.view` audit row is best effort (`record_quietly`).
- Outside Files owned: `crates/app/src/adapters/{moderation_reports,moderation_safety,admin_users}.rs` (the widened `Reports` / `Flags` consumers and the member page "reports" section), `crates/app/src/modules/{mod,moderation}.rs` (shared `moderation_consumers`), `apps/rust-api/Cargo.lock`, `moderation/Cargo.toml` (`rb_infra_storage` for signed evidence URLs). `app` cannot depend on `rb_mod_safety_port` (check:structure), so the adapters map the port rows with local macros.
- `pnpm check:rust-contract`: the 19 remaining differences belong to other modules (campaigns, metrics, support, users, push tokens, audit); none concerns moderation.
- Tests needed: unit `assert_free` (CLAIMED with holder email); repo `take_claim` upsert / `sweep_claims`; http the 8 operations by permission (report:resolve, flag:review, report:read, evidence:read, sanction permission); job `sweep-claims`; unit `admin_resolve_report` (NOTE_REQUIRED, ACTION_REQUIRED, ALREADY_RESOLVED, claim conflict).


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 7m: 8 admin moderation operations, claims and sweep-claims job, report sections and adapters
