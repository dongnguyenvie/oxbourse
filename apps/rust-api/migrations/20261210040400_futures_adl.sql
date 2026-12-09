-- Auto-deleveraging: each ADL decision of the risk service applied once (RSK-52), OXB-10.4.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- The decision itself (the bankrupt position, the ranked reductions and the marks it used) is
-- recorded on evt.risk_<symbol>.0 (RSK-54); this row is written in the transaction that moves the
-- positions and posts their ledger entries, so a decision is applied at most once.

-- futures_adl_applied: one row per applied ADL decision.
CREATE TABLE "futures_adl_applied" (
    "id" TEXT NOT NULL,
    "symbol" TEXT NOT NULL,
    "price_ticks" BIGINT NOT NULL,
    "lots" BIGINT NOT NULL,
    "reductions" INTEGER NOT NULL,
    "applied_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_adl_applied_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "futures_adl_applied_symbol_fkey" FOREIGN KEY ("symbol")
        REFERENCES "futures_markets" ("symbol") ON DELETE CASCADE
);
CREATE INDEX "futures_adl_applied_symbol_idx" ON "futures_adl_applied" ("symbol", "applied_at");
