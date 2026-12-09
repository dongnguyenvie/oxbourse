//! `oxb_mod_auth` consumes the ban list and the appeal offers of the moderation module (ENG-583).
//! The ban list and the appeal offers (a single-use token per sanction) come from moderation.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_auth::port::{AppealOffer, BanListQuery};
use oxb_mod_auth::{BanListChecker, SanctionAppeals};
use oxb_mod_moderation::{AppealOffers, BanQuery, ModerationProvider};

use super::ModerationUsers;

/// The moderation provider as auth consumes it.
pub struct AuthModeration {
    moderation: ModerationProvider,
    offers: AppealOffers,
}

impl AuthModeration {
    pub fn new(deps: &Deps) -> Self {
        Self {
            moderation: oxb_mod_moderation::provider(deps),
            offers: oxb_mod_moderation::appeal_offers(deps, Arc::new(ModerationUsers::new(deps))),
        }
    }
}

#[async_trait]
impl BanListChecker for AuthModeration {
    async fn is_banned(&self, q: &BanListQuery) -> Result<bool, AppError> {
        self.moderation
            .is_banned(&BanQuery {
                email: q.email.clone(),
                subject: q.subject.clone(),
                phone: q.phone.clone(),
            })
            .await
    }
}

#[async_trait]
impl SanctionAppeals for AuthModeration {
    async fn for_user(&self, user_id: &str) -> Result<AppealOffer, AppError> {
        Ok(offer(self.offers.for_user(user_id).await?))
    }

    async fn for_ban_list(&self, q: &BanListQuery) -> Result<AppealOffer, AppError> {
        let offer_of = self
            .offers
            .for_ban(&BanQuery {
                email: q.email.clone(),
                subject: q.subject.clone(),
                phone: q.phone.clone(),
            })
            .await?;
        Ok(offer(offer_of))
    }
}

fn offer(o: oxb_mod_moderation::AppealOffer) -> AppealOffer {
    AppealOffer {
        appeal_status: o.status,
        reason_category: o.reason_category,
        appeal_token: o.token,
    }
}
