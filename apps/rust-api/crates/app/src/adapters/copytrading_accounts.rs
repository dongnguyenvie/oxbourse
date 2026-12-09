//! `oxb_mod_copytrading` keeps a copy wallet's funds on the ledger (CPY-10, CPY-14, ENG-583): the
//! system account `copy:<walletId>` of the futures wallet, so every move is one balanced entry. The
//! mirroring engine (CPY-20) moves the margin of each copy into the wallet's futures account (keyed
//! by the wallet id) and back once it is flat; the wallet's funds no position holds are both.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_copytrading::app::{CopyAccounts, MirrorVenue};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, WalletType,
};
use uuid::Uuid;

use super::copytrading_mirror::{CopyBook, CopytradingMirror};

/// The ledger as the copytrading module's [`CopyAccounts`].
pub struct CopytradingAccounts {
    ledger: Ledger,
    assets: Arc<AssetsReader>,
    book: CopyBook,
    venue: CopytradingMirror,
}

impl CopytradingAccounts {
    /// The ledger and the assets reader on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Ledger::new(deps.clock.clone()),
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
            book: CopyBook::new(deps),
            venue: CopytradingMirror::new(deps),
        }
    }

    fn key(owner: Owner, asset_id: Uuid) -> AccountKey {
        AccountKey {
            owner,
            asset_id,
            book: Book::Real,
            wallet_type: WalletType::Futures,
            sub_balance: SubBalance::Available,
        }
    }

    fn wallet_owner(wallet: Uuid) -> Owner {
        Owner::System(format!("copy:{wallet}"))
    }

    /// One `transfer` entry from `from` to `to`.
    async fn transfer(
        &self,
        tx: &mut Tx<'_>,
        from: Owner,
        to: Owner,
        asset: Uuid,
        amount: i64,
        key: &str,
    ) -> Result<(), AppError> {
        let from = self.ledger.account(tx, &Self::key(from, asset)).await?;
        let to = self.ledger.account(tx, &Self::key(to, asset)).await?;
        let amount = Amount::from_minor(i128::from(amount));
        self.ledger
            .post(
                tx,
                &NewEntry {
                    idempotency_key: key.to_owned(),
                    kind: EntryKind::Transfer,
                    reference: Some(key.to_owned()),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: from,
                            side: Side::Debit,
                            amount,
                        },
                        NewPosting {
                            account_id: to,
                            side: Side::Credit,
                            amount,
                        },
                    ],
                },
            )
            .await?;
        Ok(())
    }
}

#[async_trait]
impl CopyAccounts for CopytradingAccounts {
    async fn settlement_asset(&self) -> Result<Uuid, AppError> {
        let assets = self.assets.list().await?;
        assets
            .iter()
            .find(|a| a.code == "USDT")
            .and_then(|a| Uuid::parse_str(&a.id).ok())
            .ok_or_else(|| AppError::internal("no USDT asset"))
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
        self.transfer(
            tx,
            Owner::Member(copier),
            Self::wallet_owner(wallet),
            asset,
            amount,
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
        let funds = self
            .book
            .balance(tx, Self::wallet_owner(wallet), asset, SubBalance::Available)
            .await?;
        let free = self
            .book
            .balance(tx, Owner::Member(wallet), asset, SubBalance::Available)
            .await?;
        Ok(funds + free)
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
        // the free funds of the wallet's futures account join its funds account first, so the
        // refund of `available` never takes the funds account below zero
        self.book
            .sweep_free(tx, wallet, asset, &format!("copy-sweep:{wallet}:{key}"))
            .await?;
        self.transfer(
            tx,
            Self::wallet_owner(wallet),
            Owner::Member(copier),
            asset,
            amount,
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
        CopyBook::open_count(tx.conn(), wallet).await
    }

    async fn close_positions(&self, _tx: &mut Tx<'_>, wallet: Uuid) -> Result<(), AppError> {
        self.book.close_all(wallet).await
    }
}
