-- futures: the canonical original request of a gateway order (XAP-40), stored before admission
-- clips its size. Nullable: orders placed before this migration have none and are compared by
-- their stored fields.
ALTER TABLE futures_orders ADD COLUMN original_request JSONB;
