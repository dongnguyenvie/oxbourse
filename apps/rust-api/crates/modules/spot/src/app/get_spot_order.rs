use crate::domain::errors;
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{SpotOrder, UseCases};
use crate::infra;

/// What `getSpotOrder` returns.
pub type GetSpotOrder = SpotOrder;

impl UseCases {
    /// One order of the member as projected (SPT-12, SPT-13): what a client polls after a 202
    /// (XAP-5).
    ///
    /// # Errors
    /// `NOT_FOUND`, a database error.
    pub async fn get_spot_order(
        &self,
        member_id: Uuid,
        order_id: i64,
    ) -> Result<GetSpotOrder, AppError> {
        infra::order(self.db.conn(), member_id, order_id)
            .await?
            .map(SpotOrder::from)
            .ok_or_else(errors::order_not_found)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: getSpotOrder rules (SPT-12)"]
    fn get_spot_order_rules() {}
}
