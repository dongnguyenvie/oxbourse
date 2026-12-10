# rust-api

Rust API of the boilerplate: a Cargo workspace (it replaced the earlier Go API, now removed), one module at a
time. Layout, libraries, dependency rules (ENG-580..599) and how to add a module:
[`docs/rust-api-architecture.md`](../../docs/rust-api-architecture.md); agent rules: `CLAUDE.md`.

Crate names are `oxb_<group>_<name>`: `oxb_bin_*` (bins), `oxb_kernel_*`, `oxb_infra_*`, `oxb_mod_*`,
`oxb_app`. Dependencies are pinned once, exact, in `Cargo.toml` `[workspace.dependencies]`.

Commands (from the repo root): `pnpm check:rust` (fmt, clippy, check), `pnpm gates:rust`.
Toolchain and MSRV: `rust-toolchain.toml` pins 1.99.1 and `Cargo.toml` `rust-version` says the same (OSS-8); raise both together.
Dependency policy: `deny.toml` (advisories, licences, bans, sources; SEC-10), run by `pnpm --filter rust-api check:deny` (needs `cargo install cargo-deny --locked`).
Checks: `pnpm --filter rust-api check:lint-profile` (MSRV, `missing_docs`, strict clippy profile; OSS-6..8), `pnpm check:rust-contract`, `pnpm --filter rust-api check:enums`,
`pnpm --filter rust-api check:schema-names`, `pnpm --filter rust-api check:structure`.
Tests (ENG-607): set `TEST_DATABASE_URL` to a migrated Postgres (without it the database suites skip), then
`pnpm test:rust -p <crate>` for the crates you changed, or `pnpm test:rust` for the workspace. Before a
push the integrator runs `pnpm test:rust:full` (256 cases per property; the same as
`PROPTEST_CASES=256 pnpm test:rust`). Both use `cargo-nextest` when installed
(`cargo install cargo-nextest --locked`) and fall back to `cargo test`.
The shared database only grows and the suites slow down with it: drop and migrate it again now and then.
Run: `pnpm --filter rust-api dev` (memory drivers), `pnpm --filter rust-api openapi`.
