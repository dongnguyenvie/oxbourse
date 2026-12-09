# @repo/compat-contract

Dev-only contract suite of the compat API (XAP-32): a ccxt exchange class of the widespread
`/api/v3` spot layout, subclassed with the Oxbourse base URLs and the `X-OXB-APIKEY` header
(`src/oxbourse-exchange.mjs`), runs exchangeInfo, the public reads, balances, place / query /
cancel orders, trades between two members, the error classes (XAP-33) and the user data stream
(XAP-35) against a running server. Private package, never published; `ccxt` is its only
dependency.

The class is found at runtime by its URL shape, so the repository never names the reference
exchange; every host of that class points at the test server, so no request (and no key) leaves
it.

```bash
# a Postgres the suite may write to (it creates and drops one database per run)
TEST_DATABASE_URL=postgresql://user:password@localhost:5432/oxbourse \
  pnpm --filter @repo/compat-contract test:contract
```

The suite starts `oxb_app`'s example `compat_contract_server` (`apps/rust-api/crates/app/examples`):
the whole `single` deploy on the memory drivers, the development spot markets, two members funded
by a ledger adjustment, each with a `READ`+`TRADE` and a `READ` API key. It prints one JSON line
with the base URL and the keys, and runs until its stdin closes. Without `TEST_DATABASE_URL` the
suite is skipped. Positions belong to the futures plan.
