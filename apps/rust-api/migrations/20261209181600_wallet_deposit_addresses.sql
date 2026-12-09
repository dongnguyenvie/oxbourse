-- Deposit addresses (WAL-10), OXB-6.3: one per member, child `derivation_index` of the deposit
-- chain node m/44'/60'/1'/0 whose xpub is WALLET_DEPOSIT_XPUB. An index is handed out once by the
-- sequence and never reused (an index lost to a concurrent request stays unused). `address` is
-- EIP-55; the chain watcher (WAL-11) looks it up by its lower case. No cross-module foreign keys
-- (ENG-129): `user_id` is a bare uuid. Never edit this file once it is applied (ENG-400).

-- Non-hardened BIP-32 indexes: 0 .. 2^31 - 1.
CREATE SEQUENCE "wallet_deposit_index_seq" AS BIGINT MINVALUE 0 MAXVALUE 2147483647 START WITH 0 NO CYCLE;

CREATE TABLE "wallet_deposit_addresses" (
    "user_id" UUID NOT NULL,
    "derivation_index" BIGINT NOT NULL,
    "address" TEXT NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL,
    CONSTRAINT "wallet_deposit_addresses_pkey" PRIMARY KEY ("user_id"),
    CONSTRAINT "wallet_deposit_addresses_index_range" CHECK ("derivation_index" BETWEEN 0 AND 2147483647),
    CONSTRAINT "wallet_deposit_addresses_format" CHECK ("address" ~ '^0x[0-9a-fA-F]{40}$')
);
CREATE UNIQUE INDEX "wallet_deposit_addresses_index_key" ON "wallet_deposit_addresses" ("derivation_index");
CREATE UNIQUE INDEX "wallet_deposit_addresses_address_key" ON "wallet_deposit_addresses" (lower("address"));
