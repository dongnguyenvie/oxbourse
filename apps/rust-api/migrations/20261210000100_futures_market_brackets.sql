-- Risk-limit tiers: the margin brackets of each perp market (RSK-6, RSK-50), OXB-10.1.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- Notional caps are settle-asset minor units (NUMERIC(39, 0), EXC-10). The order of the brackets
-- (caps ascending, max leverage non-increasing, MMR non-decreasing) is checked by the risk engine
-- when the table is read (`MarginTiers::new`); a row checks what it can on its own.

-- futures_market_brackets: bracket n of a symbol, 1 the lowest notional; the last has no cap.
CREATE TABLE "futures_market_brackets" (
    "symbol" TEXT NOT NULL,
    "bracket" SMALLINT NOT NULL,
    "notional_cap" NUMERIC(39, 0),
    "max_leverage" INTEGER NOT NULL,
    "mmr_bps" INTEGER NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_market_brackets_pkey" PRIMARY KEY ("symbol", "bracket"),
    CONSTRAINT "futures_market_brackets_symbol_fkey" FOREIGN KEY ("symbol")
        REFERENCES "futures_markets" ("symbol") ON DELETE CASCADE,
    CONSTRAINT "futures_market_brackets_number" CHECK ("bracket" BETWEEN 1 AND 50),
    CONSTRAINT "futures_market_brackets_cap" CHECK ("notional_cap" IS NULL OR "notional_cap" > 0),
    CONSTRAINT "futures_market_brackets_mmr" CHECK ("mmr_bps" BETWEEN 1 AND 9999),
    CONSTRAINT "futures_market_brackets_leverage" CHECK (
        "max_leverage" BETWEEN 1 AND 125 AND "max_leverage" * "mmr_bps" < 10000
    )
);

-- The seeded perps take their tier tables (RSK-50, USDT scale 6); the first bracket keeps the v1
-- 20× / 0.5 %, so a position under the first cap trades as before.
INSERT INTO "futures_market_brackets" ("symbol", "bracket", "notional_cap", "max_leverage", "mmr_bps")
SELECT v.symbol, v.bracket, v.notional_cap, v.max_leverage, v.mmr_bps
FROM (VALUES
    ('BTCUSDTPERP', 1, 50000000000::NUMERIC, 20, 50),
    ('BTCUSDTPERP', 2, 250000000000::NUMERIC, 10, 100),
    ('BTCUSDTPERP', 3, 1000000000000::NUMERIC, 5, 250),
    ('BTCUSDTPERP', 4, 5000000000000::NUMERIC, 3, 500),
    ('BTCUSDTPERP', 5, NULL::NUMERIC, 2, 1000),
    ('ETHUSDTPERP', 1, 25000000000::NUMERIC, 20, 50),
    ('ETHUSDTPERP', 2, 100000000000::NUMERIC, 10, 100),
    ('ETHUSDTPERP', 3, 500000000000::NUMERIC, 5, 250),
    ('ETHUSDTPERP', 4, 2000000000000::NUMERIC, 3, 500),
    ('ETHUSDTPERP', 5, NULL::NUMERIC, 2, 1000)
) AS v (symbol, bracket, notional_cap, max_leverage, mmr_bps)
JOIN "futures_markets" m ON m.symbol = v.symbol AND m.settle_scale = 6;

-- Any other market keeps its v1 single bracket as its one unbounded bracket.
INSERT INTO "futures_market_brackets" ("symbol", "bracket", "notional_cap", "max_leverage", "mmr_bps")
SELECT m.symbol, 1, NULL, m.max_leverage, m.mmr_bps
FROM "futures_markets" m
WHERE NOT EXISTS (SELECT 1 FROM "futures_market_brackets" b WHERE b.symbol = m.symbol);

-- The bracket table is now the one source of a market's leverage and MMR (RSK-6).
ALTER TABLE "futures_markets"
    DROP CONSTRAINT "futures_markets_bps",
    DROP CONSTRAINT "futures_markets_leverage",
    DROP COLUMN "max_leverage",
    DROP COLUMN "mmr_bps";

ALTER TABLE "futures_markets" ADD CONSTRAINT "futures_markets_bps" CHECK (
    "price_band_bps" BETWEEN 0 AND 10000 AND "maker_fee_bps" BETWEEN 0 AND 10000
    AND "taker_fee_bps" BETWEEN 0 AND 10000 AND "market_max_slippage_bps" BETWEEN 0 AND 10000
);
