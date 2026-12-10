-- futures_liquidation_orders: each liquidation order the futures projector applied (RSK-25,
-- RSK-28), OXB-15.4. A liquidation order of a symbol (its id has bit 63 set, stored as its two's
-- complement) is applied once, at the record of `evt.perp.<shard>` that first carries it; a later
-- record with the same order id (its close command stored twice, past the log's duplicate window)
-- settles no fill of that order, and the risk service appends no close whose order is recorded.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

CREATE TABLE "futures_liquidation_orders" (
    "symbol" TEXT NOT NULL,
    "order_id" BIGINT NOT NULL,
    "shard" INTEGER NOT NULL,
    "seq" BIGINT NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_liquidation_orders_pkey" PRIMARY KEY ("symbol", "order_id"),
    CONSTRAINT "futures_liquidation_orders_id" CHECK ("order_id" < 0)
);
