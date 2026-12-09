//! `depositAddress` (WAL-10): the member's deposit address and the asset's networks that take
//! deposits. The address is child `<index>` of the deposit chain node `m/44'/60'/1'/0`, derived
//! from `WALLET_DEPOSIT_XPUB`; the index is allocated on the first request and never reused.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

use super::{UseCases, member_uuid};
use crate::domain::{
    DepositAsset, DepositNetwork, MemberDepositAddress, asset_not_found, deposit_disabled,
    deposit_unavailable,
};

/// The deposit tables of the module (`wallet_deposit_addresses`, its index sequence) and the
/// asset registry it reads (WAL-2). `conn` is the pool or the open transaction.
#[async_trait]
pub trait DepositRepository: Send + Sync {
    /// The asset by code with every network of it; `None` for an unknown asset.
    async fn deposit_asset(
        &self,
        conn: Conn<'_>,
        asset_code: &str,
    ) -> Result<Option<DepositAsset>, DbError>;
    /// The member's deposit address, if one was allocated.
    async fn member_deposit_address(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
    ) -> Result<Option<MemberDepositAddress>, DbError>;
    /// The next unused derivation index (a sequence: an index is handed out once, never twice).
    async fn next_deposit_index(&self, conn: Conn<'_>) -> Result<u32, DbError>;
    /// Stores the member's address; `false` when the member already has one (a concurrent
    /// request won; its index stays unused).
    async fn insert_deposit_address(
        &self,
        conn: Conn<'_>,
        row: &MemberDepositAddress,
    ) -> Result<bool, DbError>;
}

/// What `depositAddress` returns: the member's address and the asset's enabled networks.
#[derive(Debug, Clone, PartialEq)]
pub struct DepositAddress {
    pub asset: String,
    pub address: String,
    pub networks: Vec<DepositNetwork>,
}

/// Derivation attempts before giving up: BIP-32 skips an index whose child is invalid
/// (probability below 2^-127 each), so more than one is never expected.
const MAX_ATTEMPTS: usize = 4;

impl UseCases {
    /// The member's deposit address for `asset` (WAL-10): 404 for an unknown asset, 422
    /// `DEPOSIT_DISABLED` when the asset or every network of it is closed to deposits (WAL-4),
    /// 503 `DEPOSIT_UNAVAILABLE` without a valid xpub or when a stored address no longer derives
    /// from it (the xpub was changed under allocated addresses).
    pub async fn deposit_address(
        &self,
        user_id: &str,
        asset: &str,
    ) -> Result<DepositAddress, AppError> {
        let member = member_uuid(user_id)?;
        let found = self
            .deposits
            .deposit_asset(self.db.conn(), asset)
            .await?
            .ok_or_else(asset_not_found)?;
        let networks: Vec<DepositNetwork> = found
            .networks
            .into_iter()
            .filter(|n| n.deposit_enabled)
            .collect();
        if !found.enabled || networks.is_empty() {
            return Err(deposit_disabled());
        }
        let row = self.member_address(member).await?;
        Ok(DepositAddress {
            asset: found.code,
            address: row.address,
            networks,
        })
    }

    /// The member's allocated address, checked against the xpub, or a new one.
    async fn member_address(&self, member: Uuid) -> Result<MemberDepositAddress, AppError> {
        let keys = self.deposit_keys.as_ref().ok_or_else(deposit_unavailable)?;
        if let Some(row) = self
            .deposits
            .member_deposit_address(self.db.conn(), member)
            .await?
        {
            return match keys.address(row.index) {
                Ok(derived) if derived == row.address => Ok(row),
                _ => Err(deposit_unavailable()),
            };
        }
        let now: DateTime<Utc> = self.clock.now();
        for _ in 0..MAX_ATTEMPTS {
            let index = self.deposits.next_deposit_index(self.db.conn()).await?;
            let Ok(address) = keys.address(index) else {
                continue;
            };
            let row = MemberDepositAddress {
                user_id: member,
                index,
                address,
                created_at: now,
            };
            if self
                .deposits
                .insert_deposit_address(self.db.conn(), &row)
                .await?
            {
                return Ok(row);
            }
            // A concurrent request allocated first: answer with its address.
            return self
                .deposits
                .member_deposit_address(self.db.conn(), member)
                .await?
                .ok_or_else(|| AppError::internal("deposit address vanished"));
        }
        Err(deposit_unavailable())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: depositAddress allocates once per member, reuses the row, refuses a disabled asset and a changed xpub"]
    fn deposit_address_rules() {}
}
