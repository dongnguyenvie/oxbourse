-- Ledger idempotency keys (LED-20) and the ledger-writer cursors (LED-21, LED-22), OXB-3.4.
-- ledger_entries is partitioned by month, so a unique index there cannot span partitions on the
-- key alone: the key lives in its own table, unique per book, with the fingerprint of the first
-- payload. No member id here.

CREATE TABLE "ledger_idempotency_keys" (
    "book" "ledger_book" NOT NULL,
    "idempotency_key" TEXT NOT NULL,
    "fingerprint" TEXT NOT NULL,
    "entry_id" UUID NOT NULL,
    "entry_created_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "ledger_idempotency_keys_pkey" PRIMARY KEY ("book", "idempotency_key"),
    CONSTRAINT "ledger_idempotency_keys_key_length" CHECK (char_length("idempotency_key") BETWEEN 1 AND 200)
);

-- ledger_writer_cursors: the last engine event sequence applied per event subject, written in the
-- transaction of the batch that applied it.
CREATE TABLE "ledger_writer_cursors" (
    "subject" TEXT NOT NULL,
    "last_seq" BIGINT NOT NULL,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "ledger_writer_cursors_pkey" PRIMARY KEY ("subject"),
    CONSTRAINT "ledger_writer_cursors_last_seq" CHECK ("last_seq" >= 0)
);
