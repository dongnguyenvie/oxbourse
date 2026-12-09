---
title: "RB-5.5 Module notifications: campaigns (staff) and marketing jobs"
id: RB-5.5
kind: phase
plan: RB-5
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-5-5
blocked_by: [RB-5.4]
specs: [MKT-7]
created: 2026-11-07
updated: "2026-11-08"
order: 5
started: "2026-11-08"
finished: "2026-11-08"
minutes: 18
---

# RB-5.5 Module notifications: campaigns (staff) and marketing jobs

Plan: [RB-5](./plan)

## Goal

The nine `admin-notifications` operations are served (audience, list, create, read, update, cancel, preview, schedule, test send) with the Go rules; `marketing.dispatch` (1 h timeout) and `marketing.send` deliver to consenting, non-suppressed members.

## Spec

MKT-7..13; ADM-4..7; ENG-588.

## Files owned

- Create: `apps/rust-api/crates/modules/notifications/src/app/{audience,audience_size,campaign,campaign_props,create_campaign,update_campaign,get_campaign,list_campaigns,cancel_campaign,preview_campaign,schedule_campaign,test_send_campaign,dispatch_campaign,send_campaign,campaign_finish}.rs`
- Create: `apps/rust-api/crates/modules/notifications/src/http/admin_*.rs`
- Create: `apps/rust-api/crates/modules/notifications/src/infra/{campaigns,deliveries}.rs`
- Create: `apps/rust-api/crates/app/src/adapters/notifications_admin.rs` (audit + staff names: real when RB-4.2 / RB-4.4 are on the base, else no-op TODO(RB-4.2))

## Go to mirror

- `apps/api/module/notifications/model/{campaign,delivery}.go`
- `apps/api/module/notifications/biz/{audience,audience_size,campaign,campaign_props,create_campaign,update_campaign,get_campaign,list_campaigns,cancel_campaign,preview_campaign,schedule_campaign,test_send_campaign,dispatch_campaign,send_campaign,campaign_finish}.go`
- `apps/api/module/notifications/storage/{campaigns,deliveries}.go`
- `apps/api/module/notifications/transport/http/admin_*.go`
- `apps/api/module/users/notifications_reads.go` (audience source)

## Operations, tables, jobs, events

- Ops: `adminCampaignAudience` GET /v1/admin/campaign-audiences, `adminCampaigns` GET /v1/admin/campaigns, `adminCreateCampaign` POST /v1/admin/campaigns, `adminCampaign` GET /v1/admin/campaigns/{id}, `adminUpdateCampaign` PUT /v1/admin/campaigns/{id}, `adminCancelCampaign` POST /v1/admin/campaigns/{id}/cancel, `adminCampaignPreview` GET /v1/admin/campaigns/{id}/preview, `adminScheduleCampaign` POST /v1/admin/campaigns/{id}/schedule, `adminTestSendCampaign` POST /v1/admin/campaigns/{id}/test-send.
- Tables: `campaigns`, `campaign_deliveries`.
- Jobs: `marketing.dispatch` (timeout 1 h), `marketing.send`.

## Steps

1. `pnpm gen rust:operation notifications <op> …` ×9 (tag `admin-notifications`, `AdminAuth`, RBAC as Go); jobs ×2 with the Go names and timeout.
2. Audience through the users `notifications_reads` provider (RB-3.9) joined with consents and suppressions as Go; batching and dedupe ids as `dispatch_campaign.go`.
3. Preview and test send render the campaign mail with the Go template (`pnpm --filter @repo/email export:rust`).

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-5` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The nine operations equal Go; job names, timeout and batch size listed in Notes.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-5` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes

- Jobs: `marketing.dispatch` (timeout 1 h, batch size 500) and `marketing.send` (5 attempts, paced at 10 sends/s through `send_delay`). Frequency cap 7 days, schedule limit 30 days, page size max 100.
- Tests needed: each file under `modules/notifications/src/app/` of the campaign use cases has an `#[ignore = "test ticket: ..."]` stub: create/update/cancel/schedule transitions (repo), audience and frequency-cap filtering (unit, repo), preview and test send rendering (unit), `dispatch_campaign` batching and dedupe ids (job), `send_campaign` consent, suppression and retry (job), nine admin operations incl. `CampaignWrite` refusal (http).
- Edits outside Files owned: `lib.rs` (job registration, `Marketing` config), `app/mod.rs`, `app/ports.rs` (`MailMembers::mail_audience`, `Admins`), `infra/mod.rs`, `http/schemas.rs`, `Cargo.toml` and `Cargo.lock` (`rb_infra_audit`, `rb_infra_mailer`, `rb_mod_admin_port`, `uuid`), `crates/app/src/adapters/{mod,notifications_admin,notifications_users}.rs`, `crates/app/src/modules/notifications.rs`.
- `ctaUrl` format is validated in code (`into_domain()`), since utoipa has no `uri` format. `OkOutputBody` naming stays the repo-wide contract difference; the 22 remaining contract differences are in other modules.


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 18m: nine admin-notifications operations, marketing.dispatch (1 h) and marketing.send jobs
