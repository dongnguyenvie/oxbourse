//! `adminSpotMarkets` (XAD-21): every spot market, for the console.

use oxb_kernel_core::AppError;

use super::{ListSpotMarkets, UseCases};

/// One market of `adminSpotMarkets`.
pub type AdminSpotMarkets = ListSpotMarkets;

impl UseCases {
    /// Every spot market with its filters (XAD-21, SPT-10), halted ones too, by symbol.
    ///
    /// # Errors
    /// A database error.
    pub async fn admin_spot_markets(&self) -> Result<Vec<AdminSpotMarkets>, AppError> {
        self.list_spot_markets().await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminSpotMarkets rules (XAD-21)"]
    fn admin_spot_markets_rules() {}
}
