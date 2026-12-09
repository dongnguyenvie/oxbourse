-- The mirroring engine (copy-trading.md CPY-20..CPY-28), OXB-9.3.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): the portfolio, wallet, copier and order ids are bare
-- values; copy_mirrors is listed in the user-data registry. Money is integer minor units of USDT;
-- sizes and prices are decimals as in futures (EXC-10).

-- copy_mirror_cursors: the last fill of the lead portfolio's futures account the engine fanned
-- out, per perp shard (CPY-20, CPY-25): (seq, event_index) of `evt.perp.<shard>`.
CREATE TABLE "copy_mirror_cursors" (
    "portfolio_id" UUID NOT NULL,
    "shard" INTEGER NOT NULL,
    "last_seq" BIGINT NOT NULL,
    "last_event_index" INTEGER NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "copy_mirror_cursors_pkey" PRIMARY KEY ("portfolio_id", "shard")
);

-- copy_lead_positions: the lead portfolio's net position per symbol as the fills the engine read
-- built it (CPY-26): it tells an opening fill from a reducing one, from the stream alone.
CREATE TABLE "copy_lead_positions" (
    "portfolio_id" UUID NOT NULL,
    "symbol" TEXT NOT NULL,
    "quantity" NUMERIC(38, 18) NOT NULL DEFAULT 0,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "copy_lead_positions_pkey" PRIMARY KEY ("portfolio_id", "symbol")
);

-- copy_mirrors: one lead fill for one copy wallet (CPY-21..CPY-23, CPY-27): written `pending` with
-- the fill and the wallet's controls at that sequence when the fill is fanned out, then worked by
-- the copier's own queue. Unique per (wallet, lead fill): the futures idempotency key of its
-- orders is `copy:<leadFillKey>:<r|o>` on the wallet's account, so a replay never doubles a copy.
--   status: pending, placed, skipped_min_notional, skipped_margin, skipped_symbol,
--   slippage_canceled (the IOC order filled less than asked at the slippage cap), failed.
--   lead_fill_key: `perp:<shard>:<seq>:<eventIndex>:<m|t>`.
CREATE TABLE "copy_mirrors" (
    "id" BIGSERIAL NOT NULL,
    "wallet_id" UUID NOT NULL,
    "copier_id" UUID NOT NULL,
    "portfolio_id" UUID NOT NULL,
    "lead_fill_key" TEXT NOT NULL,
    "symbol" TEXT NOT NULL,
    "lead_side" TEXT NOT NULL,
    "lead_quantity" NUMERIC(38, 18) NOT NULL,
    "lead_price" NUMERIC(38, 18) NOT NULL,
    "lead_position_before" NUMERIC(38, 18) NOT NULL,
    "lead_equity" NUMERIC(39, 0) NOT NULL,
    "lead_leverage" INTEGER NOT NULL,
    "mode" TEXT NOT NULL,
    "fixed_margin" BIGINT,
    "leverage" INTEGER NOT NULL,
    "take_profit_bps" INTEGER NOT NULL,
    "stop_loss_bps" INTEGER NOT NULL,
    "status" TEXT NOT NULL DEFAULT 'pending',
    "reduce_quantity" NUMERIC(38, 18),
    "reduce_order_id" BIGINT,
    "open_quantity" NUMERIC(38, 18),
    "open_order_id" BIGINT,
    "error" TEXT,
    "attempts" INTEGER NOT NULL DEFAULT 0,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "copy_mirrors_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "copy_mirrors_fill_key" UNIQUE ("wallet_id", "lead_fill_key"),
    CONSTRAINT "copy_mirrors_status" CHECK ("status" IN ('pending', 'placed', 'skipped_min_notional',
        'skipped_margin', 'skipped_symbol', 'slippage_canceled', 'failed')),
    CONSTRAINT "copy_mirrors_lead_side" CHECK ("lead_side" IN ('buy', 'sell')),
    CONSTRAINT "copy_mirrors_mode" CHECK ("mode" IN ('fixed_amount', 'fixed_ratio'))
);
CREATE INDEX "copy_mirrors_pending_idx" ON "copy_mirrors" ("wallet_id", "id") WHERE "status" = 'pending';
CREATE INDEX "copy_mirrors_wallet_idx" ON "copy_mirrors" ("wallet_id", "id" DESC);
