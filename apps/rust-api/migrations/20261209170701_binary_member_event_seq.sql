-- binary.order sequence per member (BIN-16, XAP-21), OXB-5.5: each `binary.order` realtime message
-- carries the next value of the member's counter, taken in the transaction that changed the order,
-- so a client that sees a gap refetches `myBinaryOrders`.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

CREATE TABLE "binary_member_events" (
    "user_id" UUID NOT NULL,
    "seq" BIGINT NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "binary_member_events_pkey" PRIMARY KEY ("user_id"),
    CONSTRAINT "binary_member_events_seq" CHECK ("seq" > 0)
);

-- The member's orders of one book, newest first (myBinaryOrders).
CREATE INDEX "binary_orders_user_book_created_idx"
    ON "binary_orders" ("user_id", "book", "created_at" DESC, "id" DESC);
