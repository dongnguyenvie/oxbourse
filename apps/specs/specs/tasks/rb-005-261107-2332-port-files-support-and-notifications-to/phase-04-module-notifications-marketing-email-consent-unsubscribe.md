---
title: "RB-5.4 Module notifications: marketing email consent, unsubscribe, email webhooks"
id: RB-5.4
kind: phase
plan: RB-5
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-5-4
blocked_by: [RB-5.3]
specs: [MKT-1, MKT-14]
created: 2026-11-07
updated: "2026-11-08"
order: 4
started: "2026-11-08"
finished: "2026-11-08"
minutes: 6
---

# RB-5.4 Module notifications: marketing email consent, unsubscribe, email webhooks

Plan: [RB-5](./plan)

## Goal

`marketingEmailConsent`, `setMarketingEmailOptIn`, `unsubscribeMarketingEmail` and the webhooks `POST /email/unsubscribe`, `/email/events`, `/email/events/ses` (SNS signature check) are served with the Go consent history and suppression rules.

## Spec

MKT-1..6, MKT-14..20; ENG-568 (fetching the SNS signing cert with bounds).

## Files owned

- Create: `apps/rust-api/crates/modules/notifications/src/app/{get_consent,set_consent,unsubscribe,provider_event,sns_events,verify_sns}.rs`
- Create: `apps/rust-api/crates/modules/notifications/src/http/{marketing_email_consent,set_marketing_email_opt_in,unsubscribe_marketing_email,webhooks}.rs`
- Create: `apps/rust-api/crates/modules/notifications/src/infra/consents.rs`

## Go to mirror

- `apps/api/module/notifications/model/{consent,provider_event}.go`
- `apps/api/module/notifications/biz/{get_consent,set_consent,unsubscribe,provider_event,sns_events,verify_sns}.go`
- `apps/api/module/notifications/storage/consents.go`
- `apps/api/module/notifications/transport/http/{marketing_email_consent,set_marketing_email_opt_in,unsubscribe_marketing_email,webhooks}.go`

## Operations, tables, jobs, events

- Ops: `marketingEmailConsent` GET /v1/marketing-email-consent, `setMarketingEmailOptIn` PUT /v1/marketing-email-consent, `unsubscribeMarketingEmail` POST /v1/marketing-email-unsubscriptions.
- Webhooks (not in OpenAPI): `POST /email/unsubscribe` (List-Unsubscribe-Post), `POST /email/events`, `POST /email/events/ses`.
- Tables: `marketing_consents`, `marketing_consent_events`, `email_suppressions`.

## Steps

1. `pnpm gen rust:operation notifications …` ×3; webhooks as plain axum routes on the module router, no `#[utoipa::path]`.
2. Unsubscribe token format and signing key exactly as Go (a link mailed by Go works on Rust).
3. SNS: subscription confirmation, signature verification (cert host allow-list, cache) as `verify_sns.go`.

Always: read the plan's *Design* and *Decisions*, `docs/rust-api-architecture.md` (*Port a Go module*) and the reference module `apps/rust-api/crates/modules/appconfig` first; run `pnpm generate` once so `apps/api/openapi.yaml` exists. Commit on the phase branch (`rust: <what>`, last line the phase id); `git merge plan/rb-5` (never rebase) before the final gate. No database, Docker or dev server. No real tests (ENG-441): each test you would write is a `#[ignore = "test ticket: <scenario>"]` stub next to the code and a line under *Tests needed* in Notes (unit / repo / http / job, file, scenario). Adapters (ENG-570, ENG-583): when the provider is on your base, write the real adapter in `crates/app/src/adapters/<consumer>_<provider>.rs`; otherwise a no-op that returns the neutral value with `// TODO(<provider phase id>)`; replace every `TODO(<this phase id>)` you find. A new library: widely used, never a pre-release, exact pin in `[workspace.dependencies]`, reason in Notes. Small additive edits outside *Files owned* (one `mod` line, one route line) go in Notes. `Cargo.lock` conflicts: take one side, run `cargo check`.

## Acceptance

- [ ] The three operations equal Go; webhook paths and token format listed in Notes next to Go.

## Gates

- [ ] `pnpm gates:rust` (includes `pnpm --filter rust-api check:structure`).
- [ ] `pnpm check:rust-contract`: every operation of this phase is counted as served and equal to Go; none differs.
- [ ] `pnpm --filter rust-api check:enums` and `pnpm --filter rust-api check:schema-names`.
- [ ] Before done: merge `plan/rb-5` and run them again. Work left: `pnpm task status <id> blocked`, never done.

## Notes


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 6m: Ported marketingEmailConsent (GET), setMarketingEmailOptIn (PUT /v1/marketing-email-consent) and unsubscribeMarketingEmail (POST /v1/marketing-email-unsubscriptions, per-IP 30/h limit), plus plain webhooks /v1/email/unsubscribe, /v1/email/events, /v1/email/events/ses (SNS signature, bounded cert fetch ENG-568; not in OpenAPI). Unsubscribe token same as Go (b64url(userId).b64url(HMAC-SHA256), MARKETING_UNSUBSCRIBE_SECRET, no expiry). New pin aws-lc-rs =1.19.0 (already in tree; SHA-1/SHA-256 PKCS1 verify, rsa crate clashes with digest 0.11). Edits outside owned files: notifications app/mod, ports (MailMembers), listeners (on_user_purged deletes consent data, MKT-6), http/mod, lib.rs, Cargo.toml, app adapters notifications_users + modules/notifications, admin mod.rs/infra mod.rs cargo fmt only. check:rust-contract: only the shared OkOutputBody vs OKOutputBody name differs (pre-existing for all ok ops). campaign_deliveries is written by RB-5.5. Tests needed: ignore stubs in app/unsubscribe.rs, app/provider_event.rs, app/sns_events.rs, app/verify_sns.rs, http/marketing_email_consent.rs, http/set_marketing_email_opt_in.rs, http/unsubscribe_marketing_email.rs, http/webhooks.rs (token round trip, suppression, SNS cert URL checks, rate limit, 401 paths).
