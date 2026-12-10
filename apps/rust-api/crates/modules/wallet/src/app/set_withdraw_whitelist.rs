use oxb_kernel_core::AppError;
use oxb_kernel_http::MemberPrincipal;

use super::{UseCases, member_uuid};
use crate::domain::WithdrawSettings;

impl UseCases {
    /// Turns the member's whitelist on or off (WAL-29) after a fresh step-up (SEC-9). A change
    /// flags the member's withdrawals `SECURITY_CHANGE` for 24 h (WAL-26); setting the current
    /// value changes nothing.
    pub async fn set_withdraw_whitelist(
        &self,
        principal: &MemberPrincipal,
        enabled: bool,
    ) -> Result<WithdrawSettings, AppError> {
        let user_id = principal.user_id.as_str();
        let member = member_uuid(user_id)?;
        self.guards.require_step_up(principal).await?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let current = self.repo.lock_settings(tx.conn(), member, now).await?;
        if current.whitelist_enabled == enabled {
            tx.rollback().await?;
            return Ok(current);
        }
        self.repo
            .set_whitelist(tx.conn(), member, enabled, now)
            .await?;
        tx.commit().await?;
        Ok(WithdrawSettings {
            whitelist_enabled: enabled,
            whitelist_changed_at: Some(now),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: setWithdrawWhitelist step-up, no-op on the same value, change time"]
    fn set_withdraw_whitelist_rules() {}
}
