//! No-op providers for the ports of kept modules whose provider module was removed (OXB-1.3,
//! docs/new-project.md §3.6): the consumer keeps its port, and these answer as if the removed
//! module had no data. A future module that provides one replaces its no-op here.

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_mod_auth::port::{AppealOffer, BanListQuery};
use oxb_mod_auth::{BanListChecker, SanctionAppeals};

/// No ban list and no sanctions: nobody is banned, and a refusal has no appeal to offer.
// TODO(ACC-70, ACC-71): the auth sign-in asks these ports (ENG-583); the module that holds the ban
// list and the appeals is not built yet.
pub struct NoSanctions;

#[async_trait]
impl BanListChecker for NoSanctions {
    async fn is_banned(&self, _: &BanListQuery) -> Result<bool, AppError> {
        Ok(false)
    }
}

fn no_appeal() -> AppealOffer {
    AppealOffer {
        appeal_status: "UNAVAILABLE".to_owned(),
        reason_category: None,
        appeal_token: None,
    }
}

#[async_trait]
impl SanctionAppeals for NoSanctions {
    async fn for_user(&self, _: &str) -> Result<AppealOffer, AppError> {
        Ok(no_appeal())
    }
    async fn for_ban_list(&self, _: &BanListQuery) -> Result<AppealOffer, AppError> {
        Ok(no_appeal())
    }
}

/// No trading engine yet: nothing is traded, so a credited deposit stays untraded and its asset's
/// withdrawals are flagged `UNTRADED_DEPOSIT` for staff review (WAL-26). The trading engines
/// replace it.
// TODO(WAL-26): the wallet's withdrawal risk flag asks this port (ENG-583); no module provides the
// member's trades to it yet.
pub struct NoTrades;

#[async_trait]
impl oxb_mod_wallet::Trades for NoTrades {
    async fn traded_since(
        &self,
        _: oxb_mod_wallet::ledger_port::Uuid,
        _: oxb_mod_wallet::ledger_port::Uuid,
        _: chrono::DateTime<chrono::Utc>,
    ) -> Result<bool, AppError> {
        Ok(false)
    }
}
