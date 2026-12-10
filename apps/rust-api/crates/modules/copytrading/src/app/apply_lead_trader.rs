use crate::domain::errors;
use oxb_kernel_core::{AppError, FieldError};
use uuid::Uuid;

use super::{Application, UseCases, member_lock};
use crate::domain;
use crate::infra::{self, NewApplication};

/// The result of `applyLeadTrader`.
pub type ApplyLeadTrader = Application;

/// What `applyLeadTrader` takes (CPY-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyLeadTraderInput {
    pub member_id: Uuid,
    pub nickname: String,
    pub bio: String,
    pub avatar_file_id: Option<Uuid>,
}

impl UseCases {
    /// Files a lead trader application: nickname 3–32 and bio at most 500 characters, a member
    /// with an account of at least 30 days, at least `LEAD_MIN_BALANCE` USDT in the futures wallet
    /// and 10 closed futures trades; one pending application and one portfolio per member
    /// (CPY-1, CPY-2).
    ///
    /// # Errors
    /// 422 `VALIDATION_FAILED`, 409 `LEAD_ALREADY`, `LEAD_APPLICATION_PENDING`,
    /// `LEAD_NICKNAME_TAKEN`, 403 `LEAD_NOT_ELIGIBLE`, a database error.
    pub async fn apply_lead_trader(
        &self,
        input: ApplyLeadTraderInput,
    ) -> Result<ApplyLeadTrader, AppError> {
        let mut bad = Vec::new();
        let nickname = domain::nickname(&input.nickname);
        if nickname.is_none() {
            bad.push(FieldError::new(
                "body.nickname",
                "expected 3 to 32 characters",
            ));
        }
        let bio = domain::bio(&input.bio);
        if bio.is_none() {
            bad.push(FieldError::new(
                "body.bio",
                "expected at most 500 characters",
            ));
        }
        let (Some(nickname), Some(bio)) = (nickname, bio) else {
            return Err(AppError::validation(bad));
        };

        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        tx.advisory_lock(member_lock(input.member_id)).await?;
        if infra::portfolio_of(tx.conn(), input.member_id)
            .await?
            .is_some()
        {
            tx.rollback().await?;
            return Err(errors::already_lead());
        }
        if infra::has_pending(tx.conn(), input.member_id).await? {
            tx.rollback().await?;
            return Err(errors::application_pending());
        }
        if infra::nickname_taken(tx.conn(), &nickname, input.member_id).await? {
            tx.rollback().await?;
            return Err(errors::nickname_taken());
        }
        let facts = self.eligibility.facts(input.member_id).await?;
        let age_days = (now - facts.account_created_at).num_days();
        let unmet = domain::unmet(age_days, facts.futures_balance_units, facts.closed_trades);
        if !unmet.is_empty() {
            tx.rollback().await?;
            return Err(errors::not_eligible(unmet));
        }
        let row = infra::insert_application(
            tx.conn(),
            &NewApplication {
                id: Uuid::now_v7(),
                member_id: input.member_id,
                nickname: &nickname,
                bio: &bio,
                avatar_file_id: input.avatar_file_id,
                created_at: now,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(row.into())
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_http.rs` (`lead_applications_and_their_review`, OXB-9.11).
