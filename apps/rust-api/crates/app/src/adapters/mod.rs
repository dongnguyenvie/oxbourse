//! Adapters between modules (ENG-583): a consumer declares in its own crate the trait it needs;
//! the adapter here implements that trait on the provider module's `*_port`, so modules never
//! depend on each other. One file per consumer–provider pair: `adapters/<consumer>_<provider>.rs`.

mod admin_metrics;
mod admin_users;
mod appconfig_admin;
mod assets_admin;
mod auth_appconfig;
mod auth_users;
mod binary_ledger;
mod binary_marketdata;
mod ledger_admin;
mod noop;
mod notifications_admin;
mod notifications_users;
mod paper_ledger;
mod paper_stakes;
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
pub use binary_ledger::BinaryLedgerAdapter;
pub use binary_marketdata::IndexLogTicks;
pub use ledger_admin::LedgerAdmin;
pub use noop::{NoBlocks, NoChats, NoSanctions};
pub use notifications_admin::NotificationsAdmin;
pub use notifications_users::NotificationsUsers;
pub use paper_ledger::PaperLedgerAdapter;
pub use paper_stakes::PaperStakesAdapter;
pub use support_admin::SupportAdmin;
pub use support_files::SupportFiles;
pub use support_users::SupportUsers;
pub use users_auth::UsersAuth;
