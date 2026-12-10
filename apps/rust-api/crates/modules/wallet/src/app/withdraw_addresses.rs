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

// Tested in `crates/app/tests/wallet_ops_flows.rs` (OXB-15.37, ENG-442, ENG-444).
