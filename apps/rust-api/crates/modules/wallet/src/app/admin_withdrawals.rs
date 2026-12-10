use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::WithdrawalStatus;
use oxb_kernel_core::paging::{self, Page, PageInput};

use super::UseCases;
use super::my_withdrawals::IdCursor;
use crate::domain::Withdrawal;

/// What `adminListWithdrawals` takes.
#[derive(Debug, Clone, Default)]
pub struct AdminWithdrawalsInput {
    pub status: Option<WithdrawalStatus>,
    pub page: PageInput,
}

impl UseCases {
    /// The staff queue (XAD-30): withdrawals of a status (all when none), oldest first.
    pub async fn admin_withdrawals(
        &self,
        input: &AdminWithdrawalsInput,
    ) -> Result<Page<Withdrawal>, AppError> {
        let after = input
            .page
            .after()
            .map(paging::decode::<IdCursor>)
            .transpose()?
            .map(|c| c.id);
        let limit = i64::try_from(input.page.fetch_limit()).unwrap_or(i64::MAX);
        let rows = self
            .repo
            .withdrawals(self.db.conn(), input.status, after, limit)
            .await?;
        paging::build(rows, &input.page, |w| IdCursor { id: w.id })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: adminListWithdrawals filters by status, oldest first"]
    fn admin_withdrawals_rules() {}
}
