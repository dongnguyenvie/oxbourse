use oxb_kernel_core::enums::WithdrawalStatus;
use oxb_kernel_core::{AppError, day_start, ids};
use oxb_kernel_http::MemberPrincipal;
use oxb_mod_ledger_port::{Book, EntryKind, NewHold, WalletType};

use super::{UseCases, member_uuid};
use crate::domain::{
    RiskInputs, Withdrawal, address_not_whitelisted, amounts, asset_not_found, dual_required,
    idempotency_conflict, invalid_address, parse_address, review_required, risk_flags,
    withdraw_disabled, withdraw_limit_exceeded, withdrawals_disabled_demo, within_daily_limit,
};

/// What `createWithdrawal` takes (WAL-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateWithdrawalInput {
    /// The asset code (`USDT`).
    pub asset: String,
    pub chain_id: i64,
    /// Minor units of the asset, an integer string (EXC-12).
    pub amount: String,
    pub address: String,
    pub idempotency_key: String,
}

impl UseCases {
    /// Requests a withdrawal (FCT-12 first: refused while the demo faucet is on or once it issued a
    /// grant; WAL-20, WAL-21, WAL-26, WAL-28, WAL-29, SEC-9): a repeat of an
    /// idempotency key returns the first request (a different request → `IDEMPOTENCY_CONFLICT`);
    /// otherwise the member's fresh step-up, the EIP-55 address, the asset and network enabled,
    /// the amount's precision and min / max, the whitelist, the daily limit, then a hold of
    /// amount + fee on the member's real `funding` wallet (LED-10). A request with a risk flag or
    /// at the asset's review threshold waits in `requested` for staff (XAD-30); any other is
    /// `approved` at once.
    pub async fn create_withdrawal(
        &self,
        principal: &MemberPrincipal,
        input: CreateWithdrawalInput,
    ) -> Result<Withdrawal, AppError> {
        let user_id = principal.user_id.as_str();
        // FCT-12: a demo faucet deploy refuses every request first, so faucet money never leaves;
        // so does a deploy that ever issued a grant, with the flag off too.
        if self.demo_faucet || self.faucet.has_issued().await? {
            return Err(withdrawals_disabled_demo());
        }
        let member = member_uuid(user_id)?;
        let address = parse_address(input.address.trim()).ok_or_else(invalid_address)?;
        let net = self
            .registry()
            .await?
            .asset_network(input.asset.trim(), input.chain_id)?
            .ok_or_else(asset_not_found)?;
        let amounts = amounts(&input.amount, &net)?;
        let same =
            |w: &Withdrawal| w.same_request(net.asset_id, net.chain_id, &address, amounts.amount);
        if let Some(w) = self
            .repo
            .find_by_key(self.db.conn(), member, &input.idempotency_key)
            .await?
        {
            return if same(&w) {
                Ok(w)
            } else {
                Err(idempotency_conflict())
            };
        }
        self.guards.require_step_up(principal).await?;
        if !net.asset_enabled || !net.withdraw_enabled {
            return Err(withdraw_disabled());
        }
        let account_created_at = self.members.created_at(user_id).await?;
        let untraded_deposit = self.untraded_deposit(member, net.asset_id).await?;

        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let settings = self.repo.lock_settings(tx.conn(), member, now).await?;
        // A concurrent request with the same key committed while this one waited for the lock.
        if let Some(w) = self
            .repo
            .find_by_key(tx.conn(), member, &input.idempotency_key)
            .await?
        {
            tx.rollback().await?;
            return if same(&w) {
                Ok(w)
            } else {
                Err(idempotency_conflict())
            };
        }
        if settings.whitelist_enabled
            && !self
                .repo
                .whitelisted(tx.conn(), member, net.chain_id, &address, now)
                .await?
        {
            return Err(address_not_whitelisted());
        }
        let used = self
            .repo
            .used_since(tx.conn(), member, net.asset_id, day_start(now))
            .await?;
        if !within_daily_limit(net.daily_limit, used, amounts.amount) {
            return Err(withdraw_limit_exceeded());
        }
        let flags = risk_flags(&RiskInputs {
            now,
            account_created_at,
            whitelist_changed_at: settings.whitelist_changed_at,
            untraded_deposit,
        });
        let dual = dual_required(&net, amounts.amount);
        let review = dual || review_required(&net, amounts.amount, &flags);

        let id = ids::new();
        let hold_id = self
            .funds
            .place_hold(
                &mut tx,
                &NewHold {
                    member_id: member,
                    asset_id: net.asset_id,
                    book: Book::Real,
                    wallet_type: WalletType::Funding,
                    amount: amounts.hold,
                    idempotency_key: format!("withdrawal:{id}:hold"),
                    kind: EntryKind::Withdrawal,
                    reference: Some(format!("withdrawal:{id}")),
                },
            )
            .await?;
        let w = Withdrawal {
            id,
            user_id: member,
            asset_id: net.asset_id,
            asset_code: net.code.clone(),
            asset_scale: net.scale,
            network_id: net.network_id,
            chain_id: net.chain_id,
            address,
            amount: amounts.amount,
            fee: amounts.fee,
            chain_amount: amounts.chain,
            hold_id,
            idempotency_key: input.idempotency_key,
            status: if review {
                WithdrawalStatus::Requested
            } else {
                WithdrawalStatus::Approved
            },
            review_required: review,
            dual_required: dual,
            risk_flags: flags,
            first_approver_id: None,
            first_approved_at: None,
            approved_by: None,
            approved_at: (!review).then_some(now),
            rejected_by: None,
            reject_reason: None,
            failure_reason: None,
            tx_hash: None,
            closed_at: None,
            created_at: now,
            updated_at: now,
        };
        self.repo.insert_withdrawal(tx.conn(), &w).await?;
        tx.commit().await?;
        Ok(w)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: createWithdrawal checks, hold, idempotent repeat, review routing"]
    fn create_withdrawal_rules() {}
}
