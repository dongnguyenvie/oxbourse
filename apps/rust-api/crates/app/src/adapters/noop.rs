//! No-op providers for the ports of kept modules whose provider module was removed (OXB-1.3,
//! docs/new-project.md §3.6): the consumer keeps its port, and these answer as if the removed
//! module had no data. A future module that provides one replaces its no-op here.

use std::collections::HashSet;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_mod_auth::port::{AppealOffer, BanListQuery};
use oxb_mod_auth::{BanListChecker, SanctionAppeals};

/// No ban list and no sanctions: nobody is banned, and a refusal has no appeal to offer.
// TODO(OXB-14.26): the moderation module that held the ban list (ACC-70, ACC-71) was removed; no
// ticket ports it yet, so this stays until one does.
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

/// No blocks between members.
// TODO(OXB-14.26): the safety module that holds blocks was removed; no ticket ports it yet.
pub struct NoBlocks;

#[async_trait]
impl oxb_mod_notifications::Blocks for NoBlocks {
    async fn blocked_among(&self, _: &str, _: &[String]) -> Result<HashSet<String>, AppError> {
        Ok(HashSet::new())
    }
}

/// No conversations: no chat push is ever queued, and the badge is zero.
// TODO(OXB-14.26): the chat module was removed (chat.md); no ticket ports it yet, and the chat push
// path goes with it.
pub struct NoChats;

#[async_trait]
impl oxb_mod_notifications::Chats for NoChats {
    async fn conversation_open(&self, _: &str) -> Result<Option<bool>, AppError> {
        Ok(None)
    }
    async fn is_viewing(&self, _: &str, _: &str) -> bool {
        false
    }
    async fn unread_messages(&self, _: &str) -> Result<i64, AppError> {
        Ok(0)
    }
}

/// No trading engine yet: nothing is traded, so a credited deposit stays untraded and its asset's
/// withdrawals are flagged `UNTRADED_DEPOSIT` for staff review (WAL-26). The trading engines
/// replace it.
// TODO(OXB-14.26): no trade provider is wired to the wallet yet; the spot module that replaces it
// has no ticket for this port.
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
