-- Member passwords (auth, ACC-196..ACC-205): one Argon2id PHC string per member who set a
-- password. Kept apart from `identities` so an account's sign-in methods stay a list of
-- identities; purged with the member (ACC-61, registry in the users module).
-- Never edit this file once it is applied (ENG-400): a later change is a new migration.

CREATE TABLE "member_passwords" (
    "user_id" UUID NOT NULL,
    "password_hash" TEXT NOT NULL,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMPTZ(6) NOT NULL,

    CONSTRAINT "member_passwords_pkey" PRIMARY KEY ("user_id")
);
