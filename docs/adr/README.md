# Architecture decision records

Architecture decisions are ADRs in `docs/adr/NNNN-title.md` (OSS-5). One decision per file, numbered
in order and never renumbered; a changed decision gets a new ADR that supersedes the old one, and the
old file keeps its text with the status updated. Start from [template.md](template.md). The decision
rows of the spec (EXC-90..98) link the ADRs; the rule itself lives in the spec, the ADR keeps the reasons.

| ADR | Decision | Status | Spec |
|---|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions as ADRs | accepted | OSS-5 |
| [0002](0002-event-log-nats-jetstream.md) | Event log is NATS JetStream | accepted | EXC-90, EXC-21 |
| [0003](0003-money-minor-units-and-decimal-prices.md) | Amounts in `i128` minor units, prices in `rust_decimal` | accepted | EXC-91, EXC-10 |
| [0004](0004-engines-sharded-event-sourced-processes.md) | Engines are event-sourced processes sharded by symbol | accepted | EXC-92, EXC-20..24 |
| [0005](0005-ledger-in-postgres-double-entry.md) | Ledger in Postgres, double-entry, append-only | accepted | EXC-93 |
| [0006](0006-evm-sepolia-signer-trait.md) | Chain is EVM Sepolia only, signer behind a trait | accepted | EXC-94 |
