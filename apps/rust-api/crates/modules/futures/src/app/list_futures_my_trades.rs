use std::collections::BTreeMap;

use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::gateway::market_of;
use super::{FuturesTrade, UseCases};
use crate::infra;

/// One fill of `listFuturesMyTrades`.
pub type ListFuturesMyTrades = FuturesTrade;

/// The keyset of a trade page (ENG-61).
#[derive(Serialize, Deserialize)]
struct TradeCursor {
    id: i64,
}

impl UseCases {
    /// The member's perp fills, newest first, each from the member's side with its fee and
    /// realized `PnL` in the settle asset (FUT-13, FUT-14).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_futures_my_trades(
        &self,
        member_id: Uuid,
        symbol: Option<&str>,
        input: &PageInput,
    ) -> Result<Page<ListFuturesMyTrades>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<TradeCursor>)
            .transpose()?
            .map(|c| c.id);
        let rows = infra::trades(
            self.db.conn(),
            member_id,
            symbol,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        let mut markets = BTreeMap::new();
        for row in infra::markets(self.db.conn()).await? {
            markets.insert(row.symbol.clone(), market_of(&row)?);
        }
        let trades: Vec<ListFuturesMyTrades> = rows
            .into_iter()
            .map(|r| {
                let market = markets.get(&r.symbol);
                FuturesTrade::of(r, market)
            })
            .collect();
        paging::build(trades, input, |t: &ListFuturesMyTrades| TradeCursor {
            id: t.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listFuturesMyTrades rules (FUT-13, FUT-14)"]
    fn list_futures_my_trades_rules() {}
}
