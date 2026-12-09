use oxb_kernel_core::{AppError, FieldError};
use uuid::Uuid;

use super::{GetFuturesPositionMode, UseCases};
use crate::infra;

/// What `setFuturesPositionMode` returns: the mode now.
pub type SetFuturesPositionMode = GetFuturesPositionMode;

/// What `setFuturesPositionMode` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFuturesPositionModeInput {
    pub member_id: Uuid,
    /// True for hedge mode, false for one-way mode.
    pub dual_side_position: bool,
}

impl UseCases {
    /// Sets the member's position mode for every perp market (RSK-53). Setting the mode the
    /// member is in changes nothing; a change needs every futures position flat with no margin
    /// and no open order (untriggered orders included), else `VALIDATION_FAILED` on
    /// `body.dualSidePosition`. The mode row is locked, so an order admission of the member
    /// (which reads it under the same lock) never sees a mode change halfway.
    ///
    /// # Errors
    /// `VALIDATION_FAILED`, a database error.
    pub async fn set_futures_position_mode(
        &self,
        input: SetFuturesPositionModeInput,
    ) -> Result<SetFuturesPositionMode, AppError> {
        let mut tx = self.db.begin().await?;
        let now_dual = infra::hedge::lock_dual_side(&mut tx, input.member_id).await?;
        if now_dual != input.dual_side_position {
            if infra::hedge::has_open_futures(&mut tx, input.member_id).await? {
                return Err(AppError::validation([FieldError::new(
                    "body.dualSidePosition",
                    "close every futures position and cancel every open futures order first (RSK-53)",
                )]));
            }
            infra::hedge::set_dual_side(
                &mut tx,
                input.member_id,
                input.dual_side_position,
                self.clock.now(),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(GetFuturesPositionMode {
            dual_side_position: input.dual_side_position,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: setFuturesPositionMode rules (fill in with the use case)"]
    fn set_futures_position_mode_rules() {}
}
