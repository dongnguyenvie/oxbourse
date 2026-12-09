//! `myBinaryOrders` (BIN-16): the member's orders of one book, newest first, paged (ENG-61).

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{OrderQuery, OrderView, UseCases};

/// What narrows `myBinaryOrders`.
pub type MyBinaryOrdersFilter = OrderQuery;

/// The keyset of an orders page.
#[derive(Serialize, Deserialize)]
struct OrderCursor {
    at: DateTime<Utc>,
    id: Uuid,
}

impl UseCases {
    /// The member's orders matching `filter`, newest first, with their results and the prices of
    /// their rounds (BIN-16).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn my_binary_orders(
        &self,
        member_id: Uuid,
        filter: &MyBinaryOrdersFilter,
        input: &PageInput,
    ) -> Result<Page<OrderView>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<OrderCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let rows = self
            .views
            .orders(
                self.db.conn(),
                member_id,
                filter,
                after,
                i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
            )
            .await?;
        paging::build(rows, input, |r: &OrderView| OrderCursor {
            at: r.created_at,
            id: r.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: myBinaryOrders pages the member's orders of one book"]
    fn my_binary_orders_rules() {}
}
