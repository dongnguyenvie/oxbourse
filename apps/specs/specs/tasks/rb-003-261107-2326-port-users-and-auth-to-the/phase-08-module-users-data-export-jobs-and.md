---
title: "RB-3.8 Module users: data export jobs and operations"
id: RB-3.8
kind: phase
plan: RB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-8
blocked_by: [RB-3.7]
specs: [ACC-140]
created: 2026-11-07
updated: "2026-11-08"
order: 8
started: "2026-11-08"
finished: "2026-11-08"
minutes: 4
---

# RB-3.8 Module users: data export jobs and operations

Plan: [RB-3](./plan)

## Goal

`requestDataExport`, `myDataExport`, `downloadDataExport` are served; `users.build-data-export` builds the archive from the users / auth data and every module exporter (no-op adapters for modules not ported), stores it through `deps.storage` and mails the member; `users.export-expiry` (hourly) removes expired archives.

## Spec

ACC-140..145; ENG-588; ENG-570.

## Files owned

- Create: `apps/rust-api/crates/modules/users/src/app/{exports,request_data_export,my_data_export,download_data_export,build_data_export,export_expiry}.rs`
- Create: `apps/rust-api/crates/modules/users/src/http/{request_data_export,my_data_export,download_data_export}.rs`
- Create: `apps/rust-api/crates/modules/users/src/infra/data_exports.rs`
- Create: `apps/rust-api/crates/app/src/adapters/users_exports.rs` (one exporter slot per module: chats TODO(RB-7.5), photos TODO(RB-7.3), safety TODO(RB-7.2), subscriptions TODO(RB-7.8), notifications TODO(RB-5.3))
- Modify: `apps/rust-api/crates/modules/users/src/{lib.rs,domain/jobs.rs}` (two job lines; RB-3.7 is merged first)

## Go to mirror

- `apps/api/module/users/biz/{request_data_export,my_data_export,download_data_export,build_data_export,export_expiry,member_files}.go`
- `apps/api/module/users/storage/data_exports.go`
- `apps/api/module/users/transport/http/{request_data_export,my_data_export,download_data_export}.go`
- `apps/api/internal/app/adapters_users.go` (Exports wiring)

## Operations, tables, jobs, events

- Ops: `requestDataExport` POST /v1/me/data-exports, `myDataExport` GET /v1/me/data-exports/latest, `downloadDataExport` POST /v1/me/data-exports/{id}/download.
- Jobs: `users.build-data-export`, `users.export-expiry` (cron `0 * * * *`).
- Tables: `data_exports`.

## Steps

1. `pnpm gen rust:operation` ×3; `pnpm gen rust:job users build-data-export` and `export-expiry --cron "0 * * * *"`.
2. Archive format, file names inside it, storage key and presigned download TTL exactly as Go (a client and support rely on them).
3. `Exports` consumer trait in `users/src/app/exports.rs`; the adapter file holds one no-op slot per module naming its phase.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-3` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The three operations equal Go; archive layout and storage keys are listed in Notes next to the Go source lines.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-3` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Shared edits outside *Files owned* (all additive): `users/src/app/mod.rs` (mod and `pub use` lines, `exports_repo` / `mail` / `public_web_url` fields of `UseCases` / `Components`), `users/src/app/ports.rs` (`Consumers.exports`), `users/src/infra/mod.rs` (mod + `PgDataExports`), `users/src/http/mod.rs` (3 route lines, generator), `users/Cargo.toml` (`rb_infra_mailer`, `zip`), workspace `Cargo.toml` (`zip =7.2.0`, default-features off, `deflate`: widely used, already in the cargo cache, pure Rust zip writer), `crates/app/Cargo.toml` (`serde_json`), `app/src/adapters/mod.rs` and `app/src/modules/users.rs` (the `UsersExports` slot). Job files are `build_data_export.rs` / `export_expiry.rs` (the generator's `_job` suffix dropped, as the ticket names them).
- Go source lines mirrored: archive `biz/build_data_export.go` (README.txt text, key `exports/<userId>/<exportId>.zip`, `application/zip`); files `biz/member_files.go` (`account.json`, `consents.json`, `photos/photos.json` + bodies, `messages.json`, `blocks_reports_made.json` {blocks, reports} with `firstName` / `aboutFirstName`, `subscriptions.json`); JSON indented 2 spaces, README first. 24 h cooldown, 7 d TTL, 5 min presign (`model/constants.go`). Job payload `{exportId}`, dedupe id `users.build-data-export:<id>`, 3 attempts; `users.export-expiry` hourly, 200 per run.
- Differences from Go: the archive is written with `ObjectStore::put` (Go presigns a PUT and calls it over HTTP). `account.json` identities and `consents.json` are read by SQL on `identities` / `consents` in `infra/data_exports.rs` because `Accounts` has no read yet (RB-3.6 may add one; then move the two reads behind it). Times are formatted like Go (RFC 3339, trailing zeros trimmed).
- Adapter `users_exports.rs`: neutral values with `TODO(RB-7.3)` photos, `TODO(RB-7.5)` messages, `TODO(RB-7.2)` safety, `TODO(RB-7.8)` subscriptions, `TODO(RB-5.3)` notifications (no slot in the Go trait yet).
- `pnpm check:rust-contract` reports 7 differences, none in this phase (the three operations, `DataExport` and `DataExportOutputBody` match): all are RB-3.7's `deleteAccount` / `restoreAccount` schemas (`AccountDeletionBody` vs `AccountDeletion`, `RestoredSession`, nullable `reason`, `DeviceInput`).
- No spec lines added (ACC-140..145 already describe the behaviour).
- Tests needed (stubs next to the code): unit `app/request_data_export.rs` cooldown / retryAt / enqueue; unit `app/download_data_export.rs` not found / expired / not ready / presign 5 min; job `app/build_data_export.rs` archive layout, READY + mail, no-op unless PENDING, FAILED on the last attempt; unit `go_time`; job `app/export_expiry.rs`; repo `infra/data_exports.rs`; http `http/{request,my,download}_data_export.rs`.


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 4m: Three export operations, users.build-data-export and users.export-expiry jobs, repo, UsersExports no-op adapter; contract of the three ops equals Go
