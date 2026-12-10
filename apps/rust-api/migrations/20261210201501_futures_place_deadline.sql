-- Place deadline of a futures order (FUT-12), OXB-15.1: a gateway order's place command carries it
-- (`PlaceUntil`), the engine rejects a command the log stores after it, and the sweep of `pending`
-- orders releases an order only once it has passed. NULL for a conditional order and its attached
-- TP/SL (sent again under their message id, FUT-19, never swept). Gateway orders still `pending`
-- when this runs get the sweep age of spot (60 s after creation).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

ALTER TABLE "futures_orders" ADD COLUMN "place_deadline" TIMESTAMPTZ(6);
UPDATE "futures_orders" SET "place_deadline" = "created_at" + INTERVAL '60 seconds'
    WHERE "status" = 'pending' AND "trigger_msg_id" IS NULL;

-- The sweep's read: the `pending` gateway orders of a shard past their deadline.
CREATE INDEX "futures_orders_pending_deadline_idx" ON "futures_orders" ("shard", "place_deadline")
    WHERE "status" = 'pending' AND "place_deadline" IS NOT NULL;
