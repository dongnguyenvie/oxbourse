---
title: OXB-14 Code review round 1
description: Review of master after plans OXB-1, 2, 3, 4 and 7; what is good, what is systemic, counts by severity, owner decisions.
---

# OXB-14 Code review round 1

Scope: `origin/master` at `5eb124d` (plans OXB-1 strip, OXB-2 foundation, OXB-3 ledger, OXB-4 market
data, OXB-7 spot). Seven areas: structure, money safety, API contract, web, style, security, spec vs
code. Every finding was checked in the code before it became a ticket; the file:line evidence, the
expected behaviour and the rule are in the phases of [OXB-14](./plan).

## Counts

| Severity | Findings | Meaning |
|---|---|---|
| P0 | 3 | money or security bug |
| P1 | 14 | correctness or contract |
| P2 | 37 | consistency or structure |
| P3 | 19 | style |

P0:

- Spot placement releases the hold when the engine append fails, although a lost ack may mean the
  command is stored; the order then rests unfunded and its first fill stops the shard's ledger-writer
  (OXB-14.1).
- SEC-9 step-up is not built: API keys (with `TRADE` scope) and email change / identity unlink need
  only a session (OXB-14.2, web OXB-14.3).

P1:

- A crash between the order commit and the append locks funds forever; no sweeper (OXB-14.1).
- Ledger-writer batches and `place_hold` take balance locks in opposite orders: deadlock (OXB-14.4).
- API keys keep working after a ban or suspension (OXB-14.5).
- Native signed `/v1` requests are not accepted and `/v1` order operations have no rate limit
  (OXB-14.6, two findings).
- The `marketdata` service is not wired: no index, no candles, the market-maker never quotes (OXB-14.7).
- Recent trades all render as sells (`BUY`/`SELL` vs `buy`/`sell`) (OXB-14.8).
- `MM_*`, `LOG_FORMAT`, OTEL are read from `std::env`, so `.env` values are ignored (OXB-14.9).
- The withdrawn member directory operations still list every member (OXB-14.10).
- Web: the order idempotency key is not renewed after an edit, and the 5 s poll drops load-more pages
  (OXB-14.11); the depth book sticks on "Loading…" after a fast symbol switch, and the header price
  never updates (OXB-14.12); the session server routes hand-write API URLs (OXB-14.13).

## What is good

- Ledger conservation is enforced twice: per-asset balance in Rust and a deferred constraint trigger
  in Postgres, with append-only triggers and revoked grants; holds and fees are integer, checked and
  round up.
- The matching engine is deterministic (`BTreeMap` levels, no clock or randomness, byte-for-byte replay
  check) and float arithmetic is denied in the money crates.
- Module boundaries hold at the crate level: no module depends on another module, only on its port;
  `check:structure` keeps the layer rules as data; every `http/*.rs` file matches its `operationId`.
- Staff operations all go through one permission `require` with an audit row; SQL is bound
  everywhere; API key secrets are encrypted, HMAC compared in constant time, replay window enforced.
- Web: one realtime socket with ref-counted streams, no float money maths, EN/VI key parity (930
  keys each), no hard-coded text found.

## What is systemic

- **Failure paths around the engine log.** The happy path is careful; the unknown outcome (lost ack,
  crash between commit and append, multi-entry batches) is not. OXB-14.1 and OXB-14.4 should agree on
  one rule: a command whose fate is unknown keeps its hold until the log says otherwise.
- **Spec rules marked done but not wired.** Market-data service (OXB-4.5..4.7), native signing and
  rate limits (OXB-7.7), the drift alert (LED-50), SEC-9: the phases were closed `done`, two of them
  (OXB-4.6, OXB-7.7) saying in their notes that the work was not wired. A phase that leaves a rule unimplemented should end `blocked`, not `done` (ENG-538).
- **Gates that check less than the rules say.** `check:structure` has no table-ownership check
  (ENG-567), `check:user-data` does not match `member_id`, `check:migrations` accepts cross-module
  `REFERENCES`, `check:schema-names` does not check `FooBarRequest` / `FooBarResponse`, and
  `check:api:web` skips the session server routes. Each let a real finding through (OXB-14.13, .15,
  .19).
- **Contract shape drift.** `*InputBody` / `*OutputBody` names, unwrapped single answers, `{ data }`
  without a page, only a `default` problem response per operation (OXB-14.14..16).
- **Rule citations.** Two undefined ids and about 100 citations of withdrawn ids in code and docs;
  worth a lint (OXB-14.30).
- **Boilerplate leftovers.** Demo ports, per-module test fakes, the generic upload open to members,
  public `/metrics` (OXB-14.23, .26, .29).

## Decisions for the owner

1. **ENG-64 list names**: the spec rule says plural nouns (`adminLedgerBalances`, `members`), the new
   modules and their spec rules use `list*` (`listBalances`, `listSpotOpenOrders`). Pick one; OXB-14.17
   then fixes the other side.
2. **Postgres enums and CHECKs on money tables**: ENG-104 forbids them, the ledger and spot
   migrations use them as a second guard. Keep them (write the exception into ENG-104) or migrate to
   `text` (OXB-14.18).
3. **Scope of `oxb_app`**: the matching shard runner, market-data views, market-maker bot and the
   trade posting rule (`trade_entry`) live in the wiring crate. Amend ENG-580/583 or move them
   (OXB-14.20, brainstorm).
4. **Admin tags**: one tag per module (ENG-58) or the five `admin-*` tags the admin module publishes.
