//! `oxb_mod_wallet`: the on-chain wallet (wallet.md): withdrawal requests, their checks, holds and
//! approval states (WAL-20, WAL-21, WAL-26, WAL-28, WAL-29, XAD-30), HD deposit addresses from
//! an xpub (WAL-10), the chain watcher that records and credits deposits (WAL-11..13), and the
//! signing path that signs, broadcasts and confirms withdrawals through the signer (WAL-22, WAL-25,
//! WAL-32), and the sweeps of deposit addresses to the hot wallet with their gas top-ups and the
//! hot wallet limit alert (WAL-23, WAL-24, WAL-33, WAL-34), and the chain reconciliation against the ledger (WAL-27, WAL-35), on the asset registry (WAL-2).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `WalletModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;
use std::time::Duration;

use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};

pub use crate::app::{
    ChainGas, DepositCredit, Faucet, Funds, Members, Providers, Trades, WithdrawalCapture,
};
use crate::app::{Components, ReconSettings, UseCases, WatchSettings};
use crate::domain::DepositKeys;
use crate::domain::jobs::{
    CHAIN_RECONCILE, CHAIN_RECONCILE_CRON, CHAIN_RECONCILE_SCHEDULE, CHAIN_WATCH, CHAIN_WATCH_CRON,
    CHAIN_WATCH_SCHEDULE, SWEEP, SWEEP_CRON, SWEEP_SCHEDULE, WITHDRAWAL_SEND, WITHDRAWAL_SEND_CRON,
    WITHDRAWAL_SEND_SCHEDULE,
};
use oxb_infra_queue::HandlerOptions;
/// The ledger DTOs of [`Funds`], for the `oxb_app` adapter.
pub use oxb_mod_ledger_port as ledger_port;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "wallet";

/// The wallet module, built once at boot by `oxb_app::modules::wallet`.
pub struct WalletModule {
    cases: Arc<UseCases>,
}

impl WalletModule {
    /// Wires the use cases on the shared components and the adapters of the other modules.
    pub fn new(deps: &Deps, providers: Providers) -> Self {
        // One client for the watcher and the signing path: it connects on first use.
        let chain = Arc::new(infra::EvmChain::new(&deps.config.chain));
        Self {
            cases: Arc::new(UseCases::new(Components {
                repo: Arc::new(infra::PgStore),
                deposits: Arc::new(infra::PgStore),
                deposit_keys: deposit_keys(deps.config.signer.deposit_xpub.as_deref()),
                watch_store: Arc::new(infra::PgStore),
                chain: chain.clone(),
                watch: WatchSettings {
                    batch_blocks: deps.config.chain.watch_batch_blocks.max(1),
                    start_block: deps.config.chain.watch_start_block,
                },
                writer: chain.clone(),
                send_store: Arc::new(infra::PgStore),
                sweep_store: Arc::new(infra::PgStore),
                recon_store: Arc::new(infra::PgStore),
                recon: ReconSettings {
                    cold_address: deps.config.chain.cold_address.clone(),
                    tolerance: deps.config.chain.recon_tolerance,
                },
                demo_faucet: deps.config.faucet.enabled,
                signer: deps.signer.clone(),
                db: deps.db.clone(),
                clock: deps.clock.clone(),
                events: deps.events.clone(),
                audit: deps.audit.clone(),
                guards: deps.guards.clone(),
                providers,
            })),
        }
    }
}

/// The deposit chain node of `WALLET_DEPOSIT_XPUB` (WAL-10); unset or invalid leaves deposit
/// addresses unavailable (`DEPOSIT_UNAVAILABLE`), an invalid one logged at boot.
fn deposit_keys(xpub: Option<&str>) -> Option<Arc<DepositKeys>> {
    match DepositKeys::parse(xpub?) {
        Ok(keys) => Some(Arc::new(keys)),
        Err(e) => {
            tracing::error!(error = %e, "wallet: WALLET_DEPOSIT_XPUB is invalid; deposit addresses are off");
            None
        }
    }
}

impl Module for WalletModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    fn jobs(&self, jobs: &mut JobRegistry, outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            // WAL-26: a password change flags withdrawals `SECURITY_CHANGE` for 24 h
            let cases = self.cases.clone();
            oxb_infra_events::listen(
                jobs,
                outbox,
                NAME,
                oxb_mod_auth_port::PASSWORD_CHANGED,
                move |e: oxb_mod_auth_port::PasswordChanged, d| {
                    let cases = cases.clone();
                    async move { cases.record_password_change(e, d).await }
                },
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                CHAIN_WATCH,
                // A failed tick is not retried: the next one starts from the cursor.
                HandlerOptions::default()
                    .attempts(1)
                    .timeout(Duration::from_secs(120)),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_chain_watch().await }
                },
            )?;
            // WAL-11: every 15 s; ticks never overlap (the cursor row is locked).
            jobs.schedule(
                CHAIN_WATCH_SCHEDULE,
                CHAIN_WATCH_CRON,
                CHAIN_WATCH,
                &serde_json::json!({}),
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                WITHDRAWAL_SEND,
                // A failed pass is not retried: the next one takes the same withdrawals.
                HandlerOptions::default()
                    .attempts(1)
                    .timeout(Duration::from_secs(120)),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_withdrawal_send().await }
                },
            )?;
            // WAL-22: every 15 s; the row locks keep two passes from signing one withdrawal.
            jobs.schedule(
                WITHDRAWAL_SEND_SCHEDULE,
                WITHDRAWAL_SEND_CRON,
                WITHDRAWAL_SEND,
                &serde_json::json!({}),
            )?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                SWEEP,
                // A failed pass is not retried: the next one takes the same rows.
                HandlerOptions::default()
                    .attempts(1)
                    .timeout(Duration::from_secs(120)),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_sweep().await }
                },
            )?;
            // WAL-33: every minute; one open transaction per deposit address (a unique index).
            jobs.schedule(SWEEP_SCHEDULE, SWEEP_CRON, SWEEP, &serde_json::json!({}))?;
        }
        {
            let cases = self.cases.clone();
            jobs.register_typed(
                CHAIN_RECONCILE,
                // A failed run is not retried: the next hour tries again.
                HandlerOptions::default()
                    .attempts(1)
                    .timeout(Duration::from_secs(120)),
                move |_payload: serde_json::Value, _job| {
                    let cases = cases.clone();
                    async move { cases.run_chain_reconcile().await }
                },
            )?;
            // WAL-35: hourly, at minute 20.
            jobs.schedule(
                CHAIN_RECONCILE_SCHEDULE,
                CHAIN_RECONCILE_CRON,
                CHAIN_RECONCILE,
                &serde_json::json!({}),
            )?;
        }
        // gen:jobs
        Ok(())
    }
}

// The operations and their tags are checked in `crates/app/tests/module_router_tags.rs`
// (OXB-15.37, ENG-585).
