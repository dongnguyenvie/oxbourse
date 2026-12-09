-- Compat futures user data stream listen keys (XAP-31, XAP-36), OXB-8.8.
-- Never edit this file once it is applied (ENG-400). No cross-module foreign keys (ENG-129): the
-- member id is a bare uuid.

-- futures_listen_keys: one key a member's WebSocket `/ws/<listenKey>` authenticates with. Valid 60
-- minutes from the last create or keepalive; closed keys are deleted.
CREATE TABLE "futures_listen_keys" (
    "listen_key" TEXT NOT NULL,
    "member_id" UUID NOT NULL,
    "expires_at" TIMESTAMPTZ(6) NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "futures_listen_keys_pkey" PRIMARY KEY ("listen_key")
);
CREATE INDEX "futures_listen_keys_member_idx" ON "futures_listen_keys" ("member_id");
CREATE INDEX "futures_listen_keys_expires_idx" ON "futures_listen_keys" ("expires_at");
