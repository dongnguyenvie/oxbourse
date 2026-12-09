-- wallet_reconciliation_alerts: an open excursion of the chain balances away from the ledger's
-- liabilities by more than `RECON_TOLERANCE` (WAL-27, WAL-35): raised once when the drift goes
-- above, removed when it is back within.
CREATE TABLE "wallet_reconciliation_alerts" (
    "network_id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "chain_id" BIGINT NOT NULL,
    -- Ledger minor units: Σ liabilities, on-chain hot + cold + unswept, and the signed drift
    -- (on chain − liabilities) when raised.
    "liabilities" NUMERIC(39, 0) NOT NULL,
    "on_chain" NUMERIC(39, 0) NOT NULL,
    "drift" NUMERIC(39, 0) NOT NULL,
    "raised_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_reconciliation_alerts_pkey" PRIMARY KEY ("network_id")
);
