-- Copy wallets (copy-trading.md CPY-10..CPY-14), OXB-9.2.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): the copier id, the portfolio id and the asset id are bare
-- uuids; the table is listed in the user-data registry. Money is integer minor units of USDT.

-- copy_wallets: the isolated futures sub-account of a copier for one lead portfolio (CPY-10). The
-- funds sit on the ledger account `system:copy:<id>` (futures wallet, available), so the copier's
-- own futures wallet never mixes with copied activity. A copier has at most one wallet that is
-- not `closed` per portfolio; a closed wallet stays as history.
--   status: active (mirrored), stopped (max loss stop, CPY-13), unfollowing (positions are being
--   closed, then the funds return), detached (unfollowed with positions left open as the copier's
--   own, no longer mirrored), closed (funds returned).
--   mode: fixed_amount (fixed_margin per mirrored order) or fixed_ratio (CPY-11).
--   leverage 0 follows the lead's; take_profit_bps, stop_loss_bps and max_loss_bps 0 are off.
--   invested is the net amount put in; high_water_mark starts at it (CPY-30).
CREATE TABLE "copy_wallets" (
    "id" UUID NOT NULL,
    "copier_id" UUID NOT NULL,
    "portfolio_id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "status" TEXT NOT NULL DEFAULT 'active',
    "stop_reason" TEXT,
    "mode" TEXT NOT NULL,
    "fixed_margin" BIGINT,
    "leverage" INTEGER NOT NULL DEFAULT 0,
    "take_profit_bps" INTEGER NOT NULL DEFAULT 0,
    "stop_loss_bps" INTEGER NOT NULL DEFAULT 0,
    "max_loss_bps" INTEGER NOT NULL DEFAULT 0,
    "invested" BIGINT NOT NULL,
    "high_water_mark" BIGINT NOT NULL,
    "close_positions" BOOLEAN,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "closed_at" TIMESTAMPTZ(6),
    CONSTRAINT "copy_wallets_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "copy_wallets_status" CHECK ("status" IN ('active', 'stopped', 'unfollowing', 'detached', 'closed')),
    CONSTRAINT "copy_wallets_mode" CHECK ("mode" IN ('fixed_amount', 'fixed_ratio')),
    CONSTRAINT "copy_wallets_fixed_margin" CHECK (("mode" = 'fixed_amount') = ("fixed_margin" IS NOT NULL) AND ("fixed_margin" IS NULL OR "fixed_margin" > 0)),
    CONSTRAINT "copy_wallets_leverage" CHECK ("leverage" BETWEEN 0 AND 125),
    CONSTRAINT "copy_wallets_take_profit" CHECK ("take_profit_bps" BETWEEN 0 AND 100000),
    CONSTRAINT "copy_wallets_stop_loss" CHECK ("stop_loss_bps" BETWEEN 0 AND 10000),
    CONSTRAINT "copy_wallets_max_loss" CHECK ("max_loss_bps" BETWEEN 0 AND 10000),
    CONSTRAINT "copy_wallets_invested" CHECK ("invested" > 0 AND "high_water_mark" >= 0)
);
CREATE UNIQUE INDEX "copy_wallets_open_key" ON "copy_wallets" ("copier_id", "portfolio_id")
    WHERE "status" <> 'closed';
CREATE INDEX "copy_wallets_copier_idx" ON "copy_wallets" ("copier_id", "created_at" DESC, "id" DESC);
CREATE INDEX "copy_wallets_portfolio_idx" ON "copy_wallets" ("portfolio_id", "status");
