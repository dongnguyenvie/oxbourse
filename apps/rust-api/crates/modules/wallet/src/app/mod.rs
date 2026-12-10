//! The use cases of the wallet module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx. Other modules are reached through the traits below, adapted in `oxb_app` (ENG-583).

mod add_withdraw_address;
mod admin_approve_withdrawal;
mod admin_fail_withdrawal;
mod admin_reject_withdrawal;
mod admin_replace_withdrawal;
mod admin_withdrawals;
mod chain_watch_job;
mod create_withdrawal;
mod deposit_address;
mod fail_withdrawal;
mod my_withdrawals;
mod publish_chain_drifted;
mod publish_deposit_reorged;
mod publish_hot_wallet_over_limit;
mod recon_job;
mod remove_withdraw_address;
mod set_withdraw_whitelist;
mod sweep_job;
mod withdraw_addresses;
mod withdrawal_send_job;

pub use add_withdraw_address::AddWithdrawAddressInput;
pub use admin_approve_withdrawal::Meta;
pub use admin_withdrawals::AdminWithdrawalsInput;
pub use chain_watch_job::{ChainReader, ChainWatchStore, DepositCredit};
pub use create_withdrawal::CreateWithdrawalInput;
pub use deposit_address::{DepositAddress, DepositRepository};
pub use recon_job::{ReconFigures, ReconStore};
pub use sweep_job::{ChainGas, SweepMark, SweepStore};
pub use withdrawal_send_job::{ChainWriter, SendOutcome, SendStore, TxReceipt, WithdrawalCapture};

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_audit::AuditWriter;
use oxb_infra_events::Publisher;
use oxb_infra_signer::Signer;
use oxb_kernel_core::enums::{PermissionKey, WithdrawalStatus};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError, Tx};
use oxb_kernel_http::{AdminPrincipal, GuardState, Guards};
use oxb_kernel_money::Amount;
use oxb_mod_ledger_port::NewHold;
use uuid::Uuid;

use crate::domain::{
    DepositKeys, Registry, RegistryAsset, WhitelistAddress, WithdrawSettings, Withdrawal,
    invalid_member_id, permission_required,
};

/// The tables of the module (`wallet_*`). `conn` is the pool or the open transaction.
#[async_trait]
pub trait Repository: Send + Sync {
    /// The member's settings, the default when there is no row.
    async fn settings(&self, conn: Conn<'_>, user_id: Uuid) -> Result<WithdrawSettings, DbError>;
    /// Creates the member's settings row when missing and locks it `FOR UPDATE`: a member's
    /// requests and whitelist changes run one at a time (the daily limit sum, WAL-28).
    async fn lock_settings(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<WithdrawSettings, DbError>;
    /// Writes the whitelist flag and its change time.
    async fn set_whitelist(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        enabled: bool,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Sets the whitelist change time (an address added or removed).
    async fn touch_whitelist(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// The member's whitelisted addresses, newest first.
    async fn whitelist(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
    ) -> Result<Vec<WhitelistAddress>, DbError>;
    /// Whether `address` is on the member's whitelist of `chain_id` and usable at `now`.
    async fn whitelisted(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        chain_id: i64,
        address: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    /// How many addresses the member has.
    async fn whitelist_count(&self, conn: Conn<'_>, user_id: Uuid) -> Result<i64, DbError>;
    /// Adds an address; `false` when the member already has it on that chain.
    async fn add_address(&self, conn: Conn<'_>, row: &WhitelistAddress) -> Result<bool, DbError>;
    /// Removes one of the member's addresses; whether it existed.
    async fn remove_address(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<bool, DbError>;
    /// The member's withdrawal with this idempotency key (WAL-25).
    async fn find_by_key(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        key: &str,
    ) -> Result<Option<Withdrawal>, DbError>;
    /// Σ amount of the member's withdrawals of the asset created since `since`, not rejected or
    /// failed (WAL-28).
    async fn used_since(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        asset_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Amount, DbError>;
    /// Stores a new withdrawal.
    async fn insert_withdrawal(&self, conn: Conn<'_>, w: &Withdrawal) -> Result<(), DbError>;
    /// A withdrawal locked `FOR UPDATE`.
    async fn lock_withdrawal(
        &self,
        conn: Conn<'_>,
        id: Uuid,
    ) -> Result<Option<Withdrawal>, DbError>;
    /// Writes the state and approval fields of a withdrawal.
    async fn update_withdrawal(&self, conn: Conn<'_>, w: &Withdrawal) -> Result<(), DbError>;
    /// Up to `limit` of the member's withdrawals with id below `before`, newest first.
    async fn member_withdrawals(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        before: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<Withdrawal>, DbError>;
    /// Up to `limit` withdrawals (of `status` when given) with id above `after`, oldest first.
    async fn withdrawals(
        &self,
        conn: Conn<'_>,
        status: Option<WithdrawalStatus>,
        after: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<Withdrawal>, DbError>;
}

/// What the module asks of the ledger (LED-10, LED-11): holds on the caller's transaction.
#[async_trait]
pub trait Funds: Send + Sync {
    /// Places a hold; returns its id. `INSUFFICIENT_FUNDS` when available is short.
    async fn place_hold(&self, tx: &mut Tx<'_>, hold: &NewHold) -> Result<Uuid, AppError>;
    /// Releases a hold back to available; a closed hold is left as it is (LED-11).
    async fn release_hold(
        &self,
        tx: &mut Tx<'_>,
        hold_id: Uuid,
        idempotency_key: &str,
    ) -> Result<(), AppError>;
    /// Credits a confirmed deposit (WAL-11) in one `deposit` entry from `hot_wallet:<asset>` to
    /// the member's real `funding` wallet; returns the entry id. Idempotent on its key (LED-20).
    async fn credit_deposit(
        &self,
        tx: &mut Tx<'_>,
        credit: &DepositCredit,
    ) -> Result<Uuid, AppError>;
    /// Captures the hold of a confirmed withdrawal (WAL-21, LED-11): the amount to
    /// `hot_wallet:<asset>` (coins that left the hot wallet) in a `withdrawal` entry, then the fee
    /// from there to the `fees` system account in a `fee` entry; returns the capturing entry id.
    /// Idempotent on keys derived from the withdrawal id (LED-20).
    async fn capture_withdrawal(
        &self,
        tx: &mut Tx<'_>,
        capture: &WithdrawalCapture,
    ) -> Result<Uuid, AppError>;
    /// Posts the gas a mined transaction paid, a sweep-path one (WAL-33) or a withdrawal
    /// (WAL-22), in one `fee` entry from the `fees` system account to `hot_wallet:<coin>` (the
    /// coin left the addresses the exchange controls); returns the entry id. Idempotent on
    /// `<reference>:gas` (LED-20).
    async fn post_gas(&self, tx: &mut Tx<'_>, gas: &ChainGas) -> Result<Uuid, AppError>;
    /// What the exchange owes in an asset on the real book (WAL-27): members' available and
    /// locked (pending withdrawals included) and system liabilities, ledger minor units.
    async fn liabilities(&self, conn: Conn<'_>, asset_id: Uuid) -> Result<Amount, AppError>;
}

/// What the module asks of the auth module: the step-up mark of SEC-9.
#[async_trait]
pub trait StepUp: Send + Sync {
    /// Whether the member verified a step-up code within the last 5 minutes.
    async fn is_fresh(&self, user_id: &str, session_id: &str) -> Result<bool, AppError>;
}

/// What the module asks of the users module: the account age risk flag (WAL-26).
#[async_trait]
pub trait Members: Send + Sync {
    /// When the member's account was created; `None` for an unknown member.
    async fn created_at(&self, user_id: &str) -> Result<Option<DateTime<Utc>>, AppError>;
}

/// What the module asks of the trading engines: the `UNTRADED_DEPOSIT` risk flag (WAL-26) is a
/// credited deposit of the asset (the wallet's own record) the member has not traded since.
#[async_trait]
pub trait Trades: Send + Sync {
    /// Whether the member traded the asset at or after `since`.
    async fn traded_since(
        &self,
        user_id: Uuid,
        asset_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<bool, AppError>;
}

/// What the module asks of the demo faucet: whether this deploy ever issued faucet money, which
/// stops every withdrawal for good (FCT-12).
#[async_trait]
pub trait Faucet: Send + Sync {
    /// Whether any faucet grant exists.
    async fn has_issued(&self) -> Result<bool, AppError>;
}

/// What the staff operations ask of the admin side: whether a role grants a permission.
pub trait Staff: Send + Sync {
    fn grants(&self, role: &str, permission: PermissionKey) -> bool;
}

/// What the module asks of the assets module: the asset registry with its networks (WAL-2), in
/// the wallet's words (ENG-567, ENG-583). The wallet never queries `assets` or `asset_networks`.
#[async_trait]
pub trait AssetRegistry: Send + Sync {
    /// Every asset with its networks, assets by code, networks by chain then id.
    async fn assets(&self) -> Result<Vec<RegistryAsset>, AppError>;
}

/// The adapters of the other modules, built by `oxb_app` (ENG-583).
pub struct Providers {
    pub assets: Arc<dyn AssetRegistry>,
    pub funds: Arc<dyn Funds>,
    pub step_up: Arc<dyn StepUp>,
    pub members: Arc<dyn Members>,
    pub trades: Arc<dyn Trades>,
    pub staff: Arc<dyn Staff>,
    pub faucet: Arc<dyn Faucet>,
}

/// The chain watcher's settings (`CHAIN_WATCH_*`, WAL-11).
#[derive(Debug, Clone, Copy)]
pub struct WatchSettings {
    /// Blocks one tick scans at most (at least 1).
    pub batch_blocks: u64,
    /// The first block of a chain never scanned; `None` starts at the head.
    pub start_block: Option<u64>,
}

/// The chain reconciliation's settings (`CHAIN_COLD_ADDRESS`, `RECON_TOLERANCE`, WAL-27).
#[derive(Debug, Clone, Default)]
pub struct ReconSettings {
    /// The cold storage address, when set.
    pub cold_address: Option<String>,
    /// The drift, in ledger minor units, above which staff are alerted.
    pub tolerance: u64,
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    /// The deposit address tables (WAL-10).
    pub deposits: Arc<dyn DepositRepository>,
    /// The deposit chain node of `WALLET_DEPOSIT_XPUB`; `None` when unset or invalid (WAL-10).
    pub deposit_keys: Option<Arc<DepositKeys>>,
    /// The chain watcher's tables (WAL-11, WAL-12).
    pub watch_store: Arc<dyn ChainWatchStore>,
    /// The node the watcher reads (WAL-1).
    pub chain: Arc<dyn ChainReader>,
    pub watch: WatchSettings,
    /// The node the signing path sends to (WAL-22).
    pub writer: Arc<dyn ChainWriter>,
    /// The signing path's tables (`wallet_nonces`, the signed transaction, WAL-25).
    pub send_store: Arc<dyn SendStore>,
    /// The sweep path's tables (`wallet_sweeps`, the hot wallet alerts, WAL-33, WAL-34).
    pub sweep_store: Arc<dyn SweepStore>,
    /// The chain reconciliation's tables (`wallet_reconciliation_alerts`, WAL-27, WAL-35).
    pub recon_store: Arc<dyn ReconStore>,
    pub recon: ReconSettings,
    /// `DEMO_FAUCET_ENABLED`: every withdrawal request is refused (FCT-12), as it is once any
    /// faucet grant exists.
    pub demo_faucet: bool,
    /// The transaction signer of `Deps` (WAL-30).
    pub signer: Arc<dyn Signer>,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub events: Arc<dyn Publisher>,
    pub audit: Arc<dyn AuditWriter>,
    pub guards: Arc<Guards>,
    pub providers: Providers,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    deposits: Arc<dyn DepositRepository>,
    deposit_keys: Option<Arc<DepositKeys>>,
    watch_store: Arc<dyn ChainWatchStore>,
    chain: Arc<dyn ChainReader>,
    watch: WatchSettings,
    writer: Arc<dyn ChainWriter>,
    send_store: Arc<dyn SendStore>,
    sweep_store: Arc<dyn SweepStore>,
    recon_store: Arc<dyn ReconStore>,
    recon: ReconSettings,
    demo_faucet: bool,
    signer: Arc<dyn Signer>,
    db: Db,
    clock: Arc<dyn Clock>,
    events: Arc<dyn Publisher>,
    audit: Arc<dyn AuditWriter>,
    guards: Arc<Guards>,
    funds: Arc<dyn Funds>,
    step_up: Arc<dyn StepUp>,
    members: Arc<dyn Members>,
    trades: Arc<dyn Trades>,
    staff: Arc<dyn Staff>,
    faucet: Arc<dyn Faucet>,
    assets: Arc<dyn AssetRegistry>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            repo: c.repo,
            deposits: c.deposits,
            deposit_keys: c.deposit_keys,
            watch_store: c.watch_store,
            chain: c.chain,
            watch: c.watch,
            writer: c.writer,
            send_store: c.send_store,
            sweep_store: c.sweep_store,
            recon_store: c.recon_store,
            recon: c.recon,
            demo_faucet: c.demo_faucet,
            signer: c.signer,
            db: c.db,
            clock: c.clock,
            events: c.events,
            audit: c.audit,
            guards: c.guards,
            funds: c.providers.funds,
            step_up: c.providers.step_up,
            members: c.providers.members,
            trades: c.providers.trades,
            staff: c.providers.staff,
            faucet: c.providers.faucet,
            assets: c.providers.assets,
        }
    }

    /// The asset registry, read once for the caller's run (WAL-2).
    pub(crate) async fn registry(&self) -> Result<Registry, AppError> {
        Ok(Registry(self.assets.assets().await?))
    }

    /// Refuses with 403 `PERMISSION_REQUIRED` unless the staff role grants `permission`.
    pub fn require(
        &self,
        admin: &AdminPrincipal,
        permission: PermissionKey,
    ) -> Result<(), AppError> {
        if self.staff.grants(&admin.role, permission) {
            Ok(())
        } else {
            Err(permission_required())
        }
    }

    /// Refuses with 403 `STEP_UP_REQUIRED` unless this session of the member stepped up in the
    /// last 5 minutes (SEC-9: the proof is per session, so another session of the member, a
    /// hijacked one included, does not pass on it).
    pub(crate) async fn require_step_up(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> Result<(), AppError> {
        if self.step_up.is_fresh(user_id, session_id).await? {
            Ok(())
        } else {
            Err(crate::domain::step_up_required())
        }
    }
}

/// A member id of a principal as a uuid; a principal that does not parse is not a member.
pub(crate) fn member_uuid(user_id: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(user_id).map_err(|_| invalid_member_id())
}

/// Gives the `AdminAuth` and `MemberAuth` extractors the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
