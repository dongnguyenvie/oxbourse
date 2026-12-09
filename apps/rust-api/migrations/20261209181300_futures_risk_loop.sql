-- The risk service loop of the futures module (RSK-28, RSK-34), OXB-8.13.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

-- futures_funding_applied: each funding event of evt.funding_<symbol>.0 whose payments moved the
-- position margins and posted their ledger entries, in that same transaction (RSK-34).
CREATE TABLE "futures_funding_applied" (
    "symbol" TEXT NOT NULL,
    "funding_time" BIGINT NOT NULL,
    "payments" INTEGER NOT NULL,
    "applied_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_funding_applied_pkey" PRIMARY KEY ("symbol", "funding_time")
);
