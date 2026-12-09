//! What the risk service reads of cross margin (RSK-51): for the members holding an open cross
//! position on a symbol, their futures wallet's `available` and their open cross positions on
//! every symbol, so a mark tick of the symbol can weigh each account as a whole.

use std::collections::BTreeMap;

use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::UseCases;
use super::gateway::position_of;
use crate::domain::{PositionSide, PositionState};
use crate::infra;

/// One member's cross account as stored now (RSK-51): the wallet's `available` in the settle
/// asset and the open cross positions by symbol and side (one-way `Both`, or hedge `Long` /
/// `Short`, RSK-53).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossHolder {
    pub member: Uuid,
    pub available: i128,
    pub positions: BTreeMap<(String, PositionSide), PositionState>,
}

impl UseCases {
    /// The cross accounts of the members holding an open cross position on `symbol`, by member
    /// (RSK-23, RSK-51). One settle asset per account: positions of markets settling in another
    /// asset than `symbol`'s are left out.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database error or a broken position row.
    pub async fn cross_accounts(&self, symbol: &str) -> Result<Vec<CrossHolder>, AppError> {
        let market = self.market(symbol).await?;
        let rows = infra::margin_type::cross_positions_around(self.db.conn(), symbol).await?;
        let mut accounts: BTreeMap<Uuid, BTreeMap<(String, PositionSide), PositionState>> =
            BTreeMap::new();
        for row in &rows {
            if row.symbol != symbol
                && self.market(&row.symbol).await?.settle_asset_id != market.settle_asset_id
            {
                continue;
            }
            accounts.entry(row.member_id).or_default().insert(
                (
                    row.symbol.clone(),
                    super::hedge::order_side(&row.position_side)?,
                ),
                position_of(row)?,
            );
        }
        if accounts.is_empty() {
            return Ok(Vec::new());
        }
        // a read: the transaction only carries the ledger reads, and is rolled back
        let mut tx = self.db.begin().await?;
        let mut out = Vec::with_capacity(accounts.len());
        for (member, positions) in accounts {
            let available = self
                .funds
                .available(&mut tx, member, market.settle_asset_id)
                .await?;
            out.push(CrossHolder {
                member,
                available,
                positions,
            });
        }
        tx.rollback().await?;
        Ok(out)
    }
}
