use oxb_kernel_core::{AppError, FieldError, codes};
use uuid::Uuid;

use super::{Portfolio, UseCases, member_lock};
use crate::domain::mirror::{MAX_SLIPPAGE_BPS, MIN_SLIPPAGE_BPS};
use crate::domain::{self, MAX_PROFIT_SHARE_BPS, SYMBOLS_MAX, Visibility};
use crate::infra::{self, PortfolioUpdate};

/// The result of `updateMyLeadPortfolio`.
pub type UpdateMyLeadPortfolio = Portfolio;

/// What `updateMyLeadPortfolio` takes: every field absent is left as it is (CPY-3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateMyLeadPortfolioInput {
    pub member_id: Uuid,
    pub nickname: Option<String>,
    pub bio: Option<String>,
    pub avatar_file_id: Option<Uuid>,
    pub visibility: Option<Visibility>,
    pub max_copiers: Option<i32>,
    /// Minor units of USDT.
    pub min_copy_amount: Option<i64>,
    pub profit_share_bps: Option<i32>,
    pub allowed_symbols: Option<Vec<String>>,
    /// The slippage cap of mirrored orders, bps, 1 to 1 000; 0 returns to the config's
    /// `COPY_MAX_SLIPPAGE_BPS` (CPY-74).
    pub max_slippage_bps: Option<i32>,
}

impl UseCases {
    /// Changes the profile and the settings of the member's lead portfolio: public or private
    /// (private carries an invite code, public none), `maxCopiers` from 1 to the staff cap,
    /// `minCopyAmount` from 0, the profit share from 0 to 20 %, the allowed symbols (empty: all).
    /// A lower `maxCopiers` or a higher `minCopyAmount` applies to new follows only (CPY-3).
    ///
    /// # Errors
    /// 422 `VALIDATION_FAILED`, 404 when the member is not a lead trader, 409
    /// `LEAD_NICKNAME_TAKEN`, a database error.
    pub async fn update_my_lead_portfolio(
        &self,
        input: UpdateMyLeadPortfolioInput,
    ) -> Result<UpdateMyLeadPortfolio, AppError> {
        let mut tx = self.db.begin().await?;
        tx.advisory_lock(member_lock(input.member_id)).await?;
        let Some(current) = infra::portfolio_for_update(tx.conn(), input.member_id).await? else {
            tx.rollback().await?;
            return Err(AppError::not_found("no lead portfolio"));
        };

        let mut bad = Vec::new();
        let nickname = match &input.nickname {
            Some(raw) => domain::nickname(raw).or_else(|| {
                bad.push(FieldError::new(
                    "body.nickname",
                    "expected 3 to 32 characters",
                ));
                None
            }),
            None => Some(current.nickname.clone()),
        };
        let bio = match &input.bio {
            Some(raw) => domain::bio(raw).or_else(|| {
                bad.push(FieldError::new(
                    "body.bio",
                    "expected at most 500 characters",
                ));
                None
            }),
            None => Some(current.bio.clone()),
        };
        let max_copiers = input.max_copiers.unwrap_or(current.max_copiers);
        if !(1..=current.staff_max_copiers).contains(&max_copiers) {
            bad.push(FieldError::new(
                "body.maxCopiers",
                format!("expected 1 to {}", current.staff_max_copiers),
            ));
        }
        let min_copy_amount = input.min_copy_amount.unwrap_or(current.min_copy_amount);
        if min_copy_amount < 0 {
            bad.push(FieldError::new("body.minCopyAmount", "expected 0 or more"));
        }
        let profit_share_bps = input.profit_share_bps.unwrap_or(current.profit_share_bps);
        if !(0..=MAX_PROFIT_SHARE_BPS).contains(&profit_share_bps) {
            bad.push(FieldError::new(
                "body.profitShareBps",
                "expected 0 to 2000 (20 %)",
            ));
        }
        let max_slippage_bps = match input.max_slippage_bps {
            None => current.max_slippage_bps,
            Some(0) => None,
            Some(b)
                if (MIN_SLIPPAGE_BPS..=MAX_SLIPPAGE_BPS)
                    .contains(&u32::try_from(b).unwrap_or(0)) =>
            {
                Some(b)
            }
            Some(_) => {
                bad.push(FieldError::new(
                    "body.maxSlippageBps",
                    "expected 0 (the default) or 1 to 1000",
                ));
                None
            }
        };
        let mut symbols: Vec<String> = Vec::new();
        match &input.allowed_symbols {
            Some(list) => {
                if list.len() > SYMBOLS_MAX {
                    bad.push(FieldError::new(
                        "body.allowedSymbols",
                        "expected at most 200 symbols",
                    ));
                }
                for (i, raw) in list.iter().enumerate() {
                    match domain::symbol(raw) {
                        Some(s) if !symbols.contains(&s) => symbols.push(s),
                        Some(_) => {}
                        None => bad.push(
                            FieldError::new(
                                format!("body.allowedSymbols[{i}]"),
                                "expected a symbol",
                            )
                            .with_value(raw.clone()),
                        ),
                    }
                }
            }
            None => symbols.clone_from(&current.allowed_symbols),
        }
        let (Some(nickname), Some(bio)) = (nickname, bio) else {
            tx.rollback().await?;
            return Err(AppError::validation(bad));
        };
        if !bad.is_empty() {
            tx.rollback().await?;
            return Err(AppError::validation(bad));
        }
        if nickname != current.nickname
            && infra::nickname_taken(tx.conn(), &nickname, input.member_id).await?
        {
            tx.rollback().await?;
            return Err(AppError::conflict(
                codes::LEAD_NICKNAME_TAKEN,
                "the nickname is taken",
            ));
        }

        let visibility = input
            .visibility
            .or_else(|| Visibility::parse(&current.visibility))
            .unwrap_or(Visibility::Public);
        let invite_code = match visibility {
            Visibility::Public => None,
            Visibility::Private => Some(
                current
                    .invite_code
                    .clone()
                    .unwrap_or_else(domain::new_invite_code),
            ),
        };
        let row = infra::update_portfolio(
            tx.conn(),
            current.id,
            &PortfolioUpdate {
                nickname: &nickname,
                bio: &bio,
                avatar_file_id: input.avatar_file_id.or(current.avatar_file_id),
                visibility: visibility.as_str(),
                invite_code: invite_code.as_deref(),
                max_copiers,
                min_copy_amount,
                profit_share_bps,
                allowed_symbols: &symbols,
                max_slippage_bps,
                updated_at: self.clock.now(),
            },
        )
        .await?;
        let reason = infra::moderation::moderation_reason_of(tx.conn(), row.member_id).await?;
        tx.commit().await?;
        let mut out = Portfolio::from(row);
        out.moderation_reason = reason;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: updateMyLeadPortfolio rules (CPY-3)"]
    fn update_my_lead_portfolio_rules() {}
}
