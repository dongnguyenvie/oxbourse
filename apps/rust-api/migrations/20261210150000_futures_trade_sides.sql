-- Futures fills with their position sides, and ADL fills (RSK-52, RSK-53, FUT-14), OXB-10.5.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): member ids are bare uuids.

-- futures_trades: each side's position side (`both` in one-way mode, `long` / `short` in hedge
-- mode, RSK-53); every row before this one was one-way. An ADL reduction (RSK-52) is a fill of
-- its own: no engine event (shard, seq and event index null), no order (order ids 0), keyed once
-- by `adl_key` (`<adl id>:<member>:<side>` of the reduced position); the reduced position is the
-- maker side and the bankrupt one the taker side.
ALTER TABLE "futures_trades"
    ADD COLUMN "maker_position_side" TEXT NOT NULL DEFAULT 'both',
    ADD COLUMN "taker_position_side" TEXT NOT NULL DEFAULT 'both',
    ADD COLUMN "adl_key" TEXT,
    ALTER COLUMN "shard" DROP NOT NULL,
    ALTER COLUMN "seq" DROP NOT NULL,
    ALTER COLUMN "event_index" DROP NOT NULL,
    ADD CONSTRAINT "futures_trades_maker_position_side" CHECK ("maker_position_side" IN ('both', 'long', 'short')),
    ADD CONSTRAINT "futures_trades_taker_position_side" CHECK ("taker_position_side" IN ('both', 'long', 'short')),
    ADD CONSTRAINT "futures_trades_source" CHECK (
        ("adl_key" IS NULL AND "shard" IS NOT NULL AND "seq" IS NOT NULL AND "event_index" IS NOT NULL)
        OR ("adl_key" IS NOT NULL AND "shard" IS NULL AND "seq" IS NULL AND "event_index" IS NULL)
    );
CREATE UNIQUE INDEX "futures_trades_adl_key" ON "futures_trades" ("adl_key") WHERE "adl_key" IS NOT NULL;
