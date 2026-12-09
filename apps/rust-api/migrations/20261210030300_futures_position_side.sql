-- Hedge mode (RSK-53, FUT-11), OXB-10.3: the member's position mode, and a position side on the
-- positions and the orders. One-way mode stays the default: every existing row is side `both`.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): member ids are bare uuids.

-- futures_position_modes: a member in hedge mode (`dual_side`); no row is one-way mode (RSK-53).
CREATE TABLE "futures_position_modes" (
    "member_id" UUID NOT NULL,
    "dual_side" BOOLEAN NOT NULL DEFAULT false,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_position_modes_pkey" PRIMARY KEY ("member_id")
);

-- futures_positions: one row per member, symbol and side; `both` in one-way mode, `long` and
-- `short` in hedge mode (RSK-53).
ALTER TABLE "futures_positions"
    ADD COLUMN "position_side" TEXT NOT NULL DEFAULT 'both',
    ADD CONSTRAINT "futures_positions_side" CHECK ("position_side" IN ('both', 'long', 'short')),
    ADD CONSTRAINT "futures_positions_hedge_direction" CHECK (
        ("position_side" <> 'long' OR "size_lots" >= 0) AND ("position_side" <> 'short' OR "size_lots" <= 0)
    );
ALTER TABLE "futures_positions" DROP CONSTRAINT "futures_positions_pkey";
ALTER TABLE "futures_positions"
    ADD CONSTRAINT "futures_positions_pkey" PRIMARY KEY ("member_id", "symbol", "position_side");

-- futures_orders: the position side an order trades (RSK-53).
ALTER TABLE "futures_orders"
    ADD COLUMN "position_side" TEXT NOT NULL DEFAULT 'both',
    ADD CONSTRAINT "futures_orders_position_side" CHECK ("position_side" IN ('both', 'long', 'short'));
