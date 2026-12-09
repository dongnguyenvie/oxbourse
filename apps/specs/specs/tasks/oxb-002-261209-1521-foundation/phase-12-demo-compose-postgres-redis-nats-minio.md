---
title: "OXB-2.12 Demo compose: Postgres, Redis, NATS, MinIO, Mailpit, Prometheus, Grafana"
id: OXB-2.12
kind: phase
plan: OXB-2
status: done
area: infra
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-12
blocked_by: [OXB-2.11]
specs: [OSS-10, OBS-4]
created: 2026-12-09
updated: "2026-12-09"
order: 12
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-2.12 Demo compose: Postgres, Redis, NATS, MinIO, Mailpit, Prometheus, Grafana

Plan: [OXB-2](./plan)

## Goal

`docker compose up` starts the stack and the provisioned dashboards.

## Spec

OSS-10, OBS-4; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `docker-compose.yml`, `deploy/Dockerfile.demo`, `deploy/prometheus/prometheus.yml`, `deploy/grafana/provisioning/**`, `deploy/grafana/dashboards/<service>.json` (8)
- Modify: this ticket

## Steps

1. Compose with Postgres, Redis, NATS JetStream, MinIO (+bucket init), Mailpit, `migrate` and `seed` jobs, the `exchange` (`oxb_bin_single --mm-bot`), Prometheus, Grafana.
2. Provision the datasource and one dashboard per service from `deploy/`.

## Acceptance

- [x] `docker-compose.yml` parses; dashboards are valid JSON, one per EXC-20 service (OBS-4)

## Gates

- [x] `pnpm gates:infra`

## Notes

- `NATS_URL`, `TRADING_MODE=paper` and `MARKET_FEED=replay` are not read by config yet; align the names when the config keys land. Not run: `docker compose up` (no Docker run in this phase).
- `apps/rust-api/Dockerfile` builds only api/worker/cli, so `deploy/Dockerfile.demo` builds `oxb_bin_single`.
- README quick start (OSS-10) is not in this ticket's files; the coordinator should add it.
- Dashboards use `http_requests_total` / `http_request_duration_seconds` with `service` labels as in `metrics.rs`; panel set is minimal.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: demo compose, deploy/ Prometheus+Grafana provisioning, 8 dashboards, demo Dockerfile
