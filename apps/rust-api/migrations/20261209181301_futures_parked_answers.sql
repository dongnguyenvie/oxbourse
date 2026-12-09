-- futures_parked_answers: a record of evt.perp.<shard> the projector could not apply because the
-- ledger or a rule refused it for good; its cursor moves past it and staff are alerted (FUT-13).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

CREATE TABLE "futures_parked_answers" (
    "shard" INTEGER NOT NULL,
    "seq" BIGINT NOT NULL,
    "symbol" TEXT,
    "code" TEXT NOT NULL,
    "reason" TEXT NOT NULL,
    "parked_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_parked_answers_pkey" PRIMARY KEY ("shard", "seq")
);
