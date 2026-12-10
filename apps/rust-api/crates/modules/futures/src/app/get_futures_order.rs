use crate::domain::errors;
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{FuturesOrder, UseCases};
use crate::infra;

/// What `getFuturesOrder` returns.
pub type GetFuturesOrder = FuturesOrder;

impl UseCases {
    /// One order of the member as projected (SPT-12, SPT-13): what a client polls after a 202
    /// (XAP-5).
    ///
    /// # Errors
    /// `NOT_FOUND`, a database error.
    pub async fn get_futures_order(
        &self,
        member_id: Uuid,
        order_id: i64,
    ) -> Result<GetFuturesOrder, AppError> {
        infra::order(self.db.conn(), member_id, order_id)
            .await?
            .map(FuturesOrder::from)
            .ok_or_else(errors::order_not_found)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: getFuturesOrder rules (SPT-12)"]
    fn get_futures_order_rules() {}
}
