-- Lead portfolio trading and funding (copy-trading.md CPY-70..CPY-75), OXB-9.12.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- The portfolio's futures account is keyed by the portfolio id (CPY-2, CPY-26); its money is ledger
-- entries only, so this migration adds no money column.

-- copy_lead_portfolios.max_slippage_bps: the portfolio's slippage cap of mirrored orders, bps;
-- NULL takes the global COPY_MAX_SLIPPAGE_BPS of the config (CPY-21, CPY-74).
ALTER TABLE "copy_lead_portfolios" ADD COLUMN "max_slippage_bps" INTEGER;
ALTER TABLE "copy_lead_portfolios" ADD CONSTRAINT "copy_lead_portfolios_max_slippage_bps"
    CHECK ("max_slippage_bps" IS NULL OR "max_slippage_bps" BETWEEN 1 AND 1000);

-- copy_mirrors.slippage_bps: the cap in force at the fill's fan-out, so a copy worked later (or
-- again) prices its orders as at that sequence (CPY-25). Copies written before this migration
-- were priced at the former constant, 50.
ALTER TABLE "copy_mirrors" ADD COLUMN "slippage_bps" INTEGER NOT NULL DEFAULT 50;

-- copy_lead_transfers: the lead's moves of funds into and out of the portfolio's futures account
-- (CPY-70, CPY-71), one per (portfolio, idempotency key); the ledger entry is keyed by the same
-- key (LED-20), so a repeat replays and never moves twice.
--   direction: in (member futures wallet -> portfolio account), out (back).
CREATE TABLE "copy_lead_transfers" (
    "id" UUID NOT NULL,
    "portfolio_id" UUID NOT NULL,
    "member_id" UUID NOT NULL,
    "direction" TEXT NOT NULL,
    "asset_id" UUID NOT NULL,
    "amount" BIGINT NOT NULL,
    "idempotency_key" TEXT NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "copy_lead_transfers_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "copy_lead_transfers_key" UNIQUE ("portfolio_id", "idempotency_key"),
    CONSTRAINT "copy_lead_transfers_direction" CHECK ("direction" IN ('in', 'out')),
    CONSTRAINT "copy_lead_transfers_amount" CHECK ("amount" > 0)
);
CREATE INDEX "copy_lead_transfers_portfolio_idx" ON "copy_lead_transfers" ("portfolio_id", "created_at" DESC, "id" DESC);
