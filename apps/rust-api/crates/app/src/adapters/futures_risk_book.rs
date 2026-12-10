//! `oxb_mod_futures` reads the insurance fund from the ledger (XAD-32, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_futures::app::{Book, FundAsset, FundFlow};
use oxb_mod_ledger::Accounts;
use oxb_mod_ledger_port::{
    AccountKey, AccountReader, Book as LedgerBook, FlowFilter, Owner, SubBalance, WalletType,
};
use uuid::Uuid;

/// The ledger's `insurance:<ASSET>` account of the futures wallet, read-only (RSK-21).
pub struct FuturesBook {
    ledger: Arc<dyn AccountReader>,
}

impl FuturesBook {
    /// Wires the ledger reader: no query.
    pub fn new(deps: &Deps) -> Self {
        Self {
            ledger: Arc::new(Accounts::new(deps.db.clone())),
        }
    }
}

fn fund_account(asset: &FundAsset) -> AccountKey {
    AccountKey {
        owner: Owner::System(format!("insurance:{}", asset.code)),
        asset_id: asset.id,
        book: LedgerBook::Real,
        wallet_type: WalletType::Futures,
        sub_balance: SubBalance::Available,
    }
}

#[async_trait]
impl Book for FuturesBook {
    async fn fund_balance(&self, asset: &FundAsset) -> Result<i128, AppError> {
        self.ledger.balance(&fund_account(asset)).await
    }

    async fn fund_entries(
        &self,
        asset: &FundAsset,
        liquidations: bool,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Result<Vec<FundFlow>, AppError> {
        let filter = if liquidations {
            FlowFilter::Liquidations
        } else {
            FlowFilter::Account
        };
        let flows = self
            .ledger
            .flows(&fund_account(asset), filter, after, limit)
            .await?;
        Ok(flows
            .into_iter()
            .map(|f| FundFlow {
                entry_id: f.entry_id,
                created_at: f.created_at,
                kind: f.kind,
                reference: f.reference,
                fund_delta: f.delta,
                volume: f.volume,
            })
            .collect())
    }
}
