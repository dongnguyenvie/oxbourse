-- Place deadline of a spot order (SPT-14), OXB-14.32: the place command carries it, the engine
-- rejects a command the log stores after it, and the sweep of `pending` orders releases an order
-- only once it has passed. Orders placed before this migration get the old sweep age (60 s).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

ALTER TABLE "spot_orders" ADD COLUMN "place_deadline" TIMESTAMPTZ(6);
UPDATE "spot_orders" SET "place_deadline" = "created_at" + INTERVAL '60 seconds';
ALTER TABLE "spot_orders" ALTER COLUMN "place_deadline" SET NOT NULL;

-- The sweep's read: the `pending` orders of a shard past their deadline.
CREATE INDEX "spot_orders_pending_deadline_idx" ON "spot_orders" ("shard", "place_deadline")
    WHERE "status" = 'pending';
