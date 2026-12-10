---
title: OXB-15.41 Deploy fixes
id: OXB-15.41
kind: phase
plan: OXB-15
status: done
area: infra
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-41
blocked_by: []
specs: [OSS-10, EXC-23, PAP-12, ENG-545]
created: 2026-12-10
updated: "2026-12-10"
order: 41
started: "2026-12-10"
finished: "2026-12-10"
minutes: 29
---

# OXB-15.41 Deploy fixes

Plan: [OXB-15](./plan)

## Goal

A fresh demo deploy works with no manual patching: both images build from a clean checkout,
`cargo deny` passes, and the demo stack starts with spot and futures market data.

## Spec

OSS-10 (the compose demo), EXC-23 (`ENGINE_SHARDS`), PAP-12 (`MM_*`), ENG-545 (the contract file is
generated, never committed), SEC-10 (advisories).

## Files owned

- Create: the web image's Dockerfile under `deploy/`
- Modify: both Dockerfiles, `.dockerignore`,
  `docker-compose.yml`, `apps/rust-api/.env.example`, the `ENGINE_SHARDS` default in
  `oxb_kernel_config`, the startup checks of `oxb_app`

## Steps

1. lettre past RUSTSEC-2026-0665..0668: already on the plan branch (0.11.26), merged in.
2. Dockerfiles: the email stage installs without the root `prepare` hook; drop the features of crates
   that do not exist; the web build generates `openapi.yaml` itself.
3. The single process starts, or says which variable is missing, without S3 or the `MM_*` variables.
4. `ENGINE_SHARDS` names the perps by default.
5. Found while proving it: compose ran `cli migrate` (needs `migrate up`); the demo's memory event
   log lost the books on restart (now JetStream + MinIO); `cargo chef cook` built with the floating
   `rust:slim` compiler (images now pin 1.99.1).

## Acceptance

- [x] `cargo deny check` passes.
- [x] Both Dockerfiles and the web image build from a clean checkout.
- [x] The demo stack starts, and spot and futures both show market data.

## Gates

- [x] `pnpm gates:rust`, `pnpm gates:web`, `pnpm lint:spec`, `pnpm task check`

## Notes

- The replay fixture has BTCUSDT ticks only: in the demo ETHUSDT has no index, mark or quotes.
- The market maker quotes spot only (PAP-10 also names perps): the perp books are empty until a
  member places an order.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 29m: lettre 0.11.26 from the plan branch; the three images build (demo, api, web); demo stack proven with Docker: spot book and fill, perp resting order and mark price, both kept across a restart
