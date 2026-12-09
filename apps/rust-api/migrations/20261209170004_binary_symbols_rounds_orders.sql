-- Binary options: symbols, rounds, orders (BIN-1, BIN-2, BIN-10, BIN-12..15), OXB-5.1.
-- No cross-module foreign keys (ENG-129): user_id, index_symbol and ledger entries are bare columns.
-- Ids (UUID v7) are set by the API. Money is NUMERIC(39,0) in minor units of the quote asset.

CREATE TYPE "binary_round_status" AS ENUM ('scheduled', 'open', 'locked', 'settling', 'settled', 'void');
CREATE TYPE "binary_side" AS ENUM ('up', 'down');
CREATE TYPE "binary_order_status" AS ENUM ('open', 'won', 'lost', 'tie', 'void');

-- binary_symbols: one tradable Up/Down product (BIN-1).
CREATE TABLE "binary_symbols" (
    "id" UUID NOT NULL,
    "code" TEXT NOT NULL,
    "index_symbol" TEXT NOT NULL,
    "round_seconds" INTEGER NOT NULL,
    "payout_rate" NUMERIC(6, 4) NOT NULL DEFAULT 0.85,
    "min_stake" NUMERIC(39, 0) NOT NULL,
    "max_stake" NUMERIC(39, 0) NOT NULL,
    "max_exposure" NUMERIC(39, 0) NOT NULL,
    "enabled" BOOLEAN NOT NULL DEFAULT true,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "binary_symbols_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "binary_symbols_code_format" CHECK ("code" ~ '^[A-Z0-9]{2,12}-[A-Z0-9]{2,12}-[0-9]+M$'),
    CONSTRAINT "binary_symbols_round_seconds" CHECK ("round_seconds" IN (60, 300)),
    CONSTRAINT "binary_symbols_payout_rate" CHECK ("payout_rate" > 0 AND "payout_rate" <= 1),
    CONSTRAINT "binary_symbols_stakes" CHECK ("min_stake" > 0 AND "max_stake" >= "min_stake"),
    CONSTRAINT "binary_symbols_exposure" CHECK ("max_exposure" >= 0)
);
CREATE UNIQUE INDEX "binary_symbols_code_key" ON "binary_symbols" ("code");

-- binary_rounds: one UTC-aligned round (BIN-2, BIN-3, BIN-14). The payout rate is copied at open so
-- a later staff edit never changes a live round.
CREATE TABLE "binary_rounds" (
    "id" UUID NOT NULL,
    "symbol_id" UUID NOT NULL,
    "opens_at" TIMESTAMPTZ(6) NOT NULL,
    "locks_at" TIMESTAMPTZ(6) NOT NULL,
    "settles_at" TIMESTAMPTZ(6) NOT NULL,
    "status" "binary_round_status" NOT NULL DEFAULT 'scheduled',
    "payout_rate" NUMERIC(6, 4) NOT NULL,
    "open_price" NUMERIC(38, 18),
    "open_tick_id" TEXT,
    "close_price" NUMERIC(38, 18),
    "close_tick_id" TEXT,
    "up_stake" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "down_stake" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "up_potential" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "down_potential" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "binary_rounds_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "binary_rounds_times" CHECK ("opens_at" < "locks_at" AND "locks_at" < "settles_at"),
    CONSTRAINT "binary_rounds_payout_rate" CHECK ("payout_rate" > 0 AND "payout_rate" <= 1),
    CONSTRAINT "binary_rounds_prices" CHECK (
        ("open_price" IS NULL OR "open_price" > 0) AND ("close_price" IS NULL OR "close_price" > 0)
    ),
    CONSTRAINT "binary_rounds_totals" CHECK (
        "up_stake" >= 0 AND "down_stake" >= 0 AND "up_potential" >= 0 AND "down_potential" >= 0
    )
);
-- A symbol has one round per UTC-aligned open time.
CREATE UNIQUE INDEX "binary_rounds_symbol_opens_key" ON "binary_rounds" ("symbol_id", "opens_at");
CREATE INDEX "binary_rounds_status_locks_idx" ON "binary_rounds" ("status", "locks_at");
CREATE INDEX "binary_rounds_symbol_opens_idx" ON "binary_rounds" ("symbol_id", "opens_at" DESC);

-- binary_orders: one stake (BIN-10..12). book is real or paper (LED-1); ledger_entry_key is the
-- idempotency key of the stake entry (LED-20) and payout_key the key of the settlement entry
-- `binary:<roundId>:<orderId>` (BIN-12).
CREATE TABLE "binary_orders" (
    "id" UUID NOT NULL,
    "user_id" UUID NOT NULL,
    "round_id" UUID NOT NULL,
    "symbol_id" UUID NOT NULL,
    "book" TEXT NOT NULL,
    "side" "binary_side" NOT NULL,
    "stake" NUMERIC(39, 0) NOT NULL,
    "payout_rate" NUMERIC(6, 4) NOT NULL,
    "status" "binary_order_status" NOT NULL DEFAULT 'open',
    "payout" NUMERIC(39, 0),
    "idempotency_key" TEXT NOT NULL,
    "settled_at" TIMESTAMPTZ(6),
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "binary_orders_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "binary_orders_round_fkey" FOREIGN KEY ("round_id") REFERENCES "binary_rounds" ("id"),
    CONSTRAINT "binary_orders_symbol_fkey" FOREIGN KEY ("symbol_id") REFERENCES "binary_symbols" ("id"),
    CONSTRAINT "binary_orders_book" CHECK ("book" IN ('real', 'paper')),
    CONSTRAINT "binary_orders_stake" CHECK ("stake" > 0),
    CONSTRAINT "binary_orders_payout_rate" CHECK ("payout_rate" > 0 AND "payout_rate" <= 1),
    CONSTRAINT "binary_orders_payout" CHECK ("payout" IS NULL OR "payout" >= 0),
    CONSTRAINT "binary_orders_settled" CHECK (
        ("status" = 'open' AND "settled_at" IS NULL AND "payout" IS NULL)
        OR ("status" <> 'open' AND "settled_at" IS NOT NULL AND "payout" IS NOT NULL)
    )
);
CREATE UNIQUE INDEX "binary_orders_user_key_key" ON "binary_orders" ("user_id", "idempotency_key");
CREATE INDEX "binary_orders_round_status_idx" ON "binary_orders" ("round_id", "status");
CREATE INDEX "binary_orders_user_created_idx" ON "binary_orders" ("user_id", "created_at" DESC, "id" DESC);

-- Seed symbols (BIN-1): stakes in USDT minor units (6 decimals): min 1, max 1 000, exposure 10 000.
INSERT INTO "binary_symbols"
    ("id", "code", "index_symbol", "round_seconds", "payout_rate", "min_stake", "max_stake", "max_exposure")
VALUES
    ('0192f000-0000-7000-8000-000000000b01', 'BTC-USDT-1M', 'BTC-USDT', 60, 0.85, 1000000, 1000000000, 10000000000),
    ('0192f000-0000-7000-8000-000000000b02', 'BTC-USDT-5M', 'BTC-USDT', 300, 0.85, 1000000, 1000000000, 10000000000),
    ('0192f000-0000-7000-8000-000000000b03', 'ETH-USDT-1M', 'ETH-USDT', 60, 0.85, 1000000, 1000000000, 10000000000),
    ('0192f000-0000-7000-8000-000000000b04', 'ETH-USDT-5M', 'ETH-USDT', 300, 0.85, 1000000, 1000000000, 10000000000);
