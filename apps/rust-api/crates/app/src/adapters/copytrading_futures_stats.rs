//! `oxb_mod_copytrading` reads the lead's futures fills and wallet and the copy wallets' equity
//! for the public stats (CPY-4, CPY-8, ENG-583). It forwards to the futures module
//! (`oxb_mod_futures::app::accounts`) and the ledger's balances; the copy wallets are read by the
//! copytrading module itself (ENG-567).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_copytrading::app::{DayFacts, StatsSource};
use oxb_mod_futures::app::accounts;
use oxb_mod_ledger_port::{AccountKey, Owner, SubBalance};
use uuid::Uuid;

use super::copytrading_futures_mirror::CopyBook;

/// The USDT asset: its id and scale, `None` when the registry has none.
pub(crate) async fn usdt(assets: &AssetsReader) -> Result<Option<(Uuid, i16)>, AppError> {
    let assets = assets.list().await?;
    let Some(usdt) = assets.iter().find(|a| a.code == "USDT") else {
        return Ok(None);
    };
    let id =
        Uuid::parse_str(&usdt.id).map_err(|e| AppError::internal(format!("USDT asset id: {e}")))?;
    Ok(Some((id, usdt.scale)))
}

/// The futures balance (available plus locked) of `member` in `asset`, minor units.
pub(crate) async fn futures_balance(
    book: &CopyBook,
    member: Uuid,
    asset: Uuid,
) -> Result<i128, AppError> {
    let keys = [
        CopyBook::key(Owner::Member(member), asset, SubBalance::Available),
        CopyBook::key(Owner::Member(member), asset, SubBalance::Locked),
    ];
    Ok(book
        .balances_of(book.db.conn(), &keys)
        .await?
        .into_iter()
        .sum())
}

/// The futures fills, the ledger balances and the copy wallets' accounts as the copytrading
/// module's [`StatsSource`].
pub struct CopytradingStats {
    assets: Arc<AssetsReader>,
    book: CopyBook,
}

impl CopytradingStats {
    /// The readers on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
            book: CopyBook::new(deps),
        }
    }
}

#[async_trait]
impl StatsSource for CopytradingStats {
    async fn daily_facts(&self, member: Uuid) -> Result<Vec<DayFacts>, AppError> {
        Ok(accounts::daily_results(&self.book.futures, member)
            .await?
            .into_iter()
            .map(|d| DayFacts {
                day: d.day,
                pnl: d.pnl,
                closed: d.closed,
                wins: d.wins,
            })
            .collect())
    }

    async fn equity(&self, member: Uuid) -> Result<i64, AppError> {
        let Some((asset, _)) = usdt(&self.assets).await? else {
            return Ok(0);
        };
        let minor = futures_balance(&self.book, member, asset).await?;
        i64::try_from(minor).map_err(|_| AppError::internal("futures equity out of range"))
    }

    async fn wallets_equity(&self, wallets: &[(Uuid, Uuid)]) -> Result<i128, AppError> {
        // per wallet: its funds account, then its futures available and locked
        let keys: Vec<AccountKey> = wallets
            .iter()
            .flat_map(|(wallet, asset)| {
                [
                    CopyBook::key(
                        CopyBook::funds_owner(*wallet),
                        *asset,
                        SubBalance::Available,
                    ),
                    CopyBook::key(Owner::Member(*wallet), *asset, SubBalance::Available),
                    CopyBook::key(Owner::Member(*wallet), *asset, SubBalance::Locked),
                ]
            })
            .collect();
        Ok(self
            .book
            .balances_of(self.book.db.conn(), &keys)
            .await?
            .into_iter()
            .sum())
    }
}
