use oxb_kernel_core::AppError;

use super::{FundingRateRow, UseCases};

/// What `listFuturesFundingRates` returns (RSK-32): the funding history of a symbol, newest
/// first, and the next funding time.
#[derive(Debug, Clone, PartialEq)]
pub struct ListFuturesFundingRates {
    pub symbol: String,
    /// The next funding time, ms since the Unix epoch (the next multiple of 8 h, RSK-30).
    pub next_funding_time: i64,
    pub rates: Vec<FundingRateRow>,
}

/// The funding interval, ms (RSK-30: every 8 h on the UTC grid).
const FUNDING_INTERVAL_MS: i64 = 8 * 60 * 60 * 1000;

impl UseCases {
    /// The newest `first` funding times of `symbol` (RSK-32) from the risk service's funding log,
    /// and the next funding time.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, an event log error.
    pub async fn list_futures_funding_rates(
        &self,
        symbol: &str,
        first: usize,
    ) -> Result<ListFuturesFundingRates, AppError> {
        let market = self.market(symbol).await?;
        let rates = self.feeds.funding(&market.symbol, first).await?;
        let now = self.clock.now().timestamp_millis();
        let next_funding_time = (now.div_euclid(FUNDING_INTERVAL_MS) + 1) * FUNDING_INTERVAL_MS;
        Ok(ListFuturesFundingRates {
            symbol: market.symbol,
            next_funding_time,
            rates,
        })
    }
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`the_futures_compat_public_endpoints_answer_their_shapes`, OXB-15.37, RSK-32, ENG-442).
