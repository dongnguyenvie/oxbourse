//! `adminFuturesMarkets` (XAD-32): every perp market with its risk parameters, for the console.

use oxb_kernel_core::AppError;

use super::{ListFuturesMarkets, UseCases};

/// One market of `adminFuturesMarkets`.
pub type AdminFuturesMarkets = ListFuturesMarkets;

impl UseCases {
    /// Every perp market with its filters, max leverage, maintenance margin, fees, status and
    /// mark (XAD-32, RSK-6), by symbol.
    ///
    /// # Errors
    /// A database or event log error.
    pub async fn admin_futures_markets(&self) -> Result<Vec<AdminFuturesMarkets>, AppError> {
        self.list_futures_markets().await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminFuturesMarkets rules (XAD-32)"]
    fn admin_futures_markets_rules() {}
}
