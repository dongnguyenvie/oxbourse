//! `oxb_mod_copytrading` keeps a copy wallet's funds on the ledger (CPY-10, CPY-14, ENG-583): the
//! system account `copy:<walletId>` of the futures wallet, so every move is one balanced entry. The
//! mirroring engine (CPY-20) moves the margin of each copy into the wallet's futures account (keyed
//! by the wallet id) and back once it is flat; the wallet's funds no position holds are both. It
//! maps and forwards only: the payout order (sweep first) is the copytrading module's, the close
//! loop the futures module's (`close_account`), the posting rule the ledger's (ENG-580).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_copytrading::app::{CopyAccounts, MirrorVenue};
use oxb_mod_copytrading::domain::copy_wallet::CLOSE_KEY_PREFIX;
use oxb_mod_futures::app::accounts;
use oxb_mod_ledger_port::{Owner, SubBalance};
use uuid::Uuid;

use super::copytrading_futures_mirror::{CopyBook, CopytradingMirror};

/// The ledger and the futures module as the copytrading module's [`CopyAccounts`].
pub struct CopytradingAccounts {
    assets: Arc<AssetsReader>,
    venue: CopytradingMirror,
}

impl CopytradingAccounts {
    /// The ledger and the assets reader on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
            venue: CopytradingMirror::new(deps),
        }
    }

    fn book(&self) -> &CopyBook {
        self.venue.book()
    }
}

#[async_trait]
impl CopyAccounts for CopytradingAccounts {
    async fn settlement_asset(&self) -> Result<Uuid, AppError> {
        let assets = self.assets.list().await?;
        let usdt = assets
            .iter()
            .find(|a| a.code == "USDT")
            .ok_or_else(|| AppError::internal("no USDT asset"))?;
        Uuid::parse_str(&usdt.id).map_err(|e| AppError::internal(format!("USDT asset id: {e}")))
    }

    async fn fund(
        &self,
        tx: &mut Tx<'_>,
        copier: Uuid,
        wallet: Uuid,
        asset: Uuid,
        amount: i64,
        key: &str,
    ) -> Result<(), AppError> {
        self.book()
            .transfer(
                tx,
                Owner::Member(copier),
                CopyBook::funds_owner(wallet),
                asset,
                i128::from(amount),
                key,
            )
            .await
    }

    async fn available(
        &self,
        tx: &mut Tx<'_>,
        wallet: Uuid,
        asset: Uuid,
    ) -> Result<i128, AppError> {
        let keys = [
            CopyBook::key(CopyBook::funds_owner(wallet), asset, SubBalance::Available),
            CopyBook::key(Owner::Member(wallet), asset, SubBalance::Available),
        ];
        Ok(self
            .book()
            .balances_of(tx.conn(), &keys)
            .await?
            .into_iter()
            .sum())
    }

    async fn free(&self, tx: &mut Tx<'_>, wallet: Uuid, asset: Uuid) -> Result<i128, AppError> {
        let keys = [CopyBook::key(
            Owner::Member(wallet),
            asset,
            SubBalance::Available,
        )];
        Ok(self
            .book()
            .balances_of(tx.conn(), &keys)
            .await?
            .into_iter()
            .sum())
    }

    async fn sweep(
        &self,
        tx: &mut Tx<'_>,
        wallet: Uuid,
        asset: Uuid,
        amount: i128,
        key: &str,
    ) -> Result<(), AppError> {
        self.book()
            .transfer(
                tx,
                Owner::Member(wallet),
                CopyBook::funds_owner(wallet),
                asset,
                amount,
                key,
            )
            .await
    }

    async fn refund(
        &self,
        tx: &mut Tx<'_>,
        copier: Uuid,
        wallet: Uuid,
        asset: Uuid,
        amount: i64,
        key: &str,
    ) -> Result<(), AppError> {
        self.book()
            .transfer(
                tx,
                CopyBook::funds_owner(wallet),
                Owner::Member(copier),
                asset,
                i128::from(amount),
                key,
            )
            .await
    }

    async fn held(&self, wallet: Uuid, asset: Uuid) -> Result<(i128, i128), AppError> {
        let total = self.venue.balance(wallet, asset).await?;
        let free = self.venue.free(wallet, asset).await?;
        let unrealized = self.venue.unrealized(wallet).await?;
        Ok((total - free, unrealized))
    }

    async fn open_positions(&self, tx: &mut Tx<'_>, wallet: Uuid) -> Result<i64, AppError> {
        accounts::open_count(tx.conn(), wallet).await
    }

    async fn close_positions(&self, _tx: &mut Tx<'_>, wallet: Uuid) -> Result<(), AppError> {
        self.book()
            .futures
            .close_account(wallet, CLOSE_KEY_PREFIX)
            .await
    }
}
