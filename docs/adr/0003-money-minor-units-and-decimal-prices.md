# 0003 Amounts in i128 minor units, prices in rust_decimal

- Status: accepted
- Date: 2026-12-09
- Spec: EXC-91, EXC-10

## Context

Money code must be exact and deterministic: engines replay to byte-identical events (EXC-22), and the
ledger must balance to the unit. Binary floating point cannot hold decimal amounts without error.
Assets differ in scale (USDT 6, BTC 8, ETH 18 on chain), and ETH in wei overflows 64-bit integers
once aggregated.

## Decision

Amounts are integers in an asset's minor units: `i128` in Rust, `numeric(39,0)` in Postgres, decimal
strings in JSON. Prices and rates are `rust_decimal::Decimal` with a fixed per-symbol tick. `f32` and
`f64` never hold money, price, size or rate; `clippy::float_arithmetic` is denied in engine, ledger
and risk crates. Rounding is explicit, by named mode, in one money crate.

## Consequences

- No rounding drift and no float non-determinism in replay.
- JSON carries strings, because JavaScript numbers cannot hold `i128`; the TypeScript side uses shared helpers in `packages/core`.
- Every conversion between minor units and decimals goes through the money crate, which is the one place to audit.
- `i128` is wider than needed for most amounts; the cost is accepted for uniformity across assets.
