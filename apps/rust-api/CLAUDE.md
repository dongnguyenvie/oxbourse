# apps/rust-api

The Rust REST API and engines: one Cargo workspace (axum + utoipa + sqlx, OpenAPI 3.1), port 7001.
This page is an index (ENG-536); rules live in
`apps/specs/specs/oxbourse/engineering.md` (*Rust API*, ENG-580..599).

## Read first

| For | Read |
|---|---|
| Layout, layers, ports and wiring, adding a module | `docs/rust-api-architecture.md` |
| Commands, env, running and testing | `apps/rust-api/README.md` |
| Business behaviour | the module spec in `apps/specs/specs/oxbourse/` (start at `_index.md`) |
| A module to copy the shape of | `crates/modules/appconfig` |

## Rules that bite

- Spec first (ENG-531); generators first, `pnpm gen --help` (ENG-510).
- Crate edges and layers are checked: a module uses another only through its `_port` and a consumer
  trait; adapters are `crates/app/src/adapters/<consumer>_<provider>.rs` (ENG-581..583).
- No module reads another module's tables (ENG-567); a table with a member id is listed in the
  users registry (ENG-129).
- The API writes the contract, `openapi.yaml`, with `pnpm --filter rust-api openapi` (ENG-592).
- A schema change is a new migration, `pnpm gen rust:migration <module> <what>` (ENG-400, ENG-550).

## Gates

`pnpm gates:rust` (ENG-594), plus `pnpm --filter rust-api check:enums`, `check:schema-names`,
`check:migrations` and `check:user-data` when you touch what they check (ENG-532). Tests run only
in test tickets (ENG-441).
