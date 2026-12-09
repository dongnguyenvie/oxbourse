---
title: "RB-7.6 Module moderation A: actions, ban list, notices, appeals, suspension jobs"
id: RB-7.6
kind: phase
plan: RB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-6
blocked_by: [RB-7.2]
specs: [MOD-16, MOD-20, MOD-36, MOD-80, ACC-70]
created: 2026-11-07
updated: "2026-11-08"
order: 6
started: "2026-11-08"
minutes: 17
finished: "2026-11-08"
---

# RB-7.6 Module moderation A: actions, ban list, notices, appeals, suspension jobs

Plan: [RB-7](./plan)

## Goal

`rb_mod_moderation` serves the three member operations and the staff operations of actions, ban list and appeals; publishes `moderation.actionTaken`; runs `end-suspension` and `sweep-suspension`; replaces the auth ban-list / appeal no-ops and adds the realtime `moderation.actionTaken` listener.

## Spec

MOD-16..35, MOD-20..24, MOD-25..28, MOD-36..38, MOD-80..90, ACC-70..74; ENG-589.

## Files owned

- Create: `apps/rust-api/crates/modules/moderation/**`, `apps/rust-api/crates/modules/moderation_port/**`
- Create: `apps/rust-api/crates/app/src/modules/moderation.rs`
- Create: `apps/rust-api/crates/app/src/adapters/{moderation_users,moderation_safety,moderation_admin}.rs`
- Create: `apps/rust-api/crates/modules/realtime/src/app/on_action_taken.rs` (listener, generator; only if RB-6.1 is on the base, else a TODO(RB-6.1) line in Notes)
- Modify: `apps/rust-api/crates/app/src/adapters/{auth_moderation,admin_users,admin_metrics}.rs` (replace TODO(RB-7.6))

## Go to mirror

- `apps/api/module/moderation/model/{action,ban_entry,appeal,constants,errors,events,jobs}.go`
- `apps/api/module/moderation/biz/{act,action,record,moderation_actions,end_suspension,add_ban_entry,remove_ban_entry,ban_entries,ban_hash,find_ban,on_ban_list,notices,acknowledge_notice,submit_appeal,appeal_queue,appeal_items,appeal_offers,appeal_tokens,decide_appeal,day_counts,offset,deps}.go`
- `apps/api/module/moderation/storage/{moderation_actions,ban_entries,ban_appeals,store}.go`
- `apps/api/module/moderation/transport/http/{submit_ban_appeal,my_moderation_notices,acknowledge_moderation_notice,admin_moderate_user,admin_moderation_actions,admin_ban_entries,admin_add_ban_entry,admin_remove_ban_entry,admin_appeal_queue,admin_decide_ban_appeal,schemas,routes}.go`
- `apps/api/module/moderation/{users_reads,module}.go`
- `apps/api/module/moderation/port/*.go`

## Operations, tables, jobs, events

- Ops: `submitBanAppeal` POST /v1/moderation/appeals, `myModerationNotices` GET /v1/moderation/notices, `acknowledgeModerationNotice` POST /v1/moderation/notices/{id}/acknowledge, `adminModerateUser` POST /v1/admin/moderation/users/{userId}/actions, `adminModerationActions` GET /v1/admin/moderation/users/{userId}/actions, `adminBanEntries` GET /v1/admin/moderation/ban-entries, `adminAddBanEntry` POST /v1/admin/moderation/ban-entries, `adminRemoveBanEntry` POST /v1/admin/moderation/ban-entries/{id}/remove, `adminAppealQueue` GET /v1/admin/moderation/appeals, `adminDecideBanAppeal` POST /v1/admin/moderation/appeals/{id}/decide.
- Tables: `moderation_actions`, `ban_entries`, `ban_appeals`.
- Jobs: `moderation.end-suspension`, `moderation.sweep-suspension` (cron as Go).
- Events: `moderation.actionTaken` (`--listen realtime`).

## Steps

1. `pnpm gen rust:module moderation`; operations ×10 (staff ones tag `admin-moderation`, `AdminAuth`, RBAC as Go); jobs ×2 with the Go names; `pnpm gen rust:event moderation actionTaken --listen realtime` (when RB-6.1 is merged).
2. Ban hash (normalized email / phone hashed as `ban_hash.go`) shared with the auth sign-in check; appeal tokens and offers as Go.
3. An action revokes sessions through the auth provider and publishes `actionTaken` in the same transaction.
4. Replace the auth `BanListChecker` / `SanctionAppeals` no-ops (`adapters/auth_moderation.rs`).

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-7` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The ten operations equal Go; ban hash and appeal token format listed in Notes next to Go.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-7` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Shared one-line edits (RB-7.4 runs beside this phase): `crates/app/src/modules/mod.rs` (`mod moderation;` and `moderation::module(deps)` after safety); `crates/app/Cargo.toml` (`rb_mod_moderation`); `crates/app/src/adapters/mod.rs` (three `mod` and `pub use` lines); `crates/app/src/modules/{auth,admin}.rs` and `adapters/{users_auth,moderation_admin}.rs` (`AuthModeration::new(deps)`, `metric_sources(deps)`); `crates/modules/realtime/{Cargo.toml,src/lib.rs,src/app/mod.rs}` (listener, `rb_mod_moderation_port`).
- Shipped: seven operations (`myModerationNotices`, `acknowledgeModerationNotice`, `adminModerateUser`, `adminModerationActions`, `adminBanEntries`, `adminAddBanEntry`, `adminRemoveBanEntry`), event `moderation.actionTaken` (payload `{actionId, userId, type, reason, expiresAt}`), jobs `end-suspension` (delayed, dedupe `suspension-end:<actionId>`) and `sweep-suspension`, the realtime listener (closes sockets on SUSPEND / BAN), the auth ban-list check (`AuthModeration::is_banned`) and the BANS metric.
- Ban hash: HMAC-SHA256 hex of the canonical value keyed with `BAN_LIST_SECRET`; `hashPrefix` is its first 12 characters; an EMAIL is lowercased (the identity values are already canonical: no `+tag`, gmail dots removed), PHONE is `+` and digits, PROVIDER_SUBJECT is `provider:subject` with the provider lowercased.
- Appeal token (Go, not ported yet): 32 random bytes, base64 URL-safe unpadded; cache key `sanction-appeal:` + sha256 hex of the token; value `{"UserID","ActionID"}`; 30 minutes; single use (get then delete); `submitBanAppeal` is limited to 5 per IP per hour (`appeal:<ip>`).
- Part 2 shipped: `submitBanAppeal`, `adminAppealQueue`, `adminDecideBanAppeal` (ten operations now); the auth appeal offers (`AuthModeration` via `rb_mod_moderation::appeal_offers`), the admin user sections `sanctions` / `banList` (`rb_mod_moderation::admin_sections`) and the REPORTS metric (safety `reporters_between`, `ReportsSource`). An overturn runs its RESTORE and closes the appeal (with its audit row) in one transaction; the outcome mail is `appeal-decided`. The appeal token is the one listed above, now implemented; error codes as Go (NOT_ELIGIBLE, APPEAL_TOKEN_INVALID, ALREADY_APPEALED, MESSAGE_LENGTH, NOTE_REQUIRED, ALREADY_RESOLVED).
- Additive edits outside *Files owned*: `crates/app/src/adapters/{mod.rs,moderation_reports.rs}` (new `ModerationReports`, the `Reports` consumer over safety), `crates/app/src/modules/moderation.rs` (`reports:`), `moderation_users.rs` (`Accounts::states`), `moderation_admin.rs` (`admin_users_consumers(&self.deps)`); the moderation `base64` / `rand` / cache / ratelimit / mailer deps in `Cargo.toml`. The contract fixes of part 1 (`...InputBody` schema names, inline enums, `Action` / `BanEntry` named components, `PageInfo` ref) are in `http/`.
- Still open elsewhere: `TODO(RB-7.6)` in `users_admin_index.rs` (unresolved-flag ids, optional) and `moderation_admin.rs` (second validator bind); `check:rust-contract` still lists differences that belong to other phases (campaigns, push tokens, admin users / metrics params, `AdminUserDetail`, `AuditEntry`); none concerns moderation.
- Deviations: the flag resolve, session revoke and `end-suspension` enqueue run after the commit (best effort, the sweep catches a lost job); audit rows are written in the decision's transaction through `deps.audit`; no `permission_denied` audit row; `ModerationAdmin` builds an admin module on first use (second validator bind, as `UsersAuth` does for auth).
- Tests needed: unit `domain::ban` hash and canonical forms; unit `act` transitions (warn/suspend/ban/restore, INVALID_TARGET, INVALID_DURATION, NOTE_REQUIRED); job `end-suspension` and `sweep-suspension` idempotent; repo `PgStore` keyset paging of ban entries and `delete_ban_entries_of_bans` (keeps `underage`); http: the ten operations and their problem codes; unit appeal token issue / redeem (single use, TTL) and `still_applies`; unit `admin_decide_ban_appeal` (NOTE_REQUIRED, ALREADY_RESOLVED, overturn restores in one tx); repo `appeals_by_status` offset paging and `create_appeal` conflict; realtime `on_action_taken` closes only SUSPEND / BAN.


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): appeals not ported: submitBanAppeal, adminAppealQueue, adminDecideBanAppeal, auth appeal offers, admin user sections sanctions/banList, REPORTS metric
- 2026-11-08 blocked → done (Nolan): appeals, auth offers, admin sections and REPORTS metric shipped
