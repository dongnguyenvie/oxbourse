---
title: "RB-4.2 Module admin: staff accounts, roles, audit log and audit provider"
id: RB-4.2
kind: phase
plan: RB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-2
blocked_by: [RB-4.1]
specs: [ACC-80, ADM-5]
created: 2026-11-07
updated: "2026-11-08"
order: 2
started: "2026-11-08"
finished: "2026-11-08"
minutes: 7
---

# RB-4.2 Module admin: staff accounts, roles, audit log and audit provider

Plan: [RB-4](./plan)

## Goal

The six `admin-accounts` operations and `adminAuditLog` are served with the Go rules (last owner, self-disable, invite mail, TOTP reset); staff actions write audit rows with the Go action names; an `AuditProvider` lets other modules record staff actions.

## Spec

ACC-80..86, ADM-4..7, ADM-15..22.

## Files owned

- Create: `apps/rust-api/crates/modules/admin/src/app/{list_accounts,create_account,disable_account,enable_account,reset_totp,set_account_role,list_audit_log,audit,invite_mail}.rs`
- Create: `apps/rust-api/crates/modules/admin/src/http/{admin_accounts,admin_create_account,admin_disable_account,admin_enable_account,admin_reset_totp,admin_set_account_role,admin_audit_log}.rs`
- Create: `apps/rust-api/crates/modules/admin/src/infra/audit_events.rs`

## Go to mirror

- `apps/api/module/admin/biz/{list_accounts,create_account,disable_account,enable_account,reset_totp,set_account_role,list_audit_log,audit}.go`
- `apps/api/module/admin/invite_mail.go`
- `apps/api/module/admin/model/audit.go`
- `apps/api/module/admin/storage/audit_events.go`
- `apps/api/module/admin/transport/http/{admin_accounts,admin_create_account,admin_disable_account,admin_enable_account,admin_reset_totp,admin_set_account_role,admin_audit_log}.go`

## Operations, tables, jobs, events

- Ops: `adminAccounts` GET /v1/admin/accounts, `adminCreateAccount` POST /v1/admin/accounts, `adminDisableAccount` POST /v1/admin/accounts/{id}/disable, `adminEnableAccount` POST /v1/admin/accounts/{id}/enable, `adminResetTotp` POST /v1/admin/accounts/{id}/reset-totp, `adminSetAccountRole` PUT /v1/admin/accounts/{id}/role, `adminAuditLog` GET /v1/admin/audit-log.
- Tables: `admin_accounts`, `admin_audit_events`.
- Audit actions: `admin.create`, `admin.disable`, `admin.enable`, role change and TOTP reset as Go.

## Steps

1. `pnpm gen rust:operation admin …` ×7; disabling revokes the staff sessions in the same transaction as Go.
2. Invite mail through `deps.mail` with the Go template id (exported by `pnpm --filter @repo/email export:rust`).
3. `AuditProvider` (`admin/src/app/audit.rs`): `record(conn, actor, action, target, meta)`; DTO in `admin_port`; the audit log page `{ data, pageInfo }` with the Go filters.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-4` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The seven operations equal Go; audit action names listed in Notes next to Go.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-4` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Shared one-line edits (RB-4.3 / RB-4.4 run beside this phase): `mod` and route lines in `admin/src/{app,http,infra}/mod.rs`; list them here.

- Shared one-line edits outside *Files owned*: `mod` lines and `Components` / `UseCases` fields in `admin/src/app/mod.rs`; seven `routes!` lines and `mod` lines (plus the extra `http/staff_schemas.rs`: `Account`, role choice, `check_uuid`, `AuditPageInfo`) in `admin/src/http/mod.rs`; `mod audit_events; mod staff_accounts;` in `admin/src/infra/mod.rs`; `ACCOUNT_COLUMNS`, `AccountRow`, `account_sql`, `run` made `pub(super)` in `infra/store.rs`; `admin/src/lib.rs` (`Components` wiring, `AdminModule::audit_provider()`); `admin/Cargo.toml` (`rb_infra_mailer`); `Cargo.lock`. Extra file: `infra/staff_accounts.rs` (the `StaffRepository` impl; separate traits `StaffRepository` / `AuditLogRepository` so the shared `Repository` trait is untouched for RB-4.3 / RB-4.4). `admin_port` gets the `StaffAction` DTO only; a port crate holds DTOs (ENG-583), so the `AuditProvider` trait (`record(&mut Tx, StaffAction)`, in a transaction as Go) lives in `admin/src/app/audit.rs` and `AdminModule::audit_provider()` returns it. Consumers declare their own interface and get an `rb_app` adapter in RB-5 / RB-7; no consumer is wired here.
- Audit actions, Rust = Go (`model/audit.go`): `admin.create` (after `{role}`), `admin.disable` (before / after `{status}`), `admin.enable` (before / after `{status}`), `admin.role_set` (before / after `{role}`), `admin.totp_reset` (no states), `permission_denied` (after `{operation, required}`, written by `UseCases::require` on a refused call); entity type `AdminAccount`, entity id the target account.
- Deviation: `adminAuditLog` inlines `pageInfo` (`AuditPageInfo`) like `adminSupportRequests`, because two `PageInfo` schemas fail `check:schema-names`; `check:rust-contract` lists no difference for this phase's operations (its 12 differences belong to other modules). A shared `PageInfo` in `rb_kernel_http` would fix all three.
- Tests needed (all `#[ignore]` stubs next to the code):
  - http: `admin/src/http/admin_*.rs` (seven files), contract and problem codes per operation (403 `PERMISSION_REQUIRED`, 409 `EMAIL_IN_USE` / `SELF_CHANGE` / `LAST_ADMIN`, 422).
  - repo: `infra/staff_accounts.rs` (disable and reset-totp revoke sessions in the transaction; reset-totp deletes recovery codes), `infra/audit_events.rs` (filters, `id desc` keyset, actor email join), `app/audit.rs` (`AuditRecorder` columns, rollback with the transaction).
  - unit: `app/audit.rs` (`require` writes `permission_denied`), the app use cases (last admin, self-change, mail failure keeps the account with `inviteEmailQueued=false`, cursor key `ID`).


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 7m: seven admin account/audit operations equal Go; AuditProvider in admin app (StaffAction DTO in admin_port); gates green after merging plan/rb-3
