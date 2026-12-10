//! `oxb_mod_copytrading` reads the account age, the futures wallet and the closed futures trades
//! of an applicant (CPY-1, ENG-583): from the users module, the ledger's balances and the futures
//! module (`oxb_mod_futures::app::accounts`), forwarded and mapped only (ENG-567).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_copytrading::app::{LeadEligibility, LeadFacts};
use oxb_mod_futures::app::accounts;
use oxb_mod_users::{AuthMembersProvider, UsersModule};
use uuid::Uuid;

use super::copytrading_futures_mirror::CopyBook;
use super::copytrading_futures_stats::{futures_balance, usdt};

/// The users module, the ledger balances and the futures fills as the copytrading module's
/// [`LeadEligibility`].
pub struct CopytradingEligibility {
    db: Db,
    members: Arc<AuthMembersProvider>,
    assets: Arc<AssetsReader>,
    book: CopyBook,
}

impl CopytradingEligibility {
    /// The readers on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        let users = UsersModule::new(deps, crate::modules::users_consumers(deps));
        Self {
            db: deps.db.clone(),
            members: users.auth_members(),
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
            book: CopyBook::new(deps),
        }
    }

    /// Whole USDT in the futures wallet, rounded down; 0 when there is no USDT asset.
    async fn futures_usdt_units(&self, member: Uuid) -> Result<i64, AppError> {
        let Some((asset, scale)) = usdt(&self.assets).await? else {
            return Ok(0);
        };
        let minor = futures_balance(&self.book, member, asset).await?;
        let scale =
            u32::try_from(scale).map_err(|_| AppError::internal("USDT scale below zero"))?;
        let units = minor / 10_i128.pow(scale);
        i64::try_from(units).map_err(|_| AppError::internal("futures balance out of range"))
    }
}

#[async_trait]
impl LeadEligibility for CopytradingEligibility {
    async fn facts(&self, member: Uuid) -> Result<LeadFacts, AppError> {
        let created = self
            .members
            .find(self.db.conn(), &member.to_string())
            .await?
            .map(|m| m.created_at);
        Ok(LeadFacts {
            account_created_at: created.ok_or_else(|| AppError::not_found("no such member"))?,
            futures_balance_units: self.futures_usdt_units(member).await?,
            closed_trades: accounts::closing_fills(&self.book.futures, member).await?,
        })
    }
}
