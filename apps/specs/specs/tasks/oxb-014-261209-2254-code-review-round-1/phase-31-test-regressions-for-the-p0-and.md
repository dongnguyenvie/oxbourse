---
title: "OXB-14.31 Test: regressions for the P0 and P1 fixes"
id: OXB-14.31
kind: phase
plan: OXB-14
status: done
area: test
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-31
blocked_by: [OXB-14.1, OXB-14.2, OXB-14.3, OXB-14.4, OXB-14.5, OXB-14.6, OXB-14.7, OXB-14.8, OXB-14.9, OXB-14.10, OXB-14.11, OXB-14.12, OXB-14.13, OXB-14.35, OXB-14.36, OXB-14.46]
specs: [SPT-14, SEC-9, LED-20, LED-21, XAP-4, ACC-72]
created: 2026-12-09
updated: "2026-12-10"
order: 31
started: "2026-12-10"
rerun: yes
minutes: 0
finished: "2026-12-10"
---

# OXB-14.31 Test: regressions for the P0 and P1 fixes

Plan: [OXB-14](./plan)

## Goal

Each P0/P1 finding of this plan has a test that fails on the old code.

## Spec

SPT-14, SEC-9, LED-20, LED-21, XAP-4, ACC-72; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- Lost append ack keeps the hold and settles; crash after commit is swept (OXB-14.1).
- createApiKey / email change / unlink without step-up → `STEP_UP_REQUIRED` (OXB-14.2).
- Writer batch vs concurrent `place_hold` on the same member: no deadlock; concurrent duplicate transfer → replay (OXB-14.4).
- Banned member's API key refused (OXB-14.5); native order rate limit (OXB-14.6); market-data service publishes index and candles (OXB-14.7).
- Web: idempotency key renewed on edit, depth resync on symbol switch, load-more survives poll, trade side, ticker header (OXB-14.8, .11, .12).

## Expected

Tests in `crates/app/tests`, module `tests/` and web unit tests; a failure becomes a fix phase (`pnpm task fix`).

## Files owned

- Create: `apps/rust-api/crates/app/tests/review_round_1.rs`, module `tests/` files, web `*.spec.ts` next to the composables

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).
- [ ] Finding 5 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust` and `pnpm gates:web`; the new tests pass
- [ ] `pnpm format:check`
## Notes

Regression map (a test per finding; the ones the fix phases already added are not duplicated):

- OXB-14.1 / 14.32 spot unknown and late append: `crates/app/tests/spot_flows.rs` (unsent place keeps its hold until the sweep, lost ack books the order, a place delivered after the PlaceUntil deadline is rejected and the hold released once after deadline + 5 s).
- OXB-14.2 step-up: `crates/app/tests/users_auth_http.rs` (createApiKey, email change and unlink answer 403 `STEP_UP_REQUIRED`), `auth/src/app/verify_step_up.rs` `step_up_rules` and, new here, `a_step_up_proof_lives_five_minutes`.
- OXB-14.4 ledger lock order: `modules/ledger/tests/ledger_lock_order.rs` (no deadlock, a duplicate that waited replays).
- OXB-14.5 banned member's API key: `users_auth_http.rs` `a_banned_members_api_key_is_invalid`, `apikeys/src/domain/mod.rs`.
- OXB-14.6 native signed /v1 and the order limit: `spot/src/http/native.rs` unit tests.
- OXB-14.7 market data wiring: new `crates/app/src/service.rs` `the_marketdata_service_runs_its_feeds_index_and_candles` (the engine runs the replay feed, the index and the index candles; without the shared components it fails instead of idling). It sits in the crate because `engine` is crate-private, not in `tests/review_round_1.rs`.
- OXB-14.8 wire shapes: `marketdata/view.rs` `trade_frame_carries_a_lower_case_side` and, new, `public_frames_have_the_mkd_13_shapes`.
- OXB-14.9 config: new `kernel/config/src/lib.rs` `env_example_lists_every_config_var` and `config_vars_are_read_through_the_typed_config`; the seed CLI still reads `MM_MEMBER_ID` past the Config, filed as OXB-14.35 (`seed_reads_mm_member_id_through_config`, ignored until then).
- OXB-14.10 withdrawn member directory: `users_auth_http.rs` `the_withdrawn_member_directory_is_gone`.
- OXB-14.11 / 14.12 web idempotency key per body, depth resync on symbol switch, paging poll: `apps/web` has no unit test runner (no vitest, ENG-441), so no web regression test; adding one is a dependency decision outside this phase.
- Seen, not filed: `MARKET_REPLAY_SPEED=0` with `MARKET_REPLAY_LOOP=true` keeps the biased index loop (`infra/index/src/service.rs` `run`) on the tick branch, so no index tick is ever published; the shipped default pace is 1.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → blocked (Dong Nguyen): waiting for OXB-14.35
- 2026-12-10 blocked → done (Dong Nguyen): Regression tests per P0/P1 finding (new: step-up 5-min proof, config vars vs .env.example and direct env reads, MKD-13 frame shapes, marketdata service wiring); seed MM_MEMBER_ID filed as OXB-14.35 with an ignored test; web has no test runner
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-14.36
- 2026-12-10 blocked → done (Dong Nguyen): regression tests pass after OXB-14.35 and OXB-14.36
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-14.46
- 2026-12-10 blocked → done (Dong Nguyen): regression tests pass after OXB-14.46
