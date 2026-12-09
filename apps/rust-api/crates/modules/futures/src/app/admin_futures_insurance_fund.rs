//! `adminFuturesInsuranceFund` (XAD-32): the fund balance and the symbols paused to reduce-only
//! (RSK-21, RSK-22).

use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{FundAsset, UseCases};
use crate::domain::MarketStatus;
use crate::infra;

/// The insurance fund of the settle asset.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminFuturesInsuranceFund {
    pub asset_id: Uuid,
    pub asset_code: String,
    /// Settle-asset decimals: `balance` is in 10^-scale units.
    pub scale: u32,
    /// Minor units; negative when the fund is in shortfall (RSK-26).
    pub balance: i128,
    /// Symbols the risk service paused to reduce-only (RSK-22).
    pub reduce_only_symbols: Vec<String>,
}

impl UseCases {
    /// The settle asset of the perps: the first market's, v1 settles in one asset (FUT-1).
    pub(crate) async fn fund_asset(&self) -> Result<FundAsset, AppError> {
        let rows = infra::markets(self.db.conn()).await?;
        let first = rows.first().ok_or_else(|| {
            AppError::new(
                404,
                oxb_kernel_core::codes::UNKNOWN_SYMBOL,
                "no futures market",
            )
        })?;
        Ok(FundAsset {
            id: first.settle_asset_id,
            code: first.settle_code.clone(),
            scale: u32::try_from(first.settle_scale).unwrap_or(0),
        })
    }

    /// The fund's balance and the paused symbols.
    ///
    /// # Errors
    /// A database error.
    pub async fn admin_futures_insurance_fund(
        &self,
    ) -> Result<AdminFuturesInsuranceFund, AppError> {
        let asset = self.fund_asset().await?;
        let balance = self.book.fund_balance(&asset).await?;
        let reduce_only_symbols = infra::markets(self.db.conn())
            .await?
            .into_iter()
            .filter(|m| MarketStatus::parse(&m.status) == MarketStatus::ReduceOnly)
            .map(|m| m.symbol)
            .collect();
        Ok(AdminFuturesInsuranceFund {
            asset_id: asset.id,
            asset_code: asset.code,
            scale: asset.scale,
            balance,
            reduce_only_symbols,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminFuturesInsuranceFund rules (XAD-32)"]
    fn admin_futures_insurance_fund_rules() {}
}
