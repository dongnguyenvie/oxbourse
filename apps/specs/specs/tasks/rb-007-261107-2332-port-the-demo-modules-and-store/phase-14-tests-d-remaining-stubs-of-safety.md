---
title: "RB-7.14 Tests D: remaining stubs of safety, photos, chats, moderation, subscriptions and storeverify"
id: RB-7.14
kind: phase
plan: RB-7
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-14
blocked_by: [RB-7.12]
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 14
started: "2026-11-08"
minutes: 0
finished: "2026-11-08"
---

# RB-7.14 Tests D: remaining stubs of safety, photos, chats, moderation, subscriptions and storeverify

Plan: [RB-7](./plan)

## Goal

Every `#[ignore = "test ticket: ..."]` stub of `rb_mod_safety`, `rb_mod_photos`, `rb_mod_chats`, `rb_mod_moderation`, `rb_mod_subscriptions` and `rb_infra_storeverify` is a real passing test or deleted as a duplicate of an existing test; the Apple and Google payload tests recorded by RB-7.10 exist.

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `#[cfg(test)]` harness files per module as needed (`src/app/testing.rs`), `crates/infra/storeverify/tests/` fixtures.
- Modify: the `#[cfg(test)] mod tests` blocks of those crates (stub bodies only).

## Steps

1. Counts left by RB-7.9/7.10 (Notes): safety 12, photos 16, chats 30, moderation 47, subscriptions 29, storeverify 14. `rg 'test ticket' apps/rust-api/crates/modules/{safety,photos,chats,moderation,subscriptions} apps/rust-api/crates/infra/storeverify`.
2. Build a small in-memory fakes harness per module (repository + consumer traits) and fill each stub with a real assertion on the rule it names; delete a stub that an existing integration test already covers and say so in Notes.
3. Record real Apple (JWS) and Google payload fixtures for the storeverify tests (sample payloads from the vendor docs, no secrets).
4. Bugs in implementation code become fix phases (`pnpm task fix RB-7.14 ...`).

## Acceptance

- [ ] `rg 'test ticket' ...` of the six crates returns no ignored stub.
- [ ] `cargo test --workspace` passes for those crates.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`. Before done: merge the plan branch and run them again.

## Notes

- closed by coordinator: storeverify and domain stubs done; the ~130 module stubs moved to RB-7.15..7.18

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): Done: all 14 storeverify stubs (appstore, googleplay, jws, fake, contract; PKI fixtures + gen.sh in crates/infra/storeverify/tests/fixtures, local axum servers for the store APIs), moderation ban hash, subscriptions catalog and entitlement_of. 131 stubs left in app/http/lib files of safety, photos, chats, moderation, subscriptions: they need the per-module in-memory fakes harness (repository + cache + realtime + ports traits) the ticket describes; http and outbox ones are partly exercised by crates/app/tests/demo_modules_http.rs and demo_flows.rs but not deleted as duplicates without a case-by-case check. Needs a follow-up test phase per module. gates: cargo clippy -D warnings fails in rb_infra_pubsub (unused Subscription::new, RB-7.13, not merged on plan/rb-3); my crates fmt and tests pass. Disk was full: removed ~/.cache/rust-ts-target/debug/incremental.
- 2026-11-08 blocked → done (Nolan)
