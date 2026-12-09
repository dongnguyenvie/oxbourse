-- Spot markets, orders and trades (SPT-3, SPT-8, SPT-10..14), OXB-7.5.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): asset ids and member ids are bare uuids.

CREATE TYPE "spot_market_status" AS ENUM ('trading', 'halted');

-- spot_markets: one symbol and its filters (SPT-3, SPT-10). Decimal sizes in whole units of the
-- asset; the asset scales are copied from the asset registry when the market is made.
CREATE TABLE "spot_markets" (
    "symbol" TEXT NOT NULL,
    "base_asset_id" UUID NOT NULL,
    "quote_asset_id" UUID NOT NULL,
    "base_scale" SMALLINT NOT NULL,
    "quote_scale" SMALLINT NOT NULL,
    "tick_size" NUMERIC(38, 18) NOT NULL,
    "step_size" NUMERIC(38, 18) NOT NULL,
    "min_notional" NUMERIC(38, 18) NOT NULL DEFAULT 0,
    "price_band_bps" INTEGER NOT NULL DEFAULT 1000,
    "maker_fee_bps" INTEGER NOT NULL DEFAULT 10,
    "taker_fee_bps" INTEGER NOT NULL DEFAULT 10,
    "market_max_slippage_bps" INTEGER NOT NULL DEFAULT 500,
    "status" "spot_market_status" NOT NULL DEFAULT 'trading',
    "last_price" NUMERIC(38, 18),
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "spot_markets_pkey" PRIMARY KEY ("symbol"),
    CONSTRAINT "spot_markets_symbol_format" CHECK ("symbol" ~ '^[A-Z0-9]{1,20}$'),
    CONSTRAINT "spot_markets_assets_differ" CHECK ("base_asset_id" <> "quote_asset_id"),
    CONSTRAINT "spot_markets_scales" CHECK ("base_scale" BETWEEN 0 AND 36 AND "quote_scale" BETWEEN 0 AND 36),
    CONSTRAINT "spot_markets_sizes" CHECK ("tick_size" > 0 AND "step_size" > 0 AND "min_notional" >= 0),
    CONSTRAINT "spot_markets_bps" CHECK (
        "price_band_bps" BETWEEN 0 AND 10000 AND "maker_fee_bps" BETWEEN 0 AND 10000
        AND "taker_fee_bps" BETWEEN 0 AND 10000 AND "market_max_slippage_bps" BETWEEN 0 AND 10000
    )
);

-- Engine order ids (SPT-1: an integer per order, unique across symbols).
CREATE SEQUENCE "spot_order_id_seq" AS BIGINT START 1;

-- spot_orders: one member order and its state, projected from the engine events (SPT-11, SPT-13).
CREATE TABLE "spot_orders" (
    "id" BIGINT NOT NULL,
    "member_id" UUID NOT NULL,
    "symbol" TEXT NOT NULL,
    "side" TEXT NOT NULL,
    "type" TEXT NOT NULL,
    "time_in_force" TEXT,
    "price" NUMERIC(38, 18),
    "quantity" NUMERIC(38, 18),
    "quote_quantity" NUMERIC(38, 18),
    "client_order_id" TEXT,
    "idempotency_key" TEXT NOT NULL,
    "status" TEXT NOT NULL DEFAULT 'pending',
    "reject_reason" TEXT,
    "executed_quantity" NUMERIC(38, 18) NOT NULL DEFAULT 0,
    "cumulative_quote_quantity" NUMERIC(38, 18) NOT NULL DEFAULT 0,
    "hold_id" UUID,
    "hold_asset_id" UUID NOT NULL,
    "hold_amount" NUMERIC(39, 0) NOT NULL,
    "shard" INTEGER NOT NULL,
    "command_seq" BIGINT,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "spot_orders_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "spot_orders_side" CHECK ("side" IN ('buy', 'sell')),
    CONSTRAINT "spot_orders_type" CHECK ("type" IN ('limit', 'market')),
    CONSTRAINT "spot_orders_tif" CHECK ("time_in_force" IS NULL OR "time_in_force" IN ('gtc', 'ioc', 'fok', 'post_only')),
    CONSTRAINT "spot_orders_status" CHECK ("status" IN ('pending', 'new', 'partially_filled', 'filled', 'canceled', 'expired', 'rejected')),
    CONSTRAINT "spot_orders_hold_amount" CHECK ("hold_amount" > 0)
);
CREATE UNIQUE INDEX "spot_orders_member_idempotency_key" ON "spot_orders" ("member_id", "idempotency_key");
CREATE UNIQUE INDEX "spot_orders_member_client_order_id_open"
    ON "spot_orders" ("member_id", "client_order_id")
    WHERE "client_order_id" IS NOT NULL AND "status" IN ('pending', 'new', 'partially_filled');
CREATE INDEX "spot_orders_member_created_idx" ON "spot_orders" ("member_id", "created_at" DESC, "id" DESC);
CREATE INDEX "spot_orders_member_open_idx" ON "spot_orders" ("member_id", "symbol")
    WHERE "status" IN ('pending', 'new', 'partially_filled');
CREATE UNIQUE INDEX "spot_orders_command_key" ON "spot_orders" ("shard", "command_seq") WHERE "command_seq" IS NOT NULL;

-- spot_trades: one fill (SPT-7 `Trade`), keyed by its place in the event stream.
CREATE TABLE "spot_trades" (
    "id" BIGSERIAL NOT NULL,
    "shard" INTEGER NOT NULL,
    "seq" BIGINT NOT NULL,
    "event_index" INTEGER NOT NULL,
    "symbol" TEXT NOT NULL,
    "maker_order_id" BIGINT NOT NULL,
    "taker_order_id" BIGINT NOT NULL,
    "maker_member_id" UUID NOT NULL,
    "taker_member_id" UUID NOT NULL,
    "taker_side" TEXT NOT NULL,
    "price" NUMERIC(38, 18) NOT NULL,
    "quantity" NUMERIC(38, 18) NOT NULL,
    "quote_quantity" NUMERIC(38, 18) NOT NULL,
    "maker_fee" NUMERIC(38, 18) NOT NULL,
    "maker_fee_asset_id" UUID NOT NULL,
    "taker_fee" NUMERIC(38, 18) NOT NULL,
    "taker_fee_asset_id" UUID NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "spot_trades_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "spot_trades_taker_side" CHECK ("taker_side" IN ('buy', 'sell'))
);
CREATE UNIQUE INDEX "spot_trades_event_key" ON "spot_trades" ("shard", "seq", "event_index");
CREATE INDEX "spot_trades_maker_idx" ON "spot_trades" ("maker_member_id", "id" DESC);
CREATE INDEX "spot_trades_taker_idx" ON "spot_trades" ("taker_member_id", "id" DESC);

-- spot_projection_cursors: the last event record of each shard applied to the tables above (SPT-13).
CREATE TABLE "spot_projection_cursors" (
    "shard" INTEGER NOT NULL,
    "last_seq" BIGINT NOT NULL DEFAULT 0,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "spot_projection_cursors_pkey" PRIMARY KEY ("shard")
);
