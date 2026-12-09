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
        fate: Fate::Keep("Anonymised tombstone so audit rows keep their reference (ACC-61)."),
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
    // files: the storage objects and rows, on users.purged.
    DataFate {
        table: "files",
        fate: Fate::Purge("files"),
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
    // paper
    DataFate {
        table: "paper_accounts",
        fate: Fate::Keep(
            "Faucet cooldown counters only, no personal data; the paper ledger rows stay with the ledger (LED-42).",
        ),
    },
    // binary
    DataFate {
        table: "binary_orders",
        fate: Fate::Keep(
            "Financial records: stakes and payouts match ledger entries and the pool, kept for reconciliation (BIN-13, LED-4).",
        ),
    },
    DataFate {
        table: "binary_member_events",
        fate: Fate::Keep(
            "A message counter only, no personal data; kept with the binary orders it numbers (BIN-16, XAP-21).",
        ),
    },
    DataFate {
        table: "ledger_adjustments",
        fate: Fate::Keep(
            "Financial records: the four-eyes record of an adjustment entry is kept with the ledger (LED-4, XAD-31).",
        ),
    },
    // faucet
    DataFate {
        table: "faucet_grants",
        fate: Fate::Keep(
            "Financial records: each grant mirrors a faucet ledger entry and is kept with the ledger (LED-4, FCT-24).",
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
    DataFate {
        table: "wallet_deposit_addresses",
        fate: Fate::Keep(
            "The member's deposit address: deposits to it are credited to the member and its index is never reused (WAL-10, WAL-11).",
        ),
    },
    DataFate {
        table: "wallet_deposits",
        fate: Fate::Keep(
            "Financial records: each credited deposit is a ledger entry and is kept with the ledger (LED-4, WAL-11, WAL-27).",
        ),
    },
    // apikeys: revoked on users.deleted, deleted on users.purged (XAP-6).
    DataFate {
        table: "api_keys",
        fate: Fate::Purge("apikeys"),
    },
    // copytrading: the application and the lead portfolio back copiers' money (CPY-30).
    DataFate {
        table: "copy_lead_applications",
        fate: Fate::Keep(
            "Lead trader applications: the decision record staff moderate on (CPY-50), kept with the audit log.",
        ),
    },
    DataFate {
        table: "copy_lead_portfolios",
        fate: Fate::Keep(
            "Lead portfolios: copiers' wallets and profit shares reference them (CPY-31), kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "copy_wallets",
        fate: Fate::Keep(
            "Copy wallets: the copier's money record and the high-water mark of profit shares (CPY-30, CPY-31), kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "copy_mirrors",
        fate: Fate::Keep(
            "Mirrored copies: the record behind each copied order and its errors (CPY-23), kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "copy_lead_transfers",
        fate: Fate::Keep(
            "Lead portfolio transfers: the record behind each ledger transfer of the portfolio's funds (CPY-70), kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "copy_profit_shares",
        fate: Fate::Keep(
            "Profit-share settlements: the record behind each copy-share ledger entry (CPY-31), kept with the ledger (LED-4).",
        ),
    },
    // spot
    DataFate {
        table: "spot_orders",
        fate: Fate::Keep(
            "Trading records: the order behind each ledger trade entry, kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "spot_trades",
        fate: Fate::Keep(
            "Trading records: the fills behind the ledger trade entries, kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "spot_listen_keys",
        fate: Fate::Keep(
            "Short-lived stream credentials: expire 60 minutes after the last keepalive (XAP-31) and hold no personal data.",
        ),
    },
    // futures
    DataFate {
        table: "futures_listen_keys",
        fate: Fate::Keep(
            "Short-lived stream credentials: expire 60 minutes after the last keepalive (XAP-31) and hold no personal data.",
        ),
    },
    DataFate {
        table: "futures_orders",
        fate: Fate::Keep(
            "Trading records: the order behind each ledger trade entry, kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "futures_trades",
        fate: Fate::Keep(
            "Trading records: the fills behind the ledger trade entries, kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "futures_positions",
        fate: Fate::Keep(
            "Trading records: the position whose margin the ledger holds, kept with the ledger (LED-4).",
        ),
    },
    DataFate {
        table: "futures_margin_changes",
        fate: Fate::Keep(
            "Trading records: the leverage and margin changes behind ledger transfers (LED-4).",
        ),
    },
    DataFate {
        table: "futures_margin_types",
        fate: Fate::Keep(
            "Trading records: the margin type that decides how the ledger backs a position (RSK-51, LED-4).",
        ),
    },
    DataFate {
        table: "futures_position_modes",
        fate: Fate::Keep(
            "Trading settings: the position mode the member's positions were held in (RSK-53).",
        ),
    },
    DataFate {
        table: "futures_stream_seqs",
        fate: Fate::Keep("A private stream message counter (XAP-21), no personal data."),
    },
];
