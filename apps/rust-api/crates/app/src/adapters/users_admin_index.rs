//! `oxb_mod_users` consumes the member search filters and list marks of subscriptions and moderation
//! (ENG-583, ADM-8, ADM-9).

use std::collections::HashSet;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::SubscriptionTier;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Deps;
use oxb_mod_safety::SafetyProvider;
use oxb_mod_subscriptions::SubscriptionsProvider;
use oxb_mod_users::AdminIndex;

/// Paid entitlements from subscriptions; flags and reports from the safety module's moderation reads.
pub struct UsersAdminIndex {
    subscriptions: SubscriptionsProvider,
    safety: SafetyProvider,
    db: Db,
}

impl UsersAdminIndex {
    pub fn new(deps: &Deps) -> Self {
        Self {
            subscriptions: oxb_mod_subscriptions::provider(deps),
            safety: oxb_mod_safety::provider(deps),
            db: deps.db.clone(),
        }
    }
}

#[async_trait]
impl AdminIndex for UsersAdminIndex {
    /// The reported member of a report id.
    async fn reported_user_of(&self, report_id: &str) -> Result<Option<String>, AppError> {
        Ok(self
            .safety
            .moderation()
            .reported_user_of(self.db.conn(), report_id)
            .await?)
    }

    /// The ids with an active or grace entitlement.
    async fn paid_among(
        &self,
        ids: &[String],
        tier: Option<&str>,
    ) -> Result<HashSet<String>, AppError> {
        let tier = tier.and_then(|t| {
            SubscriptionTier::ALL
                .iter()
                .copied()
                .find(|v| v.as_str() == t)
        });
        Ok(self
            .subscriptions
            .paid_among(ids, tier)
            .await?
            .into_iter()
            .collect())
    }

    /// The ids with an unresolved automatic flag; no ids is an empty set without a query.
    async fn flagged_among(&self, ids: &[String]) -> Result<HashSet<String>, AppError> {
        if ids.is_empty() {
            return Ok(HashSet::new());
        }
        let found = self
            .safety
            .moderation()
            .flagged_among(self.db.conn(), ids)
            .await?;
        Ok(found.into_iter().collect())
    }

    /// The ids with an open report against them; no ids is an empty set without a query.
    async fn open_reported_among(&self, ids: &[String]) -> Result<HashSet<String>, AppError> {
        if ids.is_empty() {
            return Ok(HashSet::new());
        }
        let found = self
            .safety
            .moderation()
            .open_reported_among(self.db.conn(), ids)
            .await?;
        Ok(found.into_iter().collect())
    }
}
