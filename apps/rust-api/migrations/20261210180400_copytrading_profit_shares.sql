-- Profit shares (copy-trading.md CPY-30..CPY-34), OXB-9.4.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): the copier and lead ids are bare uuids; the table is
-- listed in the user-data registry. Money is integer minor units of USDT.

-- copy_profit_shares: one settlement of a copy wallet's profit above its high-water mark
-- (CPY-31). A row is written in the same transaction as the ledger entry keyed
-- `copy-share:<portfolio_id>:<copier_id>:<period>` and the move of `copy_wallets.high_water_mark`,
-- so a settlement happens at most once per (portfolio, copier, period).
--   period: `YYYY-MM-DD` (the UTC day the daily settlement closes), `close-<walletId>` (the
--   settlement when the wallet closes) or `detach-<walletId>` (an unfollow that keeps the
--   positions, CPY-33).
--   equity: the realized funds of the wallet read at settlement; profit = equity − hwm_before > 0.
--   share = floor(profit × rate_bps / 10 000); hwm_after = equity − share.
CREATE TABLE "copy_profit_shares" (
    "id" UUID NOT NULL,
    "wallet_id" UUID NOT NULL,
    "portfolio_id" UUID NOT NULL,
    "copier_id" UUID NOT NULL,
    "lead_id" UUID NOT NULL,
    "period" TEXT NOT NULL,
    "rate_bps" INTEGER NOT NULL,
    "equity" BIGINT NOT NULL,
    "hwm_before" BIGINT NOT NULL,
    "profit" BIGINT NOT NULL,
    "share" BIGINT NOT NULL,
    "hwm_after" BIGINT NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "copy_profit_shares_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "copy_profit_shares_rate" CHECK ("rate_bps" BETWEEN 0 AND 2000),
    CONSTRAINT "copy_profit_shares_amounts" CHECK ("profit" > 0 AND "share" >= 0
        AND "share" <= "profit" AND "hwm_after" > "hwm_before")
);
CREATE UNIQUE INDEX "copy_profit_shares_period_key" ON "copy_profit_shares" ("portfolio_id", "copier_id", "period");
CREATE INDEX "copy_profit_shares_wallet_idx" ON "copy_profit_shares" ("wallet_id", "created_at" DESC);
CREATE INDEX "copy_profit_shares_lead_idx" ON "copy_profit_shares" ("lead_id", "created_at" DESC, "id" DESC);
