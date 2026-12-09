---
title: "RB-5.2 Module support: member requests, screenshots, staff queue, support mail"
id: RB-5.2
kind: phase
plan: RB-5
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-5-2
blocked_by: [RB-5.1]
specs: [APP-15]
created: 2026-11-07
updated: "2026-11-08"
order: 2
started: "2026-11-08"
finished: "2026-11-08"
minutes: 9
---

# RB-5.2 Module support: member requests, screenshots, staff queue, support mail

Plan: [RB-5](./plan)

## Goal

`rb_mod_support` serves the three `support` and three `admin-support` operations with the Go rules; screenshots go through the files provider; `support.mail` sends the Go mails.

## Spec

APP-15..20; ADM-4..7 (staff RBAC); ENG-567.

## Files owned

- Create: `apps/rust-api/crates/modules/support/**` (`pnpm gen rust:module support`)
- Create: `apps/rust-api/crates/app/src/modules/support.rs`
- Create: `apps/rust-api/crates/app/src/adapters/support_files.rs`, `apps/rust-api/crates/app/src/adapters/support_users.rs`, `apps/rust-api/crates/app/src/adapters/support_admin.rs` (audit: real when RB-4.2 is on the base, else no-op TODO(RB-4.2))

## Go to mirror

- `apps/api/module/support/model/{constants,errors,jobs,support_request}.go`
- `apps/api/module/support/biz/{submit_request,create_screenshot_upload,confirm_screenshot_upload,list_requests,get_request,close_request,mails,reader,deps}.go`
- `apps/api/module/support/storage/{store,support_requests}.go`
- `apps/api/module/support/transport/http/*.go`
- `apps/api/module/support/module.go`

## Operations, tables, jobs, events

- Ops: `submitSupportRequest` POST /v1/support-requests, `createSupportScreenshotUpload` POST /v1/support-requests/screenshots, `confirmSupportScreenshotUpload` POST /v1/support-requests/screenshots/{id}/confirm, `adminSupportRequests` GET /v1/admin/support-requests, `adminSupportRequest` GET /v1/admin/support-requests/{id}, `adminCloseSupportRequest` POST /v1/admin/support-requests/{id}/close.
- Tables: `support_requests`.
- Jobs: `support.mail`.

## Steps

1. `pnpm gen rust:module support`; `pnpm gen rust:operation support …` ×6 (admin ones with tag `admin-support` and `AdminAuth`); `pnpm gen rust:job support mail`.
2. Member reads through the users `support_reads` provider (RB-3.9); screenshots through `FilesProvider`.
3. Mails (team notification, member confirmation) with the Go template ids.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-5` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The six operations equal Go in `check:rust-contract`.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-5` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

Additive edits outside the files owned: `crates/app/src/modules/mod.rs` (`mod support;` already wired by the generator, registration passes `Providers`), `crates/app/Cargo.toml` (`rb_mod_support`), `crates/app/src/adapters/mod.rs` (three `mod` / `pub use` lines), `Cargo.lock`. Port types are re-exported from `rb_mod_support` (`FileRef`, `PresignRequest`, `UploadRef`, `SupportMember`) so `rb_app` needs no `*_port` dependency (ENG-581).

Deviations from Go:
- `optional_member` validates the whole session through the guards; Go only parses the token.
- The audit of a denied permission that Go writes is skipped; the close audit is written in its own transaction and a failure is logged, as Go ignores it.
- `SupportAdmin` (staff adapter) holds the Go role table for `support:read` / `support:reply`: `// TODO(RB-4.1)` replace with the admin module's provider.
- Schemas `SupportStatusChoice`, `SupportLocaleChoice`, `SupportPageInfo` are named apart to avoid component-name collisions (`check:schema-names`); `pageInfo` is inlined with the same shape as Go's `PageInfo`.

Tests needed (all `#[ignore = "test ticket: ..."]` stubs sit next to the code):
- unit, `app/submit_support_request.rs`: EMAIL_REQUIRED signed out, INVALID_EMAIL, message 10..2000 trimmed, INVALID_ATTACHMENT (anonymous, wrong feature, already attached), file released on insert failure, mails queued.
- unit, `app/create_support_screenshot_upload.rs`, `confirm_support_screenshot_upload.rs`: SUPPORT_SCREENSHOT presign and confirm; other feature refused.
- unit, `app/admin_support_requests.rs`: SAFETY first then oldest first, cursor across the groups, INVALID_CURSOR, filters, totalCount.
- unit, `app/admin_support_request.rs`, `admin_close_support_request.rs`: 404, ALREADY_CLOSED, NOTE_REQUIRED, NO_RECIPIENT, reply mail queued, audit written, concurrent close.
- repo, `infra/mod.rs`: create/find/list_group/count/close against Postgres.
- http, `http/*.rs`: each of the 6 operations' contract, 201 on submit and presign, 429 + Retry-After on the sixth submit in 24 h, 403 PERMISSION_REQUIRED, 401 without a token.
- job, `app/mail_job.rs`: `support.mail` renders the Go templates and retries on a send error.


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 9m: Support module: 3 support + 3 admin-support operations, support.mail job, files/users/staff adapters; contract equals Go; tests are ignored stubs
