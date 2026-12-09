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

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminFuturesFundingRates rules (XAD-32)"]
    fn admin_futures_funding_rates_rules() {}
}
