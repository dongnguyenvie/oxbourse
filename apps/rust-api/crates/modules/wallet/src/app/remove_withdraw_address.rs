use oxb_kernel_core::AppError;
use oxb_kernel_http::MemberPrincipal;
use uuid::Uuid;

use super::{UseCases, member_uuid};
use crate::domain::address_not_found;

impl UseCases {
    /// Removes an address from the member's whitelist (WAL-29) after a fresh step-up (SEC-9);
    /// the change flags the member's withdrawals `SECURITY_CHANGE` for 24 h (WAL-26).
    pub async fn remove_withdraw_address(
        &self,
        principal: &MemberPrincipal,
        id: &str,
    ) -> Result<(), AppError> {
        let user_id = principal.user_id.as_str();
        let member = member_uuid(user_id)?;
        let not_found = || address_not_found();
        let id = Uuid::parse_str(id).map_err(|_| not_found())?;
        self.guards.require_step_up(principal).await?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        self.repo.lock_settings(tx.conn(), member, now).await?;
        if !self.repo.remove_address(tx.conn(), member, id).await? {
            return Err(not_found());
        }
        self.repo.touch_whitelist(tx.conn(), member, now).await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: removeWithdrawAddress removes only the member's own address"]
    fn remove_withdraw_address_rules() {}
}
