-- API keys of members (trading-api.md XAP-3, XAP-6, XAP-7), OXB-7.7.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): the member id is a bare uuid, listed in the user-data
-- registry; the apikeys module deletes the rows on users.purged.

-- api_keys: one key of a member. The secret is stored only encrypted under APP_ENCRYPTION_KEY
-- (AES-256-GCM, `iv:tag:body`): the HMAC check needs the secret itself (XAP-3).
CREATE TABLE "api_keys" (
    "id" UUID NOT NULL,
    "member_id" UUID NOT NULL,
    "label" TEXT NOT NULL,
    "api_key" TEXT NOT NULL,
    "secret_ciphertext" TEXT NOT NULL,
    "scopes" TEXT[] NOT NULL,
    "ip_allowlist" TEXT[] NOT NULL DEFAULT '{}',
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "last_used_at" TIMESTAMPTZ(6),
    "revoked_at" TIMESTAMPTZ(6),
    CONSTRAINT "api_keys_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "api_keys_api_key_key" UNIQUE ("api_key"),
    CONSTRAINT "api_keys_label_length" CHECK (char_length("label") BETWEEN 1 AND 64),
    CONSTRAINT "api_keys_scopes" CHECK (
        cardinality("scopes") >= 1 AND "scopes" <@ ARRAY['READ', 'TRADE']::TEXT[]
    ),
    CONSTRAINT "api_keys_ip_allowlist_size" CHECK (cardinality("ip_allowlist") <= 20)
);

-- The member's live keys, newest first (listApiKeys, the per-member cap).
CREATE INDEX "api_keys_member_live_idx" ON "api_keys" ("member_id", "created_at" DESC, "id" DESC)
    WHERE "revoked_at" IS NULL;
-- The purge and the revoke-all of a deleted member.
CREATE INDEX "api_keys_member_idx" ON "api_keys" ("member_id");
