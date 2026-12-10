-- futures_orders.place_seq: the record of `evt.perp.<shard>` that first carried the order's place
-- (its `OrderAccepted` or `OrderRejected`), written by the futures projector (FUT-22), OXB-15.5.
-- The order row is the durable record of its idempotency key (XAP-2), so a place command stored
-- again past the log's duplicate window (EXC-21) is known as a replay at any later record: its
-- events change nothing and its fills settle neither side. Orders the projector accepted before
-- take their stored command sequence.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

ALTER TABLE "futures_orders" ADD COLUMN "place_seq" BIGINT;

UPDATE "futures_orders" SET "place_seq" = "command_seq"
WHERE "command_seq" IS NOT NULL AND "status" NOT IN ('pending', 'untriggered');
