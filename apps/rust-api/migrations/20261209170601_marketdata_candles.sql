-- Candles and public trades (MKD-10, MKD-11). `candles` is partitioned by month on `open_time`
-- (UTC); a row holds one candle of one interval of one symbol. `kind` is `index` (built from index
-- ticks, binary symbols) or `market` (built from public trades of a spot or perp symbol). The
-- `first_ts_ms` / `last_ts_ms` columns order the open and the close when events arrive out of order.
-- No member id here: market data is public.
CREATE TABLE "candles" (
    "kind" TEXT NOT NULL,
    "symbol" TEXT NOT NULL,
    "interval" TEXT NOT NULL,
    "open_time" TIMESTAMPTZ(3) NOT NULL,
    "open" NUMERIC NOT NULL,
    "high" NUMERIC NOT NULL,
    "low" NUMERIC NOT NULL,
    "close" NUMERIC NOT NULL,
    "volume" NUMERIC NOT NULL DEFAULT 0,
    "trades" BIGINT NOT NULL DEFAULT 0,
    "first_ts_ms" BIGINT NOT NULL,
    "last_ts_ms" BIGINT NOT NULL,
    CONSTRAINT "candles_pkey" PRIMARY KEY ("kind", "symbol", "interval", "open_time"),
    CONSTRAINT "candles_kind" CHECK ("kind" IN ('index', 'market')),
    CONSTRAINT "candles_interval" CHECK ("interval" IN ('1m', '5m', '15m', '1h', '4h', '1d'))
) PARTITION BY RANGE ("open_time");

CREATE TABLE "candles_default" PARTITION OF "candles" DEFAULT;

-- Monthly partitions for the first year; a later month is created before its first write (a row of
-- a month without a partition lands in `candles_default`).
DO $$
DECLARE
    m DATE := DATE '2026-12-01';
BEGIN
    FOR i IN 0..12 LOOP
        EXECUTE format(
            'CREATE TABLE %I PARTITION OF "candles" FOR VALUES FROM (%L) TO (%L)',
            'candles_' || to_char(m, 'YYYY_MM'),
            m::timestamptz,
            (m + INTERVAL '1 month')::timestamptz
        );
        m := (m + INTERVAL '1 month')::date;
    END LOOP;
END
$$;

-- Public trades of a symbol, the idempotency key of a candle update (a trade seen twice is stored
-- once and folded once). `trade_id` is the engine's id of the fill.
CREATE TABLE "public_trades" (
    "symbol" TEXT NOT NULL,
    "trade_id" TEXT NOT NULL,
    "ts_ms" BIGINT NOT NULL,
    "price" NUMERIC NOT NULL,
    "qty" NUMERIC NOT NULL,
    "taker_side" TEXT NOT NULL,
    CONSTRAINT "public_trades_pkey" PRIMARY KEY ("symbol", "trade_id"),
    CONSTRAINT "public_trades_side" CHECK ("taker_side" IN ('buy', 'sell')),
    CONSTRAINT "public_trades_positive" CHECK ("price" > 0 AND "qty" > 0)
);
CREATE INDEX "public_trades_time_idx" ON "public_trades" ("symbol", "ts_ms" DESC);
