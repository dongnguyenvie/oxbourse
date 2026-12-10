use oxb_kernel_core::AppError;

use super::{ListFuturesFundingRates, UseCases};

/// What `adminFuturesFundingRates` returns: the funding history of `listFuturesFundingRates`.
pub type AdminFuturesFundingRates = ListFuturesFundingRates;

impl UseCases {
    /// The newest `first` funding times of `symbol` and the next one (XAD-32, RSK-32).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, an event log error.
    pub async fn admin_futures_funding_rates(
        &self,
        symbol: &str,
        first: usize,
    ) -> Result<AdminFuturesFundingRates, AppError> {
        self.list_futures_funding_rates(symbol, first).await
    }
}

// Tested through the router in `crates/app/tests/operations_http.rs` (OXB-15.32, ENG-444).
