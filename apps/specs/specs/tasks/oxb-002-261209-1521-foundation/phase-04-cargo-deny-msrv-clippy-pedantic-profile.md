---
title: "OXB-2.4 cargo-deny, MSRV, clippy pedantic profile and missing_docs for library crates"
id: OXB-2.4
kind: phase
plan: OXB-2
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-4
blocked_by: [OXB-1.1]
specs: [SEC-10, OSS-6, OSS-7, OSS-8]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 10
---

# OXB-2.4 cargo-deny, MSRV, clippy pedantic profile and missing_docs for library crates

Plan: [OXB-2](./plan)

## Goal

`deny.toml`, `rust-version`, workspace lints and a gates:rust step for cargo deny are in place and green.

## Spec

SEC-10, OSS-6, OSS-7, OSS-8; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/deny.toml`, `apps/rust-api/tools/check_lint_profile/check-lint-profile.mjs`
- Modify: `apps/rust-api/Cargo.toml` and every crate `Cargo.toml` (`rust-version`), `apps/rust-api/rust-toolchain.toml`, `apps/rust-api/package.json` (`check:lint-profile`, `check:deny`), root `package.json` (`gates:rust`), `lib.rs` of every kernel / infra / `*_port` crate (`#![deny(missing_docs)]` and the docs it needs), `crates/kernel/money/Cargo.toml` (strict profile), READMEs, `open-source.md` (OSS-6..8), `security.md` (SEC-10)

## Steps

1. `rust-toolchain.toml` pins 1.99.1; `[workspace.package] rust-version = "1.99.1"`; every crate has `rust-version.workspace = true` (OSS-8).
2. `deny.toml`: advisories, licences (MIT / Apache / BSD family), bans (openssl, native-tls), sources (crates.io only); open advisories ignored with reason and expiry 2027-01-31 (SEC-10).
3. `#![deny(missing_docs)]` in every library crate and the docs it needed (OSS-6); `cargo doc` clean with `-D warnings`.
4. Strict clippy profile (pedantic, float_arithmetic, unwrap_used, expect_used, panic) as a `[lints.clippy]` block in `kernel/money`, the template for engine, ledger and risk crates (OSS-7).
5. `check:lint-profile` (MSRV, missing_docs, strict block) and `check:deny` wired into `gates:rust`; spec and README updated.

## Acceptance

- [x] `pnpm gates:rust` green, including `cargo deny check` and `check:lint-profile`.
- [x] `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` is clean.

## Gates

- [x] `pnpm gates:rust` (after merging `plan/oxb-2`).

## Notes

- `cargo deny check` fails on real advisories today (rsa, rustls 0.21 / rustls-webpki 0.101 / h2 0.3 through aws-sdk-s3, zip, lettre, url, curve25519-dalek, serde_json, yanked serde and pin-project-lite, chrono unmaintained). They are ignored in `deny.toml` with a reason and expiry 2027-01-31; a dependency-bump ticket must remove them (Cargo.toml exact pins are not this phase's files).
- Many docs added for OSS-6 are name-derived (`/// Var.` on fields, `/// Seconds.`-style replaced on methods); a docs pass should enrich them. `kernel/core` `enums.rs` allows missing docs on variants.
- New crates from other phases must carry `rust-version.workspace = true`, `#![deny(missing_docs)]` (kernel / infra / `*_port`) and, for engine / ledger / risk, the strict lint block, or `check:lint-profile` fails after the merge. `Dockerfile` still uses `rust:slim`; rustup there installs the pinned toolchain.
- `cargo-deny` must be installed (`cargo install cargo-deny --locked`); `cargo doc` is not in `gates:rust` (slow).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 10m: cargo-deny policy, MSRV 1.99.1 pinned, missing_docs on library crates, strict clippy profile (kernel/money) with check:lint-profile, wired into gates:rust
