use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::UseCases;
use crate::infra;

/// What `getFuturesPositionMode` returns: the member's position mode (RSK-53).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetFuturesPositionMode {
    /// True in hedge mode (a `long` and a `short` position per symbol), false in one-way mode.
    pub dual_side_position: bool,
}

impl UseCases {
    /// The member's position mode (RSK-53): one-way until the member sets hedge mode.
    ///
    /// # Errors
    /// A database error.
    pub async fn get_futures_position_mode(
        &self,
        member_id: Uuid,
    ) -> Result<GetFuturesPositionMode, AppError> {
        Ok(GetFuturesPositionMode {
            dual_side_position: infra::hedge::dual_side(self.db.conn(), member_id).await?,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: getFuturesPositionMode rules (fill in with the use case)"]
    fn get_futures_position_mode_rules() {}
}
