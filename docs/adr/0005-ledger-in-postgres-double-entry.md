# 0005 Ledger in Postgres, double-entry, append-only

- Status: accepted
- Date: 2026-12-09
- Spec: EXC-93

## Context

Binary options, spot and perps must share one source of truth for balances. Money must never be
created or lost by a bug, and every balance must be explainable from history. The platform already
runs on Postgres, and engines hold market state, not balances.

## Decision

The ledger is a double-entry, append-only set of Postgres tables: every posting debits and credits
accounts for the same total, corrections are new reversing entries, and the tables are partitioned by
month. A `ledger-writer` service applies engine events to it; balances are derived from postings.
Details are in the ledger spec (LED).

## Consequences

- Reconciliation is a query: the sum of postings per asset is zero, and drift is a metric.
- History is immutable and auditable; storage grows, which monthly partitions keep manageable.
- One ledger serves all three products, so wallets move between them by postings, not copies.
- Throughput is bounded by Postgres writes; the writer batches by engine event.
