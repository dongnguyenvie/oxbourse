---
title: "RB-3.16 Fix: IdP injection seam for OAuth tests"
id: RB-3.16
kind: phase
plan: RB-3
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-16
blocked_by: []
fixes: RB-3.11
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 16
started: "2026-11-08"
finished: "2026-11-08"
minutes: 1
---

# RB-3.16 Fix: IdP injection seam for OAuth tests

Plan: [RB-3](./plan) · found by [RB-3.11](./phase-11-tests-b-auth-flows-users-jobs)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: IdP base URLs overridable from config so a fake IdP serves JWKS, Graph and Apple token endpoints
- Actual: AuthModule::new hard-codes the IdP verifier (Google/Apple/Facebook JWKS URLs, Graph base GRAPH_URL, Apple issuer APPLE_ISSUER) and the Apple grant client, so a booted-app test cannot sign in with a fake IdP, link an identity, or run users.revoke-apple-grant exchange. Add an injection seam (config override or constructor param for the endpoints) and write the booted OAuth sign-in/link tests plus the two ignored seam stubs (verifier facebook_access_token_rules, apple_grant exchange_encrypts).: endpoints are consts; OAuth success/link paths are untestable on the booted app

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-3.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-3.11 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 1m: IdpEndpoints seam: IDP_GOOGLE_CERTS_URL/IDP_APPLE_BASE_URL/IDP_FACEBOOK_BASE_URL/IDP_GRAPH_BASE_URL config overrides; Verifier::with_endpoints, AppleSignIn::with_base. Tests needed (RB-3.11): booted OAuth sign-in/link, facebook_access_token_rules, exchange_encrypts (now unblocked).
