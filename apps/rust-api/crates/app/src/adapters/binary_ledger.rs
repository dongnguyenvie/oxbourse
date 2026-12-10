//! `oxb_mod_binary` consumes the ledger (ENG-583): the quote asset, the stake entry from the
//! member's `binary` wallet to the `binary_pool` system account of the same book (BIN-10, PAP-7),
//! and the settlement entries back from the pool to the wallet (BIN-12, BIN-23).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_binary::ledger_port::{
    AccountKey, Amount, AssetRef, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid,
    WalletType,
};
use oxb_mod_binary::{ASSET_CODE, BinaryLedger, POOL_ACCOUNT, Payout, StakeEntry};
use oxb_mod_ledger::{Ledger, LedgerModule};

/// The ledger as the binary module's [`BinaryLedger`].
pub struct BinaryLedgerAdapter {
    ledger: Arc<Ledger>,
    assets: super::LedgerAssets,
}

impl BinaryLedgerAdapter {
    /// Builds the ledger module only to reach its service: the constructor wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: LedgerModule::new(deps, Arc::new(super::LedgerAdmin::new(deps))).ledger(),
            assets: super::LedgerAssets::new(deps),
        }
    }
}

#[async_trait]
impl BinaryLedger for BinaryLedgerAdapter {
    async fn asset(&self, _conn: Conn<'_>) -> Result<AssetRef, AppError> {
        self.assets
            .enabled(ASSET_CODE)
            .await?
            .ok_or_else(|| AppError::internal("the binary quote asset is not in the registry"))
    }

    async fn post_stake(&self, tx: &mut Tx<'_>, entry: &StakeEntry) -> Result<(), AppError> {
        let key = |owner| AccountKey {
            owner,
            asset_id: entry.asset_id,
            book: entry.book,
            wallet_type: WalletType::Binary,
            sub_balance: SubBalance::Available,
        };
        let member = self
            .ledger
            .account(tx, &key(Owner::Member(entry.member_id)))
            .await?;
        let pool = self
            .ledger
            .account(tx, &key(Owner::System(POOL_ACCOUNT.to_owned())))
            .await?;
        let amount = Amount::from_minor(entry.amount);
        self.ledger
            .post(
                tx,
                &NewEntry {
                    idempotency_key: entry.idempotency_key.clone(),
                    kind: EntryKind::BinaryStake,
                    reference: Some(entry.reference.clone()),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: member,
                            side: Side::Debit,
                            amount,
                        },
                        NewPosting {
                            account_id: pool,
                            side: Side::Credit,
                            amount,
                        },
                    ],
                },
            )
            .await?;
        Ok(())
    }

    async fn asset_id(&self, _conn: Conn<'_>, code: &str) -> Result<Option<Uuid>, AppError> {
        // Settlement of staked orders ignores `enabled` (BIN-13, BIN-14).
        Ok(self.assets.any(code).await?.map(|(a, _)| a.id))
    }

    async fn post_payout(&self, tx: &mut Tx<'_>, payout: &Payout) -> Result<(), AppError> {
        let key = |owner| AccountKey {
            owner,
            asset_id: payout.asset_id,
            book: payout.book,
            wallet_type: WalletType::Binary,
            sub_balance: SubBalance::Available,
        };
        let pool = self
            .ledger
            .account(tx, &key(Owner::System(POOL_ACCOUNT.to_owned())))
            .await?;
        let member = self
            .ledger
            .account(tx, &key(Owner::Member(payout.member_id)))
            .await?;
        self.ledger
            .post(
                tx,
                &NewEntry {
                    idempotency_key: payout.idempotency_key.clone(),
                    kind: EntryKind::BinaryPayout,
                    reference: Some(payout.reference.clone()),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: pool,
                            side: Side::Debit,
                            amount: payout.amount,
                        },
                        NewPosting {
                            account_id: member,
                            side: Side::Credit,
                            amount: payout.amount,
                        },
                    ],
                },
            )
            .await?;
        Ok(())
    }
}
