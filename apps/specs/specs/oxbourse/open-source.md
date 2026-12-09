---
title: Open source
description: Licence, attribution, community files, ADRs, documentation, Rust code quality, versioning and the one-command demo.
order: 42
prefixes: [OSS]
covers: 'MIT licence, third-party code and attribution, README disclaimer, CONTRIBUTING, CODE_OF_CONDUCT, ADRs, docs on public crates, clippy, MSRV, semver, CHANGELOG, compose demo, go-public checklist'
---

# Open source

| ID | Rule |
|---|---|
| OSS-1 | The repo is MIT (`LICENSE`; `NOTICE` keeps third-party attribution); every crate and package declares `license = "MIT"`. Copied Apache-2.0 code keeps its licence header and NOTICE text. |
| OSS-2 | README states: education and self-hosting, not a custodial service, testnet only by default, binary options are restricted or illegal in many jurisdictions and operators are responsible for compliance, no warranty. |
| OSS-3 | Third-party code is copied only from MIT, Apache-2.0 or BSD sources, with the original licence header and a line in `THIRD_PARTY.md` (source URL, commit, licence). AGPL, LGPL, GPL, SSPL or unknown-licence sources are ideas only. |
| OSS-4 | `CONTRIBUTING.md` (setup, gates, commit format EXC-95, DCO sign-off), `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), `SECURITY.md` (SEC-6). |
| OSS-5 | Architecture decisions are ADRs in `docs/adr/NNNN-title.md` (context, decision, consequences, status); the decision rows of the spec (EXC-90..98) link them. |
| OSS-6 | Library crates (`crates/engines/*`, `crates/infra/*`, `crates/kernel/*`, `*_port`) set `#![deny(missing_docs)]` and document every public item with an example where it helps; `cargo doc` builds without warnings. |
| OSS-7 | Clippy runs with `-D warnings`; engine, ledger and risk crates also enable `clippy::pedantic` (with listed allows) and deny `float_arithmetic`, `unwrap_used`, `expect_used`, `panic` outside tests. |
| OSS-8 | MSRV is the toolchain in `rust-toolchain.toml`, stated in README and `Cargo.toml` `rust-version`. |
| OSS-9 | Versions follow semver from `0.1.0`; `CHANGELOG.md` (Keep a Changelog) gets an entry per user-visible change; a release tags `vX.Y.Z`. |
| OSS-10 | `docker compose up` on a clean machine starts the whole demo (Postgres, Redis, NATS, MinIO, Mailpit, all services in paper + replay-feed mode, Prometheus, Grafana) with seeded symbols and the market-maker bot; documented in README quick start. |
| OSS-11 | Go-public checklist (`docs/go-public.md`): gitleaks over full history, licence audit (`cargo deny check licenses`), enable secret scanning (SEC-8), remove internal hostnames, set SECURITY contact. |
