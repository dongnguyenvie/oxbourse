---
title: RB-4 Port the admin console API to the Rust API
id: RB-4
kind: plan
priority: P1
owner:
specs: [ADM-1, ADM-4, ADM-15, ADM-40, ACC-80, APP-8]
mode: coordinated
planBranch: plan/rb-3
created: 2026-11-07
order: 4
updated: "2026-11-08"
---

# RB-4 Port the admin console API to the Rust API

## Overview

Port the staff side of the Go API to `apps/rust-api`: staff sign-in with password and TOTP, staff accounts
and roles, the audit log, metrics, member search and detail (module `admin`), and the admin operations of
`appconfig` (app settings, legal documents). The admin operations of support, notifications and moderation
are ported with their modules (RB-5, RB-7). Starts after RB-3 (member guard, users providers); runs beside
RB-5 and RB-6.

## Spec

- `apps/specs/specs/boilerplate/admin.md`: sign-in (ADM-1..3), RBAC (ADM-4..7), member search (ADM-8..10),
  member detail (ADM-11..14), API (ADM-15..22), metrics (ADM-40..46).
- `accounts.md` admin accounts (ACC-80..86); `app-settings.md` legal documents (APP-8..14), maintenance
  and app settings (APP-21..30).
- Engineering: ENG-580..599, audit ENG-470 family through `rb_infra_audit`, ENG-567, ENG-570, ENG-441.
- No spec phase: a gap found is written into the spec in the same commit (ENG-531).

## Design

**Crates.** `pnpm gen rust:module admin` → `rb_mod_admin` (domain / app / infra / http);
`rb_mod_admin_port` (created by the first `pnpm gen rust:event` or by hand like `appconfig_port`) holds the
DTOs other modules read: moderation reads (staff names on actions), notifications reads (campaign authors),
audit actor. Registration `crates/app/src/modules/admin.rs`.

**Staff guard.** RB-3.1 put `AdminAuth` and `Guards::bind_admin` in `rb_kernel_http`. RB-4.1 implements the
staff validator (`validate_token.go`: staff JWT with the Go claims, session row, disabled account, TOTP step
done) and binds it; every `/v1/admin` handler of every module takes `AdminAuth` and checks the role with the
Go RBAC table (`model/constants.go` roles → allowed operations, ADM-4..7).

**Audit.** Staff actions write `admin_audit_events` through `rb_infra_audit` (the component on master) with
the Go action names (`admin.create`, `admin.disable`, `admin.enable`, `admin.locked`, …); a provider lets
other modules record actions (support close, campaigns, moderation) like the Go `audit.go` port.

**Reads from other modules** (ENG-567, consumer traits in `admin/src/app`): users directory and member detail
(RB-3.9 providers: real adapters), moderation reads (RB-7.6: no-op `TODO(RB-7.6)`), notifications reads
(RB-5.3: no-op `TODO(RB-5.3)` unless merged), chats / photos / safety counts for metrics (RB-7.x: no-op).

**appconfig admin.** `rb_mod_appconfig` is on master (member side). RB-4.5 adds the four admin operations to
it behind `AdminAuth`, publishing the legal version the auth consent check reads.

**Tables** (goose): `admin_accounts`, `admin_recovery_codes`, `admin_sessions` (+ `totp_last_step` column,
migration `admin_totp_last_step`), `admin_audit_events`, `daily_metrics`; appconfig `app_configs`,
`legal_documents`. Jobs: `admin.metrics.daily` (cron as Go), `admin.metrics.backfill` (once at boot when empty, as
`initial_backfill.go`).

## Sizing

| Unit | Go size | Ops | Tables | Jobs | Phase |
|---|---|---|---|---|---|
| Staff auth: sign-in, refresh, sign-out, me, password, TOTP setup / confirm / verify, staff validator | ~1.4k | 8 (admin-auth) | admin_accounts, admin_sessions, admin_recovery_codes | — | RB-4.1 |
| Staff accounts + audit log + audit provider | ~0.8k | 7 (admin-accounts 6, adminAuditLog) | admin_accounts, admin_audit_events | — | RB-4.2 |
| Metrics | ~0.7k | 1 (adminMetrics) | daily_metrics | admin.metrics.daily, admin.metrics.backfill | RB-4.3 |
| Member search and detail | ~0.5k | 2 (adminUsers, adminUser) | reads users / auth / others | — | RB-4.4 |
| appconfig admin | ~0.4k | 4 (admin-appconfig) | app_configs, legal_documents | — | RB-4.5 |
| Tests A / B / C | — | 22 ops | 7 tables | 2 jobs | RB-4.6..8 |

Waves: RB-4.1 → RB-4.2, RB-4.3, RB-4.4 → RB-4.5 (after RB-4.2: audit provider) → RB-4.6, RB-4.7 → RB-4.8.

## Decisions

- 2026-11-07 (owner brief): staff operations under `/v1/admin`, split by sub-area; mode coordinated on
  `plan/rb-4`; blocked by RB-3.12; runs beside RB-5 and RB-6.
- 2026-11-07: admin operations of support (`admin-support`), notifications (`admin-notifications`) and
  moderation (`admin-moderation`) are ported in RB-5.2, RB-5.5 and RB-7.6 / RB-7.7 with their modules (the code
  lives in those modules in Go); this plan ports tags `admin-auth`, `admin-accounts`, `admin-audit`,
  `admin-metrics`, `admin-users`, `admin-appconfig`.
- 2026-11-07: `AdminAuth` exists from RB-3.1; RB-4.1 binds the validator. Before RB-4.1 merges, a module
  whose admin operations are ported (RB-5) compiles and refuses with 401 (validator unbound), as Go before
  binding.
- 2026-11-07: adapter rule of RB-3 *Decisions* (no-op naming the provider phase, provider replaces its TODOs,
  close phase greps). Parallel phases on `admin` (RB-4.2 / RB-4.3 / RB-4.4) own distinct files and list their
  one-line `mod` / route edits in Notes for the coordinator.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [RB-4.1](./phase-01-module-admin-staff-auth-totp-staff) | Module admin: staff auth, TOTP, staff validator | rust | opus | no | — |
| [RB-4.2](./phase-02-module-admin-staff-accounts-roles-audit) | Module admin: staff accounts, roles, audit log and audit provider | rust | sonnet | no | RB-4.1 |
| [RB-4.3](./phase-03-module-admin-metrics-and-metrics-jobs) | Module admin: metrics and metrics jobs | rust | sonnet | no | RB-4.1 |
| [RB-4.4](./phase-04-module-admin-member-search-and-member) | Module admin: member search and member detail | rust | sonnet | no | RB-4.1 |
| [RB-4.5](./phase-05-module-appconfig-admin-operations-app-settings) | Module appconfig: admin operations (app settings, legal documents) | rust | sonnet | no | RB-4.2 |
| [RB-4.6](./phase-06-tests-a-admin-contract-parity-with) | Tests A: admin contract parity with Go, repositories on Postgres | test | sonnet | no | RB-4.1, RB-4.2, RB-4.3, RB-4.4, RB-4.5, RB-4.9, RB-4.10, RB-4.11, RB-4.12, RB-4.13, RB-4.14 |
| [RB-4.7](./phase-07-tests-b-staff-sign-in-flows) | Tests B: staff sign-in flows, TOTP, audit, metrics jobs | test | sonnet | no | RB-4.1, RB-4.2, RB-4.3, RB-4.4, RB-4.5 |
| [RB-4.8](./phase-08-tests-c-close-rb-4-adapters) | Tests C: close RB-4, adapters, boot, success criteria | test | haiku | no | RB-4.6, RB-4.7, RB-4.15, RB-4.16, RB-4.17 |
| [RB-4.9](./phase-09-fix-admin-metrics-job-kinds-differ) | Fix: Admin metrics job kinds differ from Go | rust | haiku | no | — |
| [RB-4.10](./phase-10-fix-users-admin-directory-and-detail) | Fix: Users admin directory and detail provider for adminUsers | rust | sonnet | no | — |
| [RB-4.11](./phase-11-fix-rb-app-compile-break-in) | Fix: rb_app compile break in moderation_admin adapter | rust | haiku | no | — |
| [RB-4.12](./phase-12-fix-rename-adminusers-query-param-to) | Fix: Rename adminUsers query param to hasOpenReport | rust | haiku | no | — |
| [RB-4.13](./phase-13-fix-align-admin-schemas-with-the) | Fix: Align admin schemas with the Go contract | rust | haiku | no | — |
| [RB-4.14](./phase-14-fix-adminmetrics-repeated-metrics-keys-differ) | Fix: adminMetrics repeated metrics keys differ from Go | rust | sonnet | no | — |
| [RB-4.15](./phase-15-fix-typed-adminusersections-for-adminuser) | Fix: Typed AdminUserSections for adminUser | rust | sonnet | no | — |
| [RB-4.16](./phase-16-fix-support-adapter-reads-the-admin) | Fix: Support adapter reads the admin role table | rust | haiku | no | — |
| [RB-4.17](./phase-17-fix-adminaccounts-totpenabled-follows-totp-enabled) | Fix: adminAccounts totpEnabled follows totp_enabled_at only | rust | haiku | no | — |
<!-- phases:end -->

## Success criteria

- [ ] The 22 operations of tags `admin-auth`, `admin-accounts`, `admin-audit`, `admin-metrics`,
      `admin-users`, `admin-appconfig` are served by `rb_bin_api` equal to Go (`pnpm check:rust-contract`,
      `go_parity`; ADM-15..22).
- [ ] A staff session issued by Go is accepted by Rust and back; TOTP codes and recovery codes verify on both
      (ADM-1..3, ENG-592).
- [x] RBAC: each role reaches exactly the operations Go allows (ADM-4..7). (`rbac_matrix_every_role_and_operation`, admin_http.rs)
- [ ] `admin.metrics.daily` and `admin.metrics.backfill` run on the Rust worker with Go names and schedule;
      audit rows equal Go (ADM-40..46).
- [x] Repositories pass on a goose-migrated Postgres; `pnpm gates:rust` and `pnpm typecheck:all` green. (RB-4.8: rust-api tests 436 passed, 0 failed.)

## Out of scope

- Admin operations of support, notifications, moderation (RB-5, RB-7). The admin web console (unchanged; it
  moves to the Rust contract in RB-2.1).

## Open questions

- None at dispatch.
