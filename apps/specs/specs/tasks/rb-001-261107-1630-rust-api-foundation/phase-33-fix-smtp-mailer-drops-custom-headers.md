---
title: "RB-1.33 Fix: SMTP mailer drops custom headers"
id: RB-1.33
kind: phase
plan: RB-1
status: done
area: rust
model: haiku
brainstorm: no
priority: P0
owner:
branch:
blocked_by: []
fixes: RB-1.31
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 33
finished: "2026-11-07"
---

# RB-1.33 Fix: SMTP mailer drops custom headers

Plan: [RB-1](./plan) · found by [RB-1.31](./phase-31-tests-infra-checks)

## Bug

- Failing test: crates/infra/mailer/src/lib.rs › smtp_carries_custom_headers
- Expected: headers set on Message appear in the built SMTP message
- Actual: SmtpMailer::build drops Message.headers, so custom headers never reach the wire: build() ignores Message.headers; none are present

## Files owned

- Modify: `apps/rust-api/crates/infra/mailer/src/lib.rs` (SmtpMailer::build) only. Do not touch the test beyond removing its `#[ignore]`.

## Steps

0. Read how the Go SMTP mailer applies headers (`apps/api/component/mailer/smtp`): same header names, same handling of reserved ones (From, To, Subject, Date, Message-ID).

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-1.31.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] `pnpm gates:rust`; `smtp_carries_custom_headers` passes with its `#[ignore]` removed. `CARGO_INCREMENTAL=0`; merge `origin/plan/rb-1` before the final gate.

## Notes

## Log

- 2026-11-07 todo → done: SmtpMailer::build now applies Message.headers via lettre raw_header (HeaderName/HeaderValue, RFC 2047 encoded, invalid names -> MailError::Build), after From/To/Reply-To/Subject like Go's SetGenHeader loop; Go has no reserved-name special case, so none here. Removed the #[ignore] on smtp_carries_custom_headers; it passes. pnpm gates:rust passes.
