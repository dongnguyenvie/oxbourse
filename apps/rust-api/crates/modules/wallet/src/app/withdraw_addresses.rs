use oxb_kernel_core::AppError;

use super::{UseCases, member_uuid};
use crate::domain::{WhitelistAddress, WithdrawSettings};

impl UseCases {
    /// The member's whitelist setting and addresses, newest first (WAL-29).
    pub async fn withdraw_addresses(
        &self,
        user_id: &str,
    ) -> Result<(WithdrawSettings, Vec<WhitelistAddress>), AppError> {
        let member = member_uuid(user_id)?;
        let settings = self.repo.settings(self.db.conn(), member).await?;
        let rows = self.repo.whitelist(self.db.conn(), member).await?;
        Ok((settings, rows))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: listWithdrawAddresses lists only the member's addresses"]
    fn withdraw_addresses_rules() {}
}
