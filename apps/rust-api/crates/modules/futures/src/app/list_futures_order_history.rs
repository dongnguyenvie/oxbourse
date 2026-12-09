use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{FuturesOrder, UseCases};
use crate::infra::{self, OrderScope};

/// One order of `listFuturesOrderHistory`.
pub type ListFuturesOrderHistory = FuturesOrder;

/// The keyset of an order page (ENG-61).
#[derive(Serialize, Deserialize)]
struct OrderCursor {
    at: DateTime<Utc>,
    id: i64,
}

impl UseCases {
    /// Every order of the member, newest first (SPT-8 `orderHistory`).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_futures_order_history(
        &self,
        member_id: Uuid,
        symbol: Option<&str>,
        input: &PageInput,
    ) -> Result<Page<ListFuturesOrderHistory>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<OrderCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let rows = infra::orders(
            self.db.conn(),
            member_id,
            symbol,
            OrderScope::All,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        let orders: Vec<ListFuturesOrderHistory> =
            rows.into_iter().map(FuturesOrder::from).collect();
        paging::build(orders, input, |o: &ListFuturesOrderHistory| OrderCursor {
            at: o.created_at,
            id: o.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listFuturesOrderHistory rules (SPT-8)"]
    fn list_futures_order_history_rules() {}
}
