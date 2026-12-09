---
title: "RB-3.20 Fix: SMTP mailer: plaintext/opportunistic when SMTP_SECURE=false"
id: RB-3.20
kind: phase
plan: RB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-20
blocked_by: []
fixes: RB-3.12
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 20
started: "2026-11-08"
finished: "2026-11-08"
minutes: 0
---

# RB-3.20 Fix: SMTP mailer: plaintext/opportunistic when SMTP_SECURE=false

Plan: [RB-3](./plan) · found by [RB-3.12](./phase-12-tests-c-close-rb-3-adapters)

## Bug

- Failing test: booted: POST /v1/auth/email-otp with Mailpit
- Expected: 202/200 and mail delivered to Mailpit on port 1025
- Actual: Rust SMTP mailer requires STARTTLS when SMTP_SECURE=false, so requestEmailOtp is 500 against Mailpit/dev SMTP (Go sends plain): 500 INTERNAL: mail send: STARTTLS is not supported on this server

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-3.12.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-3.12 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 0m: SmtpMailer: secure=false now builds a plain transport with opportunistic STARTTLS (builder_dangerous + Tls::Opportunistic), like Go; secure=true keeps implicit TLS. Gates: clippy/structure/enums/schema-names/lint:names pass; cargo fmt --check fails only on untouched test files (rustfmt import-order drift in crates/app/tests, pre-existing).
