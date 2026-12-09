-- Lead trader applications and lead portfolios (copy-trading.md CPY-1, CPY-2, CPY-3), OXB-9.1.
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.
-- No cross-module foreign keys (ENG-129): member ids and the avatar file id are bare uuids; both
-- tables are listed in the user-data registry. Money is integer minor units of the settlement
-- asset (USDT).

-- copy_lead_applications: one application of a member to become a lead trader (CPY-1). A member
-- has at most one pending application; staff decide it later (CPY-50).
CREATE TABLE "copy_lead_applications" (
    "id" UUID NOT NULL,
    "member_id" UUID NOT NULL,
    "nickname" TEXT NOT NULL,
    "bio" TEXT NOT NULL DEFAULT '',
    "avatar_file_id" UUID,
    "status" TEXT NOT NULL DEFAULT 'pending',
    "reason" TEXT,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "decided_at" TIMESTAMPTZ(6),
    "decided_by" UUID,
    CONSTRAINT "copy_lead_applications_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "copy_lead_applications_nickname_length" CHECK (char_length("nickname") BETWEEN 3 AND 32),
    CONSTRAINT "copy_lead_applications_bio_length" CHECK (char_length("bio") <= 500),
    CONSTRAINT "copy_lead_applications_status" CHECK ("status" IN ('pending', 'approved', 'rejected'))
);
CREATE UNIQUE INDEX "copy_lead_applications_pending_key" ON "copy_lead_applications" ("member_id")
    WHERE "status" = 'pending';
CREATE INDEX "copy_lead_applications_member_idx" ON "copy_lead_applications" ("member_id", "created_at" DESC);
CREATE INDEX "copy_lead_applications_status_idx" ON "copy_lead_applications" ("status", "created_at", "id");

-- copy_lead_portfolios: the lead portfolio of an approved lead trader, with its profile and its
-- settings (CPY-2, CPY-3). One per member. `staff_max_copiers` is the staff cap on `max_copiers`
-- (default 1000). `min_copy_amount` is minor units. An empty `allowed_symbols` allows every
-- symbol.
CREATE TABLE "copy_lead_portfolios" (
    "id" UUID NOT NULL,
    "member_id" UUID NOT NULL,
    "nickname" TEXT NOT NULL,
    "bio" TEXT NOT NULL DEFAULT '',
    "avatar_file_id" UUID,
    "visibility" TEXT NOT NULL DEFAULT 'public',
    "invite_code" TEXT,
    "max_copiers" INTEGER NOT NULL DEFAULT 100,
    "staff_max_copiers" INTEGER NOT NULL DEFAULT 1000,
    "min_copy_amount" BIGINT NOT NULL DEFAULT 0,
    "profit_share_bps" INTEGER NOT NULL DEFAULT 1000,
    "allowed_symbols" TEXT[] NOT NULL DEFAULT '{}',
    "status" TEXT NOT NULL DEFAULT 'active',
    "hidden" BOOLEAN NOT NULL DEFAULT false,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "copy_lead_portfolios_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "copy_lead_portfolios_member_key" UNIQUE ("member_id"),
    CONSTRAINT "copy_lead_portfolios_nickname_key" UNIQUE ("nickname"),
    CONSTRAINT "copy_lead_portfolios_nickname_length" CHECK (char_length("nickname") BETWEEN 3 AND 32),
    CONSTRAINT "copy_lead_portfolios_bio_length" CHECK (char_length("bio") <= 500),
    CONSTRAINT "copy_lead_portfolios_visibility" CHECK ("visibility" IN ('public', 'private')),
    CONSTRAINT "copy_lead_portfolios_invite" CHECK (("visibility" = 'private') = ("invite_code" IS NOT NULL)),
    CONSTRAINT "copy_lead_portfolios_max_copiers" CHECK ("max_copiers" BETWEEN 1 AND "staff_max_copiers"),
    CONSTRAINT "copy_lead_portfolios_staff_cap" CHECK ("staff_max_copiers" BETWEEN 1 AND 1000),
    CONSTRAINT "copy_lead_portfolios_min_copy" CHECK ("min_copy_amount" >= 0),
    CONSTRAINT "copy_lead_portfolios_share" CHECK ("profit_share_bps" BETWEEN 0 AND 2000),
    CONSTRAINT "copy_lead_portfolios_symbols_size" CHECK (cardinality("allowed_symbols") <= 200),
    CONSTRAINT "copy_lead_portfolios_status" CHECK ("status" IN ('active', 'suspended'))
);
