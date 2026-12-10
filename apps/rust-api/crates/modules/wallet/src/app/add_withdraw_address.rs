use oxb_kernel_core::{AppError, ids};
use oxb_kernel_http::MemberPrincipal;

use super::{UseCases, member_uuid};
use crate::domain::{
    LABEL_MAX, WHITELIST_DELAY, WHITELIST_MAX, WhitelistAddress, address_exists, asset_not_found,
    invalid_address, parse_address, whitelist_full,
};

/// What `addWithdrawAddress` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddWithdrawAddressInput {
    pub chain_id: i64,
    pub address: String,
    pub label: String,
}

impl UseCases {
    /// Adds an address to the member's whitelist (WAL-29) after a fresh step-up (SEC-9): an
    /// EIP-55 address on a chain of the registry, at most 50 per member, usable 24 h after it is
    /// added. The change flags the member's withdrawals `SECURITY_CHANGE` for 24 h (WAL-26).
    pub async fn add_withdraw_address(
        &self,
        principal: &MemberPrincipal,
        input: AddWithdrawAddressInput,
    ) -> Result<WhitelistAddress, AppError> {
        let user_id = principal.user_id.as_str();
        let member = member_uuid(user_id)?;
        let address = parse_address(input.address.trim()).ok_or_else(invalid_address)?;
        let label: String = input.label.trim().chars().take(LABEL_MAX).collect();
        if !self.registry().await?.chain_known(input.chain_id) {
            return Err(asset_not_found());
        }
        self.guards.require_step_up(principal).await?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        self.repo.lock_settings(tx.conn(), member, now).await?;
        if self.repo.whitelist_count(tx.conn(), member).await? >= WHITELIST_MAX {
            return Err(whitelist_full());
        }
        let row = WhitelistAddress {
            id: ids::new(),
            user_id: member,
            chain_id: input.chain_id,
            address,
            label,
            usable_at: now + WHITELIST_DELAY,
            created_at: now,
        };
        if !self.repo.add_address(tx.conn(), &row).await? {
            return Err(address_exists());
        }
        self.repo.touch_whitelist(tx.conn(), member, now).await?;
        tx.commit().await?;
        Ok(row)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: addWithdrawAddress step-up, EIP-55, duplicate, cap, 24 h delay"]
    fn add_withdraw_address_rules() {}
}
