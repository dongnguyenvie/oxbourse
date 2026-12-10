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

// Tested through the router in `crates/app/tests/operations_http.rs` (OXB-15.32, ENG-444).
