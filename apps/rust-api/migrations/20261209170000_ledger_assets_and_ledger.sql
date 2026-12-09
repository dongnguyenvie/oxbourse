-- Asset registry (WAL-2) and the double-entry ledger (LED-1..4, LED-40, LED-41), OXB-3.1.
-- No cross-module foreign keys (ENG-129): assets and the ledger are separate modules, so
-- ledger_accounts.asset_id is a bare uuid. Ids (UUID v7) are set by the API.

-- assets: one currency, whatever chains it lives on (WAL-2, WAL-3).
CREATE TABLE "assets" (
    "id" UUID NOT NULL,
    "code" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "scale" SMALLINT NOT NULL,
    "enabled" BOOLEAN NOT NULL DEFAULT true,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "assets_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "assets_code_format" CHECK ("code" ~ '^[A-Z0-9]{2,12}$'),
    CONSTRAINT "assets_scale_range" CHECK ("scale" BETWEEN 0 AND 36)
);
CREATE UNIQUE INDEX "assets_code_key" ON "assets" ("code");

-- asset_networks: one deployment of an asset on one chain (WAL-2).
CREATE TABLE "asset_networks" (
    "id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "chain_id" BIGINT NOT NULL,
    "kind" TEXT NOT NULL,
    "contract_address" TEXT,
    "decimals" SMALLINT NOT NULL,
    "min_deposit" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "min_withdraw" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "max_withdraw" NUMERIC(39, 0),
    "withdraw_fee" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "confirmations" INTEGER NOT NULL,
    "deposit_enabled" BOOLEAN NOT NULL DEFAULT false,
    "withdraw_enabled" BOOLEAN NOT NULL DEFAULT false,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "asset_networks_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "asset_networks_asset_id_fkey" FOREIGN KEY ("asset_id") REFERENCES "assets" ("id"),
    CONSTRAINT "asset_networks_kind" CHECK ("kind" IN ('native', 'erc20')),
    CONSTRAINT "asset_networks_contract" CHECK (
        ("kind" = 'native' AND "contract_address" IS NULL)
        OR ("kind" = 'erc20' AND "contract_address" ~ '^0x[0-9a-f]{40}$')
    ),
    CONSTRAINT "asset_networks_decimals_range" CHECK ("decimals" BETWEEN 0 AND 36),
    CONSTRAINT "asset_networks_amounts" CHECK (
        "min_deposit" >= 0 AND "min_withdraw" >= 0 AND "withdraw_fee" >= 0
        AND ("max_withdraw" IS NULL OR "max_withdraw" >= "min_withdraw")
    ),
    CONSTRAINT "asset_networks_confirmations" CHECK ("confirmations" >= 0)
);
CREATE UNIQUE INDEX "asset_networks_asset_chain_key" ON "asset_networks" ("asset_id", "chain_id");
CREATE UNIQUE INDEX "asset_networks_chain_contract_key"
    ON "asset_networks" ("chain_id", "contract_address") WHERE "contract_address" IS NOT NULL;

-- Ledger enums (LED-1, LED-2, LED-41).
CREATE TYPE "ledger_book" AS ENUM ('real', 'paper');
CREATE TYPE "ledger_wallet_type" AS ENUM ('spot', 'futures', 'binary', 'funding');
CREATE TYPE "ledger_sub_balance" AS ENUM ('available', 'locked');
CREATE TYPE "ledger_side" AS ENUM ('debit', 'credit');
CREATE TYPE "ledger_entry_kind" AS ENUM (
    'deposit', 'withdrawal', 'transfer', 'trade', 'fee', 'binary_stake', 'binary_payout',
    'funding', 'liquidation', 'insurance', 'adjustment'
);

-- ledger_accounts (LED-1): owner is a member (owner_user_id) or a system account (system_name).
CREATE TABLE "ledger_accounts" (
    "id" UUID NOT NULL,
    "owner_user_id" UUID,
    "system_name" TEXT,
    "asset_id" UUID NOT NULL,
    "book" "ledger_book" NOT NULL,
    "wallet_type" "ledger_wallet_type" NOT NULL,
    "sub_balance" "ledger_sub_balance" NOT NULL,
    "normal_side" "ledger_side" NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "ledger_accounts_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "ledger_accounts_owner" CHECK (("owner_user_id" IS NULL) <> ("system_name" IS NULL)),
    CONSTRAINT "ledger_accounts_system_name" CHECK (
        "system_name" IS NULL OR "system_name" ~ '^[a-z_]+(:[A-Z0-9]{2,12})?$'
    )
);
CREATE UNIQUE INDEX "ledger_accounts_member_key" ON "ledger_accounts"
    ("owner_user_id", "asset_id", "book", "wallet_type", "sub_balance") WHERE "owner_user_id" IS NOT NULL;
CREATE UNIQUE INDEX "ledger_accounts_system_key" ON "ledger_accounts"
    ("system_name", "asset_id", "book", "wallet_type", "sub_balance") WHERE "system_name" IS NOT NULL;

-- ledger_entries (LED-2, LED-40): range-partitioned by month on created_at.
CREATE TABLE "ledger_entries" (
    "id" UUID NOT NULL,
    "idempotency_key" TEXT NOT NULL,
    "kind" "ledger_entry_kind" NOT NULL,
    "reference" TEXT,
    "reverses_entry_id" UUID,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "ledger_entries_pkey" PRIMARY KEY ("id", "created_at"),
    CONSTRAINT "ledger_entries_reversal" CHECK ("reverses_entry_id" IS NULL OR "kind" = 'adjustment')
) PARTITION BY RANGE ("created_at");
CREATE INDEX "ledger_entries_idempotency_key_idx" ON "ledger_entries" ("idempotency_key");
CREATE INDEX "ledger_entries_reference_idx" ON "ledger_entries" ("reference") WHERE "reference" IS NOT NULL;

-- ledger_postings (LED-2, LED-40, LED-41): partitioned with its entry (same created_at).
CREATE TABLE "ledger_postings" (
    "id" UUID NOT NULL,
    "entry_id" UUID NOT NULL,
    "account_id" UUID NOT NULL,
    "asset_id" UUID NOT NULL,
    "side" "ledger_side" NOT NULL,
    "amount" NUMERIC(39, 0) NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "ledger_postings_pkey" PRIMARY KEY ("id", "created_at"),
    CONSTRAINT "ledger_postings_amount_positive" CHECK ("amount" > 0),
    CONSTRAINT "ledger_postings_entry_fkey" FOREIGN KEY ("entry_id", "created_at")
        REFERENCES "ledger_entries" ("id", "created_at"),
    CONSTRAINT "ledger_postings_account_fkey" FOREIGN KEY ("account_id") REFERENCES "ledger_accounts" ("id")
) PARTITION BY RANGE ("created_at");
CREATE INDEX "ledger_postings_entry_idx" ON "ledger_postings" ("entry_id");
CREATE INDEX "ledger_postings_account_idx" ON "ledger_postings" ("account_id", "created_at");

-- ledger_balances (LED-1): the cached balance of each account, written in the entry's transaction.
CREATE TABLE "ledger_balances" (
    "account_id" UUID NOT NULL,
    "balance" NUMERIC(39, 0) NOT NULL DEFAULT 0,
    "version" BIGINT NOT NULL DEFAULT 0,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "ledger_balances_pkey" PRIMARY KEY ("account_id"),
    CONSTRAINT "ledger_balances_account_fkey" FOREIGN KEY ("account_id") REFERENCES "ledger_accounts" ("id")
);

-- Monthly partitions, created ahead (LED-40). The maintenance job (OXB-3.7) calls this function;
-- this migration creates the current month and the next 3.
CREATE FUNCTION "ledger_ensure_partitions"(months_ahead INTEGER) RETURNS VOID
LANGUAGE plpgsql AS $$
DECLARE
    m DATE := date_trunc('month', now() AT TIME ZONE 'UTC')::DATE;
    i INTEGER;
    lo TIMESTAMPTZ;
    hi TIMESTAMPTZ;
    t TEXT;
BEGIN
    FOR i IN 0..months_ahead LOOP
        lo := ((m + make_interval(months => i))::TIMESTAMP) AT TIME ZONE 'UTC';
        hi := ((m + make_interval(months => i + 1))::TIMESTAMP) AT TIME ZONE 'UTC';
        FOREACH t IN ARRAY ARRAY['ledger_entries', 'ledger_postings'] LOOP
            EXECUTE format(
                'CREATE TABLE IF NOT EXISTS %I PARTITION OF %I FOR VALUES FROM (%L) TO (%L)',
                t || '_' || to_char(lo AT TIME ZONE 'UTC', 'YYYYMM'), t, lo, hi
            );
        END LOOP;
    END LOOP;
END;
$$;
SELECT "ledger_ensure_partitions"(3);

-- Conservation (LED-3): at commit, every entry has >= 2 postings and, per asset, debits = credits;
-- each posting's asset is its account's asset.
CREATE FUNCTION "ledger_check_conservation"() RETURNS TRIGGER
LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM "ledger_accounts" a WHERE a."id" = NEW."account_id" AND a."asset_id" <> NEW."asset_id"
    ) THEN
        RAISE EXCEPTION 'LEDGER_ASSET_MISMATCH: posting % asset differs from its account', NEW."id"
            USING ERRCODE = 'check_violation';
    END IF;
    IF (SELECT count(*) FROM "ledger_postings" p
        WHERE p."entry_id" = NEW."entry_id" AND p."created_at" = NEW."created_at") < 2 THEN
        RAISE EXCEPTION 'LEDGER_UNBALANCED: entry % has fewer than 2 postings', NEW."entry_id"
            USING ERRCODE = 'check_violation';
    END IF;
    IF EXISTS (
        SELECT 1 FROM "ledger_postings" p
        WHERE p."entry_id" = NEW."entry_id" AND p."created_at" = NEW."created_at"
        GROUP BY p."asset_id"
        HAVING sum(CASE WHEN p."side" = 'debit' THEN p."amount" ELSE -p."amount" END) <> 0
    ) THEN
        RAISE EXCEPTION 'LEDGER_UNBALANCED: entry % does not balance', NEW."entry_id"
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NULL;
END;
$$;
CREATE CONSTRAINT TRIGGER "ledger_postings_conservation"
    AFTER INSERT ON "ledger_postings"
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION "ledger_check_conservation"();

-- Append-only (LED-4): no UPDATE/DELETE/TRUNCATE grants on entries and postings, and a trigger
-- that refuses them for every role, the owner included.
CREATE FUNCTION "ledger_refuse_change"() RETURNS TRIGGER
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'LEDGER_APPEND_ONLY: % on % is not allowed', TG_OP, TG_TABLE_NAME
        USING ERRCODE = 'insufficient_privilege';
END;
$$;
CREATE TRIGGER "ledger_entries_append_only" BEFORE UPDATE OR DELETE ON "ledger_entries"
    FOR EACH ROW EXECUTE FUNCTION "ledger_refuse_change"();
CREATE TRIGGER "ledger_postings_append_only" BEFORE UPDATE OR DELETE ON "ledger_postings"
    FOR EACH ROW EXECUTE FUNCTION "ledger_refuse_change"();
CREATE TRIGGER "ledger_entries_no_truncate" BEFORE TRUNCATE ON "ledger_entries"
    FOR EACH STATEMENT EXECUTE FUNCTION "ledger_refuse_change"();
CREATE TRIGGER "ledger_postings_no_truncate" BEFORE TRUNCATE ON "ledger_postings"
    FOR EACH STATEMENT EXECUTE FUNCTION "ledger_refuse_change"();
REVOKE UPDATE, DELETE, TRUNCATE ON "ledger_entries", "ledger_postings" FROM PUBLIC;
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'oxbourse_app') THEN
        REVOKE UPDATE, DELETE, TRUNCATE ON "ledger_entries", "ledger_postings" FROM "oxbourse_app";
    END IF;
END;
$$;
