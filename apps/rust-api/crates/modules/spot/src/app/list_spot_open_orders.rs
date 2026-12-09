use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{SpotOrder, UseCases};
use crate::infra::{self, OrderScope};

/// One order of `listSpotOpenOrders`.
pub type ListSpotOpenOrders = SpotOrder;

/// The keyset of an order page (ENG-61).
#[derive(Serialize, Deserialize)]
struct OrderCursor {
    at: DateTime<Utc>,
    id: i64,
}

impl UseCases {
    /// The member's open orders (`pending`, `new`, `partially_filled`), newest first (SPT-8 `openOrders`).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_spot_open_orders(
        &self,
        member_id: Uuid,
        symbol: Option<&str>,
        input: &PageInput,
    ) -> Result<Page<ListSpotOpenOrders>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<OrderCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let rows = infra::orders(
            self.db.conn(),
            member_id,
            symbol,
            OrderScope::Open,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        let orders: Vec<ListSpotOpenOrders> = rows.into_iter().map(SpotOrder::from).collect();
        paging::build(orders, input, |o: &ListSpotOpenOrders| OrderCursor {
            at: o.created_at,
            id: o.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listSpotOpenOrders rules (SPT-8)"]
    fn list_spot_open_orders_rules() {}
}
