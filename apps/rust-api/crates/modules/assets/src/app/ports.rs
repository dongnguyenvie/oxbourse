//! What the use cases need from storage and from the admin side. The traits speak
//! `oxb_kernel_db::Conn` and `DbError`, never a sqlx type, so they stay object safe and testable
//! with a fake.

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError, Tx};
use oxb_mod_admin_port::StaffAction;

use crate::domain::{Asset, AssetChanges, NetworkChanges, NewAsset, NewNetwork};

#[async_trait]
pub trait Repository: Send + Sync {
    /// Every asset (enabled or not) with its networks, by code.
    async fn list_assets(&self, conn: Conn<'_>) -> Result<Vec<Asset>, DbError>;

    /// One asset with its networks, or `None`.
    async fn find_asset(&self, conn: Conn<'_>, id: &str) -> Result<Option<Asset>, DbError>;

    /// Inserts an asset (enabled); a duplicate code is a unique constraint [`DbError`].
    async fn insert_asset(&self, conn: Conn<'_>, id: &str, asset: &NewAsset)
    -> Result<(), DbError>;

    /// Applies the changes; `false` when the asset does not exist.
    async fn update_asset(
        &self,
        conn: Conn<'_>,
        id: &str,
        changes: &AssetChanges,
    ) -> Result<bool, DbError>;

    /// Inserts a network of an asset with both flags off; `false` when the asset does not exist.
    async fn insert_network(
        &self,
        conn: Conn<'_>,
        id: &str,
        asset_id: &str,
        network: &NewNetwork,
    ) -> Result<bool, DbError>;

    /// Applies the changes; `false` when the network does not exist on that asset.
    async fn update_network(
        &self,
        conn: Conn<'_>,
        asset_id: &str,
        id: &str,
        changes: &NetworkChanges,
    ) -> Result<bool, DbError>;
}

/// What the staff operations ask of the admin side: the audit row of a staff action, written in
/// the caller's transaction (ENG-583; the adapter forwards to the admin `AuditProvider`).
#[async_trait]
pub trait Audit: Send + Sync {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError>;
}
