-- Cross margin: the margin type of a member on a perp market (RSK-51), OXB-10.2.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No row means isolated (FUT-2); a member turns a symbol cross with setFuturesMarginType while it
-- holds no position and no open order there. Additive: futures_positions is unchanged, so one
-- type covers every position of the member on the symbol.

-- futures_margin_types: one row per member and symbol once the member set a type.
CREATE TABLE "futures_margin_types" (
    "member_id" UUID NOT NULL,
    "symbol" TEXT NOT NULL,
    "margin_type" TEXT NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_margin_types_pkey" PRIMARY KEY ("member_id", "symbol"),
    CONSTRAINT "futures_margin_types_symbol_fkey" FOREIGN KEY ("symbol")
        REFERENCES "futures_markets" ("symbol") ON DELETE CASCADE,
    CONSTRAINT "futures_margin_types_type" CHECK ("margin_type" IN ('isolated', 'cross'))
);
-- The risk service reads the cross members of a symbol on every mark tick.
CREATE INDEX "futures_margin_types_cross_idx" ON "futures_margin_types" ("symbol", "member_id")
    WHERE "margin_type" = 'cross';
