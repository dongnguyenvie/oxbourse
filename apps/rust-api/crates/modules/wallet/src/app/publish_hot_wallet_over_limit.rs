use oxb_infra_events::PublisherExt;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_wallet_port::{HOT_WALLET_OVER_LIMIT, HotWalletOverLimit};

use super::UseCases;

impl UseCases {
    /// Publishes `hotWalletOverLimit` into the outbox on the caller's transaction: it commits or rolls back with
    /// the change that caused it (ENG-589).
    pub async fn publish_hot_wallet_over_limit(
        &self,
        tx: &mut Tx<'_>,
        event: &HotWalletOverLimit,
    ) -> Result<(), AppError> {
        self.events
            .publish_json(tx, HOT_WALLET_OVER_LIMIT, event)
            .await
            .map_err(AppError::internal)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: integration: publish_hot_wallet_over_limit writes one outbox row that rolls back with the transaction"]
    fn publish_hot_wallet_over_limit_outbox() {}
}
