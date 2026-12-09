---
title: "RB-1.11 infra mailer, sms, push"
id: RB-1.11
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-11
blocked_by: [RB-1.4, RB-1.5]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 11
started: "2026-11-07"
finished: "2026-11-07"
minutes: 0
---

# RB-1.11 infra mailer, sms, push

Plan: [RB-1](./plan)

## Goal

`rb_infra_mailer`, `rb_infra_sms`, `rb_infra_push`: mailer trait with SMTP (lettre) and log drivers rendering the templates exported from `packages/email`; SMS with twilio, stub and email-sandbox drivers; push with FCM (reqwest, OAuth service account) and APNs (a2), chosen by config.

## Spec

Go `component/{mailer,sms,push}`; `packages/email` README (`export:go`); ENG-576 production refusals; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/infra/mailer/**`, `apps/rust-api/crates/infra/sms/**`, `apps/rust-api/crates/infra/push/**`; `packages/email/package.json` (add an `export:rust` target writing to `apps/rust-api/crates/infra/mailer/templates/gen`, gitignored) and the root `generate` script (append it).

## Steps

1. Template lookup by the same names as Go; a missing export fails like Go's `ErrNotGenerated`.
2. No network in gates: drivers build requests; nothing is sent.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-11` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] Each driver compiles behind its feature; `pnpm --filter @repo/email export:rust` writes the templates.

## Gates

- [ ] `pnpm gates:rust`, `pnpm gates:email`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.11 blocked`, never done.

## Notes

- Shipped: `rb_infra_mailer` (trait, `LogMailer`, `SmtpMailer` on feature `smtp`, `Renderer` / `TemplatedMailer` reading the export folder; missing export -> `MailError::NotGenerated`), `rb_infra_sms` (stub, email-sandbox, twilio features), `rb_infra_push` (FCM v1 with OAuth service-account JWT, APNs on a2, log driver, `Provider::parse`). ENG-576 refusals are `ensure_allowed` fns per crate. Object-safe async traits use a `BoxFuture` alias (no async-trait dependency).
- Templates are read from disk (`Renderer::new(dir)`, default `templates/gen` of the mailer crate), not embedded; the Go export syntax (`{{esc .k}}`, `{{.k}}`) is reused with a small substitution, so `export:rust` is `export-go-templates.mjs --out`. RB-1.15 must pass a dir that exists in the image (Dockerfile copy) or add embedding.
- Edits outside owned files: `.gitignore` (gen folder), `packages/email/scripts/export-go-templates.mjs` (`--out`), `gates:email` runs `export:rust`, workspace `Cargo.toml` pins: lettre + `aws-lc-rs`, `rustls-platform-verifier`; reqwest + `form`; a2 `default-features=false` + `ring` (no system openssl); jsonwebtoken `aws_lc_rs` backend (RB-1.13 should keep it). a2 pulls rustls 0.22 / ring beside reqwest's aws-lc-rs; accepted for the only maintained APNs client.
- Merge of `origin/plan/rb-1` fixed two plan-level breaks in `apps/rust-api/Cargo.toml` (coordinator: check the plan branch has them): `async-trait` was pinned twice (=0.1.89 and =0.1.92; kept =0.1.92, 0.1.89 fails clippy `double_must_use` in storage) and `futures-util =0.3.31` conflicts with sqlx 0.9 (needs ^0.3.32; now =0.3.34). `Cargo.lock` regenerated.
- Push `Message` carries token only; the Go Expo driver and its receipts are not ported (FCM/APNs answer per send, `receipts` returns empty).
- Tests needed: unit (mailer `lib.rs`: render en/vi, NotGenerated/UnknownTemplate; smtp message build), unit (sms: sandbox address, production refusal, twilio request), unit (push: FCM message/token request, APNs dead-token mapping, provider parse). All are ignored stubs in each crate's `tests` module.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 0m: mailer (smtp+log+renderer), sms (twilio, stub, email sandbox), push (fcm, apns, log) crates; export:rust target
