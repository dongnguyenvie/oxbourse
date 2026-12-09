# rust-api

Rust API of the boilerplate: a Cargo workspace (it replaced the earlier Go API, now removed), one module at a
time. Layout, libraries, dependency rules (ENG-580..599) and how to add a module:
[`docs/rust-api-architecture.md`](../../docs/rust-api-architecture.md); agent rules: `CLAUDE.md`.

Crate names are `oxb_<group>_<name>`: `oxb_bin_*` (bins), `oxb_kernel_*`, `oxb_infra_*`, `oxb_mod_*`,
`oxb_app`. Dependencies are pinned once, exact, in `Cargo.toml` `[workspace.dependencies]`.

Commands (from the repo root): `pnpm check:rust` (fmt, clippy, check), `pnpm gates:rust`.
Checks: `pnpm check:rust-contract`, `pnpm --filter rust-api check:enums`,
`pnpm --filter rust-api check:schema-names`, `pnpm --filter rust-api check:structure`.
Run: `pnpm --filter rust-api dev` (memory drivers), `pnpm --filter rust-api openapi`.
