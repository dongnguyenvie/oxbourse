//! The user-data registry (ACC-61, ENG-129): what the account purge does to each table. Tables hold
//! member ids as bare uuid columns (no cross-module foreign keys), so this list is the one place that
//! says a table is covered; `pnpm --filter rust-api check:user-data` fails when a table of
//! `apps/rust-api/migrations` with a member-id column is missing here or a listed table does not
//! exist. The check reads the `table: "<name>"` fields.

/// What the purge does to one table's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// The module (`crates/modules/<name>`) that deletes the member's rows, in the users purge
    /// job (users) or in its `users.purged` listener.
    Purge(&'static str),
    /// The rows outlive the purge on purpose; the reason says why.
    Keep(&'static str),
    /// The table holds no member data.
    None,
}

/// One table of the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataFate {
    pub table: &'static str,
    pub fate: Fate,
}

/// The user-data registry.
pub const REGISTRY: &[DataFate] = &[
    // users, auth: the users purge job (app/purge) and the data export cleanup.
    DataFate {
        table: "users",
        fate: Fate::Keep(
            "Anonymised tombstone so reports, bans and audit rows keep their reference (ACC-61).",
        ),
    },
    DataFate {
        table: "identities",
        fate: Fate::Purge("users"),
    },
    DataFate {
        table: "sessions",
        fate: Fate::Purge("users"),
    },
    DataFate {
        table: "consents",
        fate: Fate::Purge("users"),
    },
    DataFate {
        table: "data_exports",
        fate: Fate::Purge("users"),
    },
    // files, photos: the storage objects and rows, on users.purged.
    DataFate {
        table: "files",
        fate: Fate::Purge("files"),
    },
    DataFate {
        table: "photos",
        fate: Fate::Purge("photos"),
    },
    // chats
    DataFate {
        table: "conversations",
        fate: Fate::Keep(
            "Closed on deletion and removed by the chat purge 180 days later (CHA-27).",
        ),
    },
    DataFate {
        table: "conversation_members",
        fate: Fate::Keep("Goes with its conversation (CHA-27)."),
    },
    DataFate {
        table: "messages",
        fate: Fate::Keep(
            "Goes with its conversation (CHA-27); report evidence until then (CHA-93).",
        ),
    },
    // safety, moderation
    DataFate {
        table: "blocks",
        fate: Fate::Purge("safety"),
    },
    DataFate {
        table: "reports",
        fate: Fate::Keep("Moderation record (SAF-12)."),
    },
    DataFate {
        table: "report_snapshots",
        fate: Fate::Keep("Evidence must survive the purge (SAF-12, SAF-34)."),
    },
    DataFate {
        table: "user_flags",
        fate: Fate::Keep("Moderation record (SAF-18)."),
    },
    DataFate {
        table: "moderation_actions",
        fate: Fate::Keep("Sanction history (moderation.md Actions)."),
    },
    DataFate {
        table: "ban_entries",
        fate: Fate::Keep("The ban list must outlive the account (ACC-70)."),
    },
    DataFate {
        table: "ban_appeals",
        fate: Fate::Keep("Kept like the action it appeals (MOD-80)."),
    },
    DataFate {
        table: "moderation_claims",
        fate: Fate::None,
    },
    // notifications, marketing
    DataFate {
        table: "push_tokens",
        fate: Fate::Purge("notifications"),
    },
    DataFate {
        table: "notification_preferences",
        fate: Fate::Purge("notifications"),
    },
    DataFate {
        table: "marketing_consents",
        fate: Fate::Purge("notifications"),
    },
    DataFate {
        table: "marketing_consent_events",
        fate: Fate::Purge("notifications"),
    },
    DataFate {
        table: "campaign_deliveries",
        fate: Fate::Purge("notifications"),
    },
    DataFate {
        table: "email_suppressions",
        fate: Fate::Keep("Hash of a bounced address; must outlive the purge (MKT-18)."),
    },
    DataFate {
        table: "campaigns",
        fate: Fate::None,
    },
    // subscriptions
    DataFate {
        table: "store_transactions",
        fate: Fate::Purge("subscriptions"),
    },
    DataFate {
        table: "entitlements",
        fate: Fate::Purge("subscriptions"),
    },
    DataFate {
        table: "store_notifications",
        fate: Fate::None,
    },
    // support
    DataFate {
        table: "support_requests",
        fate: Fate::Keep("Support history, like anonymous submissions (APP-15)."),
    },
    // admin, app-config: staff and product data, no member rows
    DataFate {
        table: "admin_accounts",
        fate: Fate::None,
    },
    DataFate {
        table: "admin_recovery_codes",
        fate: Fate::None,
    },
    DataFate {
        table: "admin_sessions",
        fate: Fate::None,
    },
    DataFate {
        table: "admin_audit_events",
        fate: Fate::Keep("Accountability log; before/after are redacted at write time (ADM-6)."),
    },
    DataFate {
        table: "daily_metrics",
        fate: Fate::None,
    },
    DataFate {
        table: "app_configs",
        fate: Fate::None,
    },
    DataFate {
        table: "legal_documents",
        fate: Fate::None,
    },
    // infra/events: the outbox; payloads name members but no column is a member id, and
    // relayed rows are swept after 7 days (ENG-91).
    DataFate {
        table: "outbox_events",
        fate: Fate::None,
    },
    // ledger
    DataFate {
        table: "ledger_accounts",
        fate: Fate::Keep(
            "Financial records: the ledger is append-only and kept for reconciliation (LED-4).",
        ),
    },
    // wallet
    DataFate {
        table: "wallet_withdrawals",
        fate: Fate::Keep(
            "Financial records: each withdrawal holds and moves ledger funds and is kept with the ledger (LED-4, WAL-27).",
        ),
    },
    DataFate {
        table: "wallet_withdraw_addresses",
        fate: Fate::Keep(
            "The destinations the member authorised, kept with the withdrawal records they cover (WAL-29).",
        ),
    },
    DataFate {
        table: "wallet_withdraw_settings",
        fate: Fate::Keep("The whitelist setting behind the member's withdrawal records (WAL-29)."),
    },
];
