---
title: Exchange
description: Oxbourse product, glossary, architecture for scale, services, observability and the decision log.
order: 30
prefixes: [EXC, OBS]
covers: 'Oxbourse product and scope, glossary, money units, services and sharding, event log, deploy modes, observability, decisions'
---

# Exchange

Oxbourse is an open-source (MIT), self-hostable crypto exchange in Rust + TypeScript with
three products on one ledger: **binary options** (MVP), **spot** (central limit order book) and
**USDT-M perpetual futures**. It is for education and self-hosting: it is not a custodial service,
on-chain money is EVM **Sepolia testnet** only, and binary options are restricted in many
jurisdictions (README disclaimer, [OSS](/specs/oxbourse/open-source)).

Area specs: [Ledger](/specs/oxbourse/ledger), [Wallet](/specs/oxbourse/wallet),
[Market data](/specs/oxbourse/market-data), [Binary](/specs/oxbourse/binary),
[Spot](/specs/oxbourse/spot), [Futures and risk](/specs/oxbourse/futures),
[Paper trading and market maker](/specs/oxbourse/paper), [Copy trading](/specs/oxbourse/copy-trading), [Trading API and realtime](/specs/oxbourse/trading-api),
[Trading web](/specs/oxbourse/trading-web), [Exchange admin](/specs/oxbourse/trading-admin),
[Security](/specs/oxbourse/security), [Open source](/specs/oxbourse/open-source).

## Glossary

| Term | Meaning |
|---|---|
| Asset | A ledger currency (`USDT`, `BTC`, `ETH`), with `scale` = decimal places of its minor unit. |
| Account | A ledger account: owner (member or system), asset, product wallet (`spot`, `futures`, `binary`, `funding`) and kind. |
| Symbol | A market: spot `BTC-USDT`, perp `BTC-USDT-PERP`, binary `BTC-USDT-1M`. |
| Index price | Median of fresh exchange prices for a symbol ([Market data](/specs/oxbourse/market-data)). |
| Mark price | Index + smoothed basis; drives unrealized PnL and liquidation ([Futures](/specs/oxbourse/futures)). |
| Engine | A matching or risk process that owns a shard of symbols and its state. |
| Command / event | Input to an engine (place, cancel) / its durable output (accepted, filled), both on the event log. |

## Product scope

| ID | Rule |
|---|---|
| EXC-1 | Releases in order: binary MVP → spot → futures v1 (one-way, isolated) → copy trading (futures) → futures v2 (cross, hedge, ADL, risk tiers). A later product never blocks an earlier one's release. |
| EXC-2 | Members sign in with email OTP or Google only (ACC rules of the foundation); other providers are removed by OXB-1. |
| EXC-3 | Locales EN (default) and VI. Trading times, rounds, funding and candles are in **UTC**; `PRODUCT_TIME_ZONE` is `UTC`. |
| EXC-4 | Apps: `apps/rust-api` and `apps/web` (member area + admin console). No mobile app and no app-store money. |
| EXC-5 | Every product can run in **paper mode** (play balances, same engines) ([PAP](/specs/oxbourse/paper)). Paper and real balances never mix: separate ledger books. |

## Money and numbers

| ID | Rule |
|---|---|
| EXC-10 | Amounts are integers in an asset's minor units (`i128` in Rust, `numeric(39,0)` in Postgres, decimal strings in JSON). Prices and rates are `rust_decimal::Decimal` with a fixed per-symbol tick. `f32` / `f64` never hold money, price, size or rate; `clippy::float_arithmetic` is denied in engine, ledger and risk crates. |
| EXC-11 | Rounding is explicit and always against the member: fees and losses round up, payouts and credits round down, in the asset's minor unit. The remainder goes to the fee account so the ledger balances (LED-3). |
| EXC-12 | JSON carries amounts, prices and sizes as strings: an amount as an integer string of minor units, a price or size as a decimal string. Clients parse them with the `packages/core` money helpers (`bigint` minor units, `parseMinor` / `toDisplay` / `fromDisplay` with an explicit `Rounding`, `isOnTick`), never `Number`. |

## Architecture for scale

| ID | Rule |
|---|---|
| EXC-20 | Services: `api` (stateless REST + WebSocket gateway, N replicas), `matching` (spot and perp order books, sharded by symbol), `risk` (margin, mark, liquidation, funding, sharded by symbol), `binary` (rounds and settlement), `marketdata` (feeds → index), `ledger-writer` (applies engine events to Postgres), `wallet` (chain watcher, withdrawals, signer client), `mm-bot` (optional). Each is a binary in `apps/rust-api/crates/bins/` (`oxb_bin_<service>`, `ledger_writer`, `mm_bot`); an engine binary serves `GET /healthz` and `GET /metrics` on `PORT`. `single` deploy (`oxb_bin_single`, refuses `DEPLOY_MODE=cluster`) runs `api` with its queue workers and every engine service as tasks in one process (`mm-bot` only with `--mm-bot`) under one stop signal: SIGTERM / Ctrl-C stops all; a task that fails or ends early stops the others and its error is the process's; one `GET /metrics` serves every service's registry, each under its own `service` label (OBS-3). Each binary names its OTLP `service.name` `oxb-<service>` (OBS-2). |
| EXC-21 | The **event log** is NATS JetStream (decision D1). Each engine shard reads one command stream and writes one event stream; subjects `cmd.<engine>.<shard>` and `evt.<engine>.<shard>`, with stream sequence = engine sequence. In `single` mode an in-process log with the same trait (`EventLog`) replaces JetStream. The trait (crate `oxb_infra_eventlog`) has `append(subject, msgId, payload, expectLast)`, `lastSeq` and `read(subject, from)` (replay then live tail); a repeated `msgId` returns the first sequence and adds nothing (JetStream: `Nats-Msg-Id` over the stream's duplicate window, default 2 min); `expectLast` refuses the append with `WrongLastSequence` unless the subject's last sequence matches, so one writer per shard. JetStream keeps one stream per subject (`CMD_<engine>_<shard>`, `EVT_<engine>_<shard>`), file storage. |
| EXC-22 | Engines are **deterministic**: the same command sequence from the same snapshot produces byte-identical events (no wall clock, no random, no hash-map iteration order in output; time comes in the command). Proven by a replay test per engine. |
| EXC-23 | Each engine shard owns one or more symbols; one symbol is on one shard; one thread per symbol book (SPT-1). The shard map is config (`ENGINE_SHARDS`, `SYMBOL=shard` pairs separated by commas, e.g. `BTCUSDT=0,ETHUSDT=1`; a symbol listed twice is refused; spot and perp symbols share the map, and its default `BTCUSDT=0,ETHUSDT=0,BTCUSDTPERP=0,ETHUSDTPERP=0` names the seeded markets of both), changed only with the engine stopped (rebalance in v2). |
| EXC-24 | An engine snapshots its full state every `SNAPSHOT_EVERY` events (default 10 000) and at clean shutdown to object storage, keyed by the last event sequence (with `EVENTLOG_DRIVER=jetstream` the matching service refuses to start without `S3_BUCKET`, `S3_ACCESS_KEY_ID` and `S3_SECRET_ACCESS_KEY`, naming the missing ones); restart = load newest snapshot + replay the command stream after it. Recovery time to ready ≤ 5 s for 1 M events of backlog on reference hardware. |
| EXC-25 | The `api` replicas hold no state between requests: sessions in Postgres/Redis, realtime fan-out through Redis or NATS pub/sub, rate limits in Redis. Any replica can serve any request; deploy mode `cluster` is the production default, `single` is for dev and the demo. |
| EXC-26 | Writes that must reach another service go through a **transactional outbox** (Postgres table written in the same transaction, relayed to the log at least once); consumers are idempotent on the message id. The outbox is `outbox_events` of `oxb_infra_events` (ENG-589): its relay runs in the worker role and enqueues one job per listening lane; `forward_to_log` is the listener that appends an event's payload to the event log (EXC-21) with the event id as the message id, so a redelivery is stored once. Cluster runtime: `DEPLOY_MODE=cluster` refuses to boot unless `CACHE_DRIVER`, `PUBSUB_DRIVER` and `QUEUE_DRIVER` are `redis` and `REDIS_URL` is set, so realtime fan-out (`oxb_infra_realtime` on `oxb_infra_pubsub`) and rate limits (`oxb_infra_ratelimit` on `oxb_infra_cache`) are shared by every replica (ENG-584). |
| EXC-27 | Benchmarks (criterion, `cargo bench`) per engine with targets on reference hardware (8-core x86, one shard): spot matching ≥ 200 k orders/s per symbol, p99 command-to-event ≤ 1 ms in-process; risk mark recompute for 100 k positions ≤ 50 ms; ledger-writer ≥ 20 k postings/s batched. A run below 80 % of a target fails the bench gate of the engine's plan. |
| EXC-28 | Backpressure everywhere: bounded channels between tasks, an engine stops reading commands when its event publish lags `ENGINE_MAX_INFLIGHT` (default 1 024, SPT-26); the gateway rejects new orders with `ENGINE_BUSY` (503) rather than queueing without bound. |

## Observability

| ID | Rule |
|---|---|
| OBS-1 | All services use `tracing` with JSON logs (`LOG_FORMAT=json`), one span per request / command, carrying `request_id`, `member_id` (never email), `symbol`, `order_id`. The HTTP middleware opens the `request` span of every request and the queue the `job` span of every job run (`oxb_kernel_core::span`; a job's `request_id` is the job id, and it also carries `job` and `attempt`), both enabled at every `LOG_LEVEL`. `member_id` is recorded when the caller authenticates (bearer token or API key), and for a job whose payload names its member (`userId` / `memberId`). A log field has one name: the cause of a failure is `error` (never `err`), a member id `member_id` (never `user_id`). |
| OBS-2 | OpenTelemetry traces export over OTLP when `OTEL_EXPORTER_OTLP_ENDPOINT` is set; the trace context crosses the event log in message headers. |
| OBS-3 | Prometheus metrics on `/metrics` per service: request rate / latency histograms, engine command lag, events/s, book depth, ledger postings/s, reconciliation drift, feed staleness, WebSocket clients and dropped messages. |
| OBS-4 | The demo compose ships Prometheus + Grafana with one dashboard per service, provisioned from files in `deploy/`. |
| OBS-5 | Logs never contain secrets, OTPs, private keys, mnemonics, full addresses of members in error text, or raw request bodies of auth routes. |

## Decisions

| ID | Rule |
|---|---|
| EXC-90 | D1 event log: **NATS JetStream** over Kafka/Redpanda: one small binary, built-in KV and object store for snapshots, per-subject ordering, simple self-hosting; Kafka's ecosystem is not needed at this scale. ADR `docs/adr/0002-event-log-nats-jetstream.md`. |
| EXC-91 | D2 numbers: minor units `i128` for amounts, `rust_decimal` for prices (EXC-10). ADR `docs/adr/0003-money-minor-units-and-decimal-prices.md`. |
| EXC-92 | D3 engines as separate processes sharded by symbol, event-sourced, with a single-process mode for dev (EXC-20..24). ADR `docs/adr/0004-engines-sharded-event-sourced-processes.md`. |
| EXC-93 | D4 ledger in Postgres, double-entry, append-only, partitioned by month (LED). ADR `docs/adr/0005-ledger-in-postgres-double-entry.md`. |
| EXC-94 | D5 chain: EVM Sepolia only, signer behind a trait, real keys outside the repo (WAL, SEC). ADR `docs/adr/0006-evm-sepolia-signer-trait.md`. |
| EXC-95 | D6 commits keep the repo format `<area>: <what>` (ENG-533), which reads as a conventional commit with the area as scope type; release notes come from CHANGELOG.md, not commit parsing. |
| EXC-96 | D7 binary payout is fixed per symbol (default 85 %), tie (close == open) refunds the stake. |
| EXC-97 | D8 binary price source is the index price (median of three external feeds, MKD-1), never one exchange. |
| EXC-98 | D9 deploy `single` for dev/demo, `cluster` for production (EXC-25); the demo is one `docker compose up`. |

## Parity notes

Oxbourse follows the **industry conventions** of large centralised exchanges for behaviour and API
shapes (decision EXC-99): a trader or a ccxt-style client used to a mainstream exchange finds the
same concepts. The repo names no exchange as a model, and uses no other exchange's name, logo,
branding or text; external exchanges are named only as price-feed sources (MKD-1).

| ID | Rule |
|---|---|
| EXC-99 | D10 industry conventions as the reference model: each area spec has a *Parity notes* section listing what matches, what changes and what is out of scope. |
| EXC-100 | D11 two API surfaces: the **native API** (`/v1/...`, foundation rules ENG-58..66, Orval clients) used by the web app, and a **compat API** (`/api/v3/...` spot, `/fapi/v1/...` futures, in the widespread path, params, field names, error `{code,msg}` and HMAC signing) as a thin adapter over the same services, so ccxt-style clients adapt by changing the base URL. The compat API is documented in its own OpenAPI file and is not read by Orval (XAP-30). |

Matches: product split (spot, USDT-M perps), exchangeInfo-style symbol filters, order types and
params, mark/index method, funding 8h, liquidation + insurance fund + ADL, stream names.
Changes: binary options (not a mainstream exchange product), Sepolia only, own brand, decimal strings
in the native API. Out of scope: coin-M futures, options, margin (borrow) trading, earn, P2P,
sub-accounts, VIP fee tiers (v1).
