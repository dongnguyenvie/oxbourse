//! Adapters between modules (ENG-583): a consumer declares in its own crate the trait it needs;
//! the adapter here implements that trait on the provider module's `*_port`, so modules never
//! depend on each other. One file per consumer–provider pair: `adapters/<consumer>_<provider>.rs`.

mod admin_metrics;
mod admin_users;
mod appconfig_admin;
mod assets_admin;
mod auth_appconfig;
mod auth_users;
mod ledger_admin;
mod noop;
mod notifications_admin;
mod notifications_users;
mod spot_admin;
mod spot_depth;
mod spot_ledger;
mod spot_matching;
mod spot_notify;
mod spot_signer;
mod spot_wallet;
mod support_admin;
mod support_files;
mod support_users;
mod users_auth;

pub use admin_metrics::metric_sources;
pub use admin_users::consumers as admin_users_consumers;
pub use appconfig_admin::AppConfigAdmin;
pub use assets_admin::AssetsAdmin;
pub use auth_appconfig::AuthAppConfig;
pub use auth_users::AuthUsers;
pub use ledger_admin::LedgerAdmin;
pub use noop::{NoBlocks, NoChats, NoSanctions};
pub use notifications_admin::NotificationsAdmin;
pub use notifications_users::NotificationsUsers;
pub use spot_admin::{SpotAssets, SpotAudit, SpotMmControl};
pub use spot_depth::SpotDepth;
pub use spot_ledger::SpotLedger;
pub use spot_matching::SpotMatching;
pub use spot_notify::SpotNotify;
pub use spot_signer::SpotSigner;
pub use spot_wallet::SpotWallet;
pub use support_admin::SupportAdmin;
pub use support_files::SupportFiles;
pub use support_users::SupportUsers;
pub use users_auth::UsersAuth;
