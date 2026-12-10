//! The use cases of the faucet module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx. Other modules are reached through the traits below, adapted in `oxb_app` (ENG-583).

mod admin_get_faucet_stats;
mod admin_grant_faucet;
mod admin_set_faucet_paused;
mod create_faucet_topup;
mod faucet_status;
mod get_faucet_allowance;
mod issue;

pub use admin_get_faucet_stats::{AdminGetFaucetStats, StatsAsset};
pub use admin_grant_faucet::AdminGrantFaucetInput;
pub use admin_set_faucet_paused::Meta;
pub use create_faucet_topup::CreateFaucetTopupInput;
pub use faucet_status::{FaucetStatus, StatusAsset};
pub use get_faucet_allowance::AllowanceAsset;
pub use issue::Issued;

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_audit::AuditWriter;
use oxb_infra_ratelimit::Limiter;
use oxb_kernel_core::enums::{FaucetGrantSource, PermissionKey};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError, Tx};
use oxb_kernel_http::{AdminPrincipal, GuardState, Guards, RequestContext, StaffCall};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use crate::domain::{Asset, AssetStats, Caps, Grant, Settings, invalid_principal_id};

/// The tables of the module (`faucet_*`) and the asset registry it reads (WAL-2). `conn` is the
/// pool or the open transaction.
#[async_trait]
pub trait Repository: Send + Sync {
    /// The pause switch (FCT-4).
    async fn settings(&self, conn: Conn<'_>) -> Result<Settings, DbError>;
    /// The pause switch, locked `FOR UPDATE`.
    async fn lock_settings(&self, conn: Conn<'_>) -> Result<Settings, DbError>;
    /// Writes the pause switch.
    async fn write_settings(&self, conn: Conn<'_>, s: &Settings) -> Result<(), DbError>;
    /// Serialises the grants of one owner (a member's top-ups, a staff member's grants) until the
    /// transaction ends (FCT-10).
    async fn lock_owner(&self, conn: Conn<'_>, scope: &str, owner: Uuid) -> Result<(), DbError>;
    /// The grant of `source` with this key: `owner` is the member for `MEMBER`, the staff member
    /// for `STAFF`.
    async fn find_grant(
        &self,
        conn: Conn<'_>,
        source: FaucetGrantSource,
        owner: Uuid,
        key: &str,
    ) -> Result<Option<Grant>, DbError>;
    /// Σ amount of the member's own top-ups of the asset since `since` (FCT-10).
    async fn member_issued_since(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        asset_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Amount, DbError>;
    /// Whether any grant was ever made, a member's or a staff one (FCT-12).
    async fn any_grant(&self, conn: Conn<'_>) -> Result<bool, DbError>;
    /// Stores a grant.
    async fn insert_grant(&self, conn: Conn<'_>, g: &Grant) -> Result<(), DbError>;
    /// The issued totals per asset (FCT-21).
    async fn stats(&self, conn: Conn<'_>) -> Result<Vec<AssetStats>, DbError>;
}

/// The ledger entry of one grant (FCT-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantPosting {
    pub grant_id: Uuid,
    pub member_id: Uuid,
    pub asset_id: Uuid,
    pub amount: Amount,
}

/// What the module asks of the ledger (FCT-11).
#[async_trait]
pub trait Funds: Send + Sync {
    /// Posts one `faucet` entry on the caller's transaction: debit `system:faucet`, credit the
    /// member's real `funding` `available` account; key and reference `faucet:<grantId>` (LED-20).
    /// Returns the entry id.
    async fn post_grant(&self, tx: &mut Tx<'_>, grant: &GrantPosting) -> Result<Uuid, AppError>;
}

/// What the module asks of the users module: whether a member exists (FCT-20).
#[async_trait]
pub trait Members: Send + Sync {
    async fn exists(&self, user_id: Uuid) -> Result<bool, AppError>;
}

/// What the module asks of the assets module: registry assets by code (WAL-2), in the faucet's
/// words (ENG-567, ENG-583). The faucet never queries `assets`.
#[async_trait]
pub trait Assets: Send + Sync {
    /// The registry assets of these codes, any state, ordered by code.
    async fn assets(&self, codes: &[String]) -> Result<Vec<Asset>, AppError>;
}

/// The adapters of the other modules, built by `oxb_app` (ENG-583).
pub struct Providers {
    pub assets: Arc<dyn Assets>,
    pub funds: Arc<dyn Funds>,
    pub members: Arc<dyn Members>,
}

/// The faucet's configuration (`DEMO_FAUCET_ENABLED`, `FAUCET_LIMITS`, FCT-1, FCT-3).
#[derive(Debug, Clone, Default)]
pub struct FaucetSettings {
    pub enabled: bool,
    /// Asset code → caps, in the order of `FAUCET_LIMITS`.
    pub limits: Vec<(String, Caps)>,
}

impl FaucetSettings {
    /// The caps of an asset code, when it is listed.
    #[must_use]
    pub fn caps(&self, code: &str) -> Option<Caps> {
        self.limits.iter().find(|(c, _)| c == code).map(|(_, l)| *l)
    }
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    pub settings: FaucetSettings,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub limiter: Arc<dyn Limiter>,
    pub audit: Arc<dyn AuditWriter>,
    pub guards: Arc<Guards>,
    pub providers: Providers,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    settings: FaucetSettings,
    db: Db,
    clock: Arc<dyn Clock>,
    limiter: Arc<dyn Limiter>,
    audit: Arc<dyn AuditWriter>,
    guards: Arc<Guards>,
    funds: Arc<dyn Funds>,
    members: Arc<dyn Members>,
    assets: Arc<dyn Assets>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            repo: c.repo,
            settings: c.settings,
            db: c.db,
            clock: c.clock,
            limiter: c.limiter,
            audit: c.audit,
            guards: c.guards,
            funds: c.providers.funds,
            members: c.providers.members,
            assets: c.providers.assets,
        }
    }

    /// Refuses with 403 `PERMISSION_REQUIRED`, audited, unless the staff role grants `permission`
    /// (the one staff check, ADM-6, ENG-71).
    pub async fn require(
        &self,
        admin: &AdminPrincipal,
        ctx: &RequestContext,
        operation: &str,
        permission: PermissionKey,
    ) -> Result<(), AppError> {
        self.guards
            .require_permission(StaffCall {
                admin,
                operation,
                permission,
                ip: &ctx.client.ip,
                user_agent: &ctx.client.user_agent,
                request_id: &ctx.request_id,
            })
            .await
    }

    /// The registry asset of `code` and its caps, when the faucet issues it: listed in
    /// `FAUCET_LIMITS` and enabled in the registry (FCT-3); else `FAUCET_ASSET_UNAVAILABLE`.
    async fn issuable(&self, code: &str) -> Result<(Asset, Caps), AppError> {
        let caps = self
            .settings
            .caps(code)
            .ok_or_else(crate::domain::asset_unavailable)?;
        let asset = self
            .assets
            .assets(&[code.to_owned()])
            .await?
            .into_iter()
            .find(|a| a.code == code && a.enabled)
            .ok_or_else(crate::domain::asset_unavailable)?;
        Ok((asset, caps))
    }
}

/// A principal id as a uuid; one that does not parse is not authenticated.
pub(crate) fn principal_uuid(id: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(id).map_err(|_| invalid_principal_id())
}

/// Gives the `AdminAuth` and `MemberAuth` extractors the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
