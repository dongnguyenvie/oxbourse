//! `oxb_mod_copytrading` keeps a copy wallet's funds on the ledger (CPY-10, CPY-14, ENG-583): the
//! system account `copy:<walletId>` of the futures wallet, so every move is one balanced entry.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_copytrading::app::CopyAccounts;
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, WalletType,
};
use uuid::Uuid;

/// The ledger as the copytrading module's [`CopyAccounts`].
pub struct CopytradingAccounts {
    ledger: Ledger,
    assets: Arc<AssetsReader>,
}

impl CopytradingAccounts {
    /// The ledger and the assets reader on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Ledger::new(deps.clock.clone()),
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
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
        let account = self
            .ledger
            .account(tx, &Self::key(Self::wallet_owner(wallet), asset))
            .await?;
        let balances = self.ledger.balances(tx.conn(), &[account]).await?;
        Ok(balances.first().map_or(0, |b| b.balance.minor()))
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

    // The mirroring engine (OXB-9.3) opens positions in copy wallets; until it does, a copy
    // wallet holds none and there is nothing to close.
    async fn open_positions(&self, _tx: &mut Tx<'_>, _wallet: Uuid) -> Result<i64, AppError> {
        Ok(0)
    }

    async fn close_positions(&self, _tx: &mut Tx<'_>, _wallet: Uuid) -> Result<(), AppError> {
        Ok(())
    }
}
