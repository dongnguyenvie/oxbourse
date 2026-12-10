use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{SpotTrade, UseCases};
use crate::infra;

/// One fill of `listSpotMyTrades`.
pub type ListSpotMyTrades = SpotTrade;

/// The keyset of a trade page (ENG-61).
#[derive(Serialize, Deserialize)]
struct TradeCursor {
    id: i64,
}

impl UseCases {
    /// The member's fills, newest first, each from the member's side: its order, side, maker or
    /// taker, and its fee (SPT-8 `myTrades`).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_spot_my_trades(
        &self,
        member_id: Uuid,
        symbol: Option<&str>,
        input: &PageInput,
    ) -> Result<Page<ListSpotMyTrades>, AppError> {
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
        let trades: Vec<ListSpotMyTrades> = rows.into_iter().map(SpotTrade::from).collect();
        paging::build(trades, input, |t: &ListSpotMyTrades| TradeCursor {
            id: t.id,
        })
    }
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`spot_orders_are_cancelled_and_their_trades_listed`, OXB-15.37, ENG-442).
