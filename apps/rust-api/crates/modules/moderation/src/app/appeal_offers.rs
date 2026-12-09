//! The appeal offers of a refused sign-in, for auth (MOD-80, MOD-81).

use std::sync::Arc;

use oxb_infra_cache::Cache;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;

use super::appeal_tokens::{Claim, issue_token, unappealable};
use super::{Accounts, BanQuery, ModerationProvider, Repository};
use crate::domain::Action;

/// What a refused sign-in says about appealing.
#[derive(Debug, Clone, PartialEq)]
pub struct AppealOffer {
    /// `NONE`, `PENDING`, `UPHELD`, `OVERTURNED` or `UNAVAILABLE`.
    pub status: String,
    pub reason_category: Option<String>,
    /// Set only when the status is `NONE`.
    pub token: Option<String>,
}

fn unavailable(reason: Option<String>) -> AppealOffer {
    AppealOffer {
        status: "UNAVAILABLE".to_owned(),
        reason_category: reason,
        token: None,
    }
}

/// The offers of the moderation module.
pub struct AppealOffers {
    repo: Arc<dyn Repository>,
    db: Db,
    cache: Arc<dyn Cache>,
    accounts: Arc<dyn Accounts>,
    bans: ModerationProvider,
}

impl AppealOffers {
    pub fn new(
        repo: Arc<dyn Repository>,
        db: Db,
        cache: Arc<dyn Cache>,
        accounts: Arc<dyn Accounts>,
        bans: ModerationProvider,
    ) -> Self {
        Self {
            repo,
            db,
            cache,
            accounts,
            bans,
        }
    }

    /// The offer of the member's current sanction.
    pub async fn for_user(&self, user_id: &str) -> Result<AppealOffer, AppError> {
        let states = self.accounts.states(&[user_id.to_owned()]).await?;
        let typ = match states.get(user_id).map(|s| s.status.as_str()) {
            Some("BANNED") => "BAN",
            Some("SUSPENDED") => "SUSPEND",
            _ => return Ok(unavailable(None)),
        };
        let a = self
            .repo
            .latest_action(self.db.conn(), user_id, typ)
            .await?;
        self.offer_for(a).await
    }

    /// The offer of a ban-list hit; a hand-added entry has nothing to appeal.
    pub async fn for_ban(&self, q: &BanQuery) -> Result<AppealOffer, AppError> {
        let hit = self.bans.find_ban(q).await?;
        let Some(hit) = hit else {
            return Ok(unavailable(None));
        };
        let Some(action_id) = hit.action_id else {
            return Ok(unavailable(Some(hit.reason)));
        };
        let a = self.repo.action_by_id(self.db.conn(), &action_id).await?;
        self.offer_for(a).await
    }

    async fn offer_for(&self, a: Option<Action>) -> Result<AppealOffer, AppError> {
        let Some(a) = a else {
            return Ok(unavailable(None));
        };
        let reason = Some(a.reason.clone());
        if let Some(appeal) = self.repo.appeal_by_action(self.db.conn(), &a.id).await? {
            return Ok(AppealOffer {
                status: appeal.status,
                reason_category: reason,
                token: None,
            });
        }
        if unappealable(&a) {
            return Ok(unavailable(reason));
        }
        let token = issue_token(
            self.cache.as_ref(),
            &Claim {
                user_id: a.user_id.clone(),
                action_id: a.id.clone(),
            },
        )
        .await;
        Ok(AppealOffer {
            status: "NONE".to_owned(),
            reason_category: reason,
            token,
        })
    }
}
