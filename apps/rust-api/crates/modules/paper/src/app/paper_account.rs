//! `paperAccount` (PAP-1): the member's paper USDT by wallet, the faucet amount and when the next
//! claim is allowed. The view the other two operations return too.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_mod_ledger_port::{Amount, AssetRef, MemberBalance, SubBalance, Uuid, WalletType};

use super::UseCases;
use crate::domain;

/// One wallet of the paper book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaperWallet {
    pub wallet: WalletType,
    pub available: Amount,
    pub locked: Amount,
}

/// What `paperAccount` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaperAccount {
    pub asset: String,
    pub scale: i16,
    pub faucet_amount: Amount,
    pub wallets: Vec<PaperWallet>,
    pub next_claim_at: Option<DateTime<Utc>>,
}

/// The wallets of `balances`, one per wallet type, in a fixed order.
pub(super) fn wallets(balances: &[MemberBalance]) -> Vec<PaperWallet> {
    [
        WalletType::Funding,
        WalletType::Spot,
        WalletType::Futures,
        WalletType::Binary,
    ]
    .into_iter()
    .filter_map(|wallet| {
        let of = |sub| {
            balances
                .iter()
                .find(|b| b.wallet_type == wallet && b.sub_balance == sub)
                .map(|b| b.balance)
        };
        let (available, locked) = (of(SubBalance::Available), of(SubBalance::Locked));
        (available.is_some() || locked.is_some() || wallet == domain::FAUCET_WALLET).then(|| {
            PaperWallet {
                wallet,
                available: available.unwrap_or(Amount::ZERO),
                locked: locked.unwrap_or(Amount::ZERO),
            }
        })
    })
    .collect()
}

impl UseCases {
    /// The paper account of `member_id`.
    ///
    /// # Errors
    /// A database or ledger error.
    pub async fn paper_account(&self, member_id: Uuid) -> Result<PaperAccount, AppError> {
        let conn = self.db.conn();
        let asset = self.ledger.asset(conn).await?;
        let balances = self
            .ledger
            .balances(self.db.conn(), member_id, asset.id, false)
            .await?;
        let row = self.repo.find(self.db.conn(), member_id).await?;
        self.view(&asset, &balances, row.and_then(|r| r.last_claimed_at))
    }

    /// The view of balances read inside a use case.
    pub(super) fn view(
        &self,
        asset: &AssetRef,
        balances: &[MemberBalance],
        last_claimed_at: Option<DateTime<Utc>>,
    ) -> Result<PaperAccount, AppError> {
        Ok(PaperAccount {
            asset: asset.code.clone(),
            scale: asset.scale,
            faucet_amount: Amount::from_minor(domain::faucet_minor(asset.scale)?),
            wallets: wallets(balances),
            next_claim_at: domain::next_claim_at(last_claimed_at, self.clock.now()),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: paperAccount rules (wallet order, next claim)"]
    fn paper_account_rules() {}
}
