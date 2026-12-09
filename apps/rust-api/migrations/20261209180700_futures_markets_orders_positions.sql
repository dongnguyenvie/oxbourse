-- Futures markets, orders, trades, positions and margin changes (FUT-1, FUT-2, FUT-11..17), OXB-8.7.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): asset ids and member ids are bare uuids.
-- Money columns are settle-asset minor units (NUMERIC(39, 0), EXC-10); sizes and prices decimals.

CREATE TYPE "futures_market_status" AS ENUM ('trading', 'reduce_only', 'halted');

-- futures_markets: one perp symbol, its filters and its margin bracket (FUT-1, RSK-6, FUT-11).
CREATE TABLE "futures_markets" (
    "symbol" TEXT NOT NULL,
    "base_code" TEXT NOT NULL,
    "settle_asset_id" UUID NOT NULL,
    "settle_code" TEXT NOT NULL,
    "settle_scale" SMALLINT NOT NULL,
    "tick_size" NUMERIC(38, 18) NOT NULL,
    "step_size" NUMERIC(38, 18) NOT NULL,
    "min_notional" NUMERIC(38, 18) NOT NULL DEFAULT 0,
    "price_band_bps" INTEGER NOT NULL DEFAULT 1000,
    "maker_fee_bps" INTEGER NOT NULL DEFAULT 2,
    "taker_fee_bps" INTEGER NOT NULL DEFAULT 5,
    "market_max_slippage_bps" INTEGER NOT NULL DEFAULT 500,
    "max_leverage" INTEGER NOT NULL DEFAULT 20,
    "mmr_bps" INTEGER NOT NULL DEFAULT 50,
    "status" "futures_market_status" NOT NULL DEFAULT 'trading',
    "last_price" NUMERIC(38, 18),
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_markets_pkey" PRIMARY KEY ("symbol"),
    CONSTRAINT "futures_markets_symbol_format" CHECK ("symbol" ~ '^[A-Z0-9]{1,20}$'),
    CONSTRAINT "futures_markets_scale" CHECK ("settle_scale" BETWEEN 0 AND 36),
    CONSTRAINT "futures_markets_sizes" CHECK ("tick_size" > 0 AND "step_size" > 0 AND "min_notional" >= 0),
    CONSTRAINT "futures_markets_bps" CHECK (
        "price_band_bps" BETWEEN 0 AND 10000 AND "maker_fee_bps" BETWEEN 0 AND 10000
        AND "taker_fee_bps" BETWEEN 0 AND 10000 AND "market_max_slippage_bps" BETWEEN 0 AND 10000
        AND "mmr_bps" BETWEEN 1 AND 9999
    ),
    CONSTRAINT "futures_markets_leverage" CHECK ("max_leverage" BETWEEN 1 AND 125 AND "max_leverage" * "mmr_bps" < 10000)
);

-- The v1 perps (FUT-1): settle USDT (asset seed WAL-6), contract size 1 base unit.
INSERT INTO "futures_markets" ("symbol", "base_code", "settle_asset_id", "settle_code", "settle_scale", "tick_size", "step_size", "min_notional")
VALUES
    ('BTCUSDTPERP', 'BTC', '0192a000-0000-7000-8000-000000000002', 'USDT', 6, 0.1, 0.001, 5),
    ('ETHUSDTPERP', 'ETH', '0192a000-0000-7000-8000-000000000002', 'USDT', 6, 0.01, 0.01, 5);

-- Engine order ids of perp orders (below LIQUIDATION_ORDER_BIT, RSK-24).
CREATE SEQUENCE "futures_order_id_seq" AS BIGINT START 1;

-- futures_orders: one member order and its state, projected from evt.perp.<shard> (FUT-12, FUT-14).
CREATE TABLE "futures_orders" (
    "id" BIGINT NOT NULL,
    "member_id" UUID NOT NULL,
    "symbol" TEXT NOT NULL,
    "side" TEXT NOT NULL,
    "type" TEXT NOT NULL,
    "time_in_force" TEXT,
    "price" NUMERIC(38, 18),
    "quantity" NUMERIC(38, 18) NOT NULL,
    "reduce_only" BOOLEAN NOT NULL DEFAULT false,
    "leverage" INTEGER NOT NULL,
    "margin_price_ticks" BIGINT NOT NULL,
    "client_order_id" TEXT,
    "idempotency_key" TEXT NOT NULL,
    "status" TEXT NOT NULL DEFAULT 'pending',
    "reject_reason" TEXT,
    "executed_quantity" NUMERIC(38, 18) NOT NULL DEFAULT 0,
    "cumulative_quote_quantity" NUMERIC(38, 18) NOT NULL DEFAULT 0,
    "hold_id" UUID,
    "hold_amount" NUMERIC(39, 0) NOT NULL,
    "hold_taken" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "shard" INTEGER NOT NULL,
    "command_seq" BIGINT,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_orders_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "futures_orders_side" CHECK ("side" IN ('buy', 'sell')),
    CONSTRAINT "futures_orders_type" CHECK ("type" IN ('limit', 'market')),
    CONSTRAINT "futures_orders_tif" CHECK ("time_in_force" IS NULL OR "time_in_force" IN ('gtc', 'ioc', 'fok', 'post_only')),
    CONSTRAINT "futures_orders_status" CHECK ("status" IN ('pending', 'new', 'partially_filled', 'filled', 'canceled', 'expired', 'rejected')),
    CONSTRAINT "futures_orders_hold_amount" CHECK ("hold_amount" >= 0 AND "hold_taken" >= 0 AND "hold_taken" <= "hold_amount"),
    CONSTRAINT "futures_orders_leverage" CHECK ("leverage" >= 1)
);
CREATE UNIQUE INDEX "futures_orders_member_idempotency_key" ON "futures_orders" ("member_id", "idempotency_key");
CREATE UNIQUE INDEX "futures_orders_member_client_order_id_open"
    ON "futures_orders" ("member_id", "client_order_id")
    WHERE "client_order_id" IS NOT NULL AND "status" IN ('pending', 'new', 'partially_filled');
CREATE INDEX "futures_orders_member_created_idx" ON "futures_orders" ("member_id", "created_at" DESC, "id" DESC);
CREATE INDEX "futures_orders_member_open_idx" ON "futures_orders" ("member_id", "symbol")
    WHERE "status" IN ('pending', 'new', 'partially_filled');
CREATE UNIQUE INDEX "futures_orders_command_key" ON "futures_orders" ("shard", "command_seq") WHERE "command_seq" IS NOT NULL;

-- futures_trades: one perp fill, keyed by its place in the event stream, with each side's fee and
-- realized PnL (FUT-13).
CREATE TABLE "futures_trades" (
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
    "maker_fee" NUMERIC(39, 0) NOT NULL,
    "taker_fee" NUMERIC(39, 0) NOT NULL,
    "maker_realized_pnl" NUMERIC(39, 0) NOT NULL,
    "taker_realized_pnl" NUMERIC(39, 0) NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_trades_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "futures_trades_taker_side" CHECK ("taker_side" IN ('buy', 'sell'))
);
CREATE UNIQUE INDEX "futures_trades_event_key" ON "futures_trades" ("shard", "seq", "event_index");
CREATE INDEX "futures_trades_maker_idx" ON "futures_trades" ("maker_member_id", "id" DESC);
CREATE INDEX "futures_trades_taker_idx" ON "futures_trades" ("taker_member_id", "id" DESC);

-- futures_positions: one net isolated position per member and symbol (FUT-2, RSK-4), kept flat
-- with the member's leverage once touched (FUT-15).
CREATE TABLE "futures_positions" (
    "member_id" UUID NOT NULL,
    "symbol" TEXT NOT NULL,
    "size_lots" BIGINT NOT NULL DEFAULT 0,
    "entry_value" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "margin" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "leverage" INTEGER NOT NULL,
    "realized_pnl" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_positions_pkey" PRIMARY KEY ("member_id", "symbol"),
    CONSTRAINT "futures_positions_leverage" CHECK ("leverage" >= 1),
    CONSTRAINT "futures_positions_margin" CHECK ("margin" >= 0),
    CONSTRAINT "futures_positions_entry" CHECK (("size_lots" = 0 AND "entry_value" = 0) OR ("size_lots" <> 0 AND "entry_value" > 0))
);
CREATE INDEX "futures_positions_open_idx" ON "futures_positions" ("symbol", "member_id") WHERE "size_lots" <> 0;

-- futures_margin_changes: each leverage or margin change, once per Idempotency-Key (XAP-2, FUT-16).
CREATE TABLE "futures_margin_changes" (
    "id" BIGSERIAL NOT NULL,
    "member_id" UUID NOT NULL,
    "symbol" TEXT NOT NULL,
    "idempotency_key" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "amount" NUMERIC(39, 0) NOT NULL,
    "leverage" INTEGER,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_margin_changes_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "futures_margin_changes_kind" CHECK ("kind" IN ('leverage', 'add', 'remove'))
);
CREATE UNIQUE INDEX "futures_margin_changes_member_key" ON "futures_margin_changes" ("member_id", "idempotency_key");

-- futures_stream_seqs: the last private message sequence of each member (XAP-21, FUT-17).
CREATE TABLE "futures_stream_seqs" (
    "member_id" UUID NOT NULL,
    "seq" BIGINT NOT NULL DEFAULT 0,
    CONSTRAINT "futures_stream_seqs_pkey" PRIMARY KEY ("member_id")
);

-- futures_projection_cursors: the last record of evt.perp.<shard> applied (FUT-13).
CREATE TABLE "futures_projection_cursors" (
    "shard" INTEGER NOT NULL,
    "last_seq" BIGINT NOT NULL DEFAULT 0,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_projection_cursors_pkey" PRIMARY KEY ("shard")
);
