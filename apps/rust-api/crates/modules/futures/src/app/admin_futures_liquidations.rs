//! `adminFuturesLiquidations` (XAD-32): the `liquidation` ledger entries, newest first.

use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{Page, PageInput};

use super::{FundFlow, UseCases};

/// One liquidation fill's entry with the change it made to the fund.
pub type AdminFuturesLiquidations = FundFlow;

impl UseCases {
    /// Every `liquidation` entry (RSK-25), newest first.
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn admin_futures_liquidations(
        &self,
        input: &PageInput,
    ) -> Result<Page<AdminFuturesLiquidations>, AppError> {
        self.flows(true, input).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminFuturesLiquidations rules (XAD-32)"]
    fn admin_futures_liquidations_rules() {}
}
