-- Conditional futures orders: stop, stop-limit and TP/SL held untriggered until the risk service
-- fires them (FUT-3, FUT-7, FUT-8, FUT-18, FUT-19), OXB-8.17.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

ALTER TABLE "futures_orders"
    ADD COLUMN "stop_price" NUMERIC(38, 18),
    ADD COLUMN "working_type" TEXT,
    ADD COLUMN "close_position" BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN "parent_order_id" BIGINT,
    ADD COLUMN "trigger_msg_id" TEXT,
    ADD COLUMN "triggered_at" TIMESTAMPTZ(6);

ALTER TABLE "futures_orders" DROP CONSTRAINT "futures_orders_type";
ALTER TABLE "futures_orders" ADD CONSTRAINT "futures_orders_type"
    CHECK ("type" IN ('limit', 'market', 'stop_market', 'stop_limit', 'take_profit', 'stop_loss'));
ALTER TABLE "futures_orders" DROP CONSTRAINT "futures_orders_status";
ALTER TABLE "futures_orders" ADD CONSTRAINT "futures_orders_status"
    CHECK ("status" IN ('untriggered', 'pending', 'new', 'partially_filled', 'filled', 'canceled', 'expired', 'rejected'));
ALTER TABLE "futures_orders" ADD CONSTRAINT "futures_orders_working_type"
    CHECK ("working_type" IS NULL OR "working_type" IN ('mark', 'last'));
ALTER TABLE "futures_orders" ADD CONSTRAINT "futures_orders_conditional"
    CHECK (("type" IN ('limit', 'market')) = ("stop_price" IS NULL AND "working_type" IS NULL));

-- an untriggered order is open: it counts against the client order id and the open-order lists
DROP INDEX "futures_orders_member_client_order_id_open";
CREATE UNIQUE INDEX "futures_orders_member_client_order_id_open"
    ON "futures_orders" ("member_id", "client_order_id")
    WHERE "client_order_id" IS NOT NULL AND "status" IN ('untriggered', 'pending', 'new', 'partially_filled');
DROP INDEX "futures_orders_member_open_idx";
CREATE INDEX "futures_orders_member_open_idx" ON "futures_orders" ("member_id", "symbol")
    WHERE "status" IN ('untriggered', 'pending', 'new', 'partially_filled');

-- the trigger book of a symbol, in order id order (FUT-7)
CREATE INDEX "futures_orders_untriggered_idx" ON "futures_orders" ("symbol", "id")
    WHERE "status" = 'untriggered';
-- fired orders whose place command is not on the log yet (FUT-19)
CREATE INDEX "futures_orders_trigger_unsent_idx" ON "futures_orders" ("symbol", "id")
    WHERE "trigger_msg_id" IS NOT NULL AND "command_seq" IS NULL AND "status" = 'pending';
-- the TP/SL attached to an order (FUT-8)
CREATE INDEX "futures_orders_parent_idx" ON "futures_orders" ("parent_order_id")
    WHERE "parent_order_id" IS NOT NULL;
