//! Adapters between modules (ENG-583): a consumer declares in its own crate the trait it needs;
//! the adapter here implements that trait on the provider module's `*_port`, so modules never
//! depend on each other. One file per consumer–provider pair: `adapters/<consumer>_<provider>.rs`.

mod admin_metrics;
mod admin_users;
mod appconfig_admin;
mod assets_admin;
mod auth_appconfig;
mod auth_users;
mod faucet_admin;
mod faucet_ledger;
mod faucet_users;
mod ledger_admin;
mod noop;
mod notifications_admin;
mod notifications_users;
mod support_admin;
mod support_files;
mod support_users;
mod users_auth;
mod wallet_admin;
mod wallet_auth;
mod wallet_ledger;
mod wallet_users;

pub use admin_metrics::metric_sources;
pub use admin_users::consumers as admin_users_consumers;
pub use appconfig_admin::AppConfigAdmin;
pub use assets_admin::AssetsAdmin;
pub use auth_appconfig::AuthAppConfig;
pub use auth_users::AuthUsers;
pub use faucet_admin::FaucetAdmin;
pub use faucet_ledger::FaucetLedger;
pub use faucet_users::FaucetUsers;
pub use ledger_admin::LedgerAdmin;
pub use noop::{NoBlocks, NoChats, NoSanctions, NoTrades};
pub use notifications_admin::NotificationsAdmin;
pub use notifications_users::NotificationsUsers;
pub use support_admin::SupportAdmin;
pub use support_files::SupportFiles;
pub use support_users::SupportUsers;
pub use users_auth::UsersAuth;
pub use wallet_admin::WalletAdmin;
pub use wallet_auth::WalletAuth;
pub use wallet_ledger::WalletLedger;
pub use wallet_users::WalletUsers;
