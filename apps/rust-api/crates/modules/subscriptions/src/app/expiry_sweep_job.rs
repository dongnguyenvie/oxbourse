//! `subscriptions.expiry-sweep` (SUB-15): every 15 minutes the current entitlements past their end
//! are refreshed from the store, or expired when the store cannot be asked.

use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::SubscriptionStore;

use super::{UseCases, store_err};
use crate::domain::constants::SWEEP_BATCH;
use crate::domain::{StoreTransaction, environment};

/// The outcome of a refresh: applied, a pending Play purchase (nothing to do), or a failure.
pub(crate) enum Refresh {
    Done,
    Pending,
}

impl UseCases {
    /// The job handler.
    pub async fn run_expiry_sweep(&self) -> JobResult {
        self.sweep_expired()
            .await
            .map(|_| ())
            .map_err(|e| JobError::Retry(e.to_string()))
    }

    /// Handles one batch; returns how many entitlements were due.
    pub async fn sweep_expired(&self) -> Result<usize, AppError> {
        let due = self
            .repo
            .due_entitlements(self.db.conn(), self.clock.now(), SWEEP_BATCH)
            .await?;
        for e in &due {
            let Some(tid) = &e.transaction_id else {
                continue;
            };
            if let Err(err) = self.expire(&e.user_id, tid).await {
                tracing::warn!(entitlement = %e.id, err = %err, "subscriptions: expiry failed");
            }
        }
        Ok(due.len())
    }

    async fn expire(&self, user_id: &str, transaction_id: &str) -> Result<(), AppError> {
        let Some(t) = self
            .repo
            .transaction_by_id(self.db.conn(), transaction_id)
            .await?
        else {
            return Ok(());
        };
        match self.refresh(&t).await {
            Ok(_) => return Ok(()),
            Err(err) => tracing::warn!(
                transaction = %t.original_transaction_id,
                err = %err,
                "subscriptions: refresh failed"
            ),
        }
        // The entitlement is already past its end, so the plan now is FREE; the plan before is the
        // one the member had an instant before the transaction ended.
        let before = self
            .ent
            .plan_as_of(
                self.db.conn(),
                user_id,
                t.expires_at - chrono::Duration::seconds(1),
            )
            .await?;
        let mut tx = self.db.begin().await?;
        let r = async {
            self.repo
                .expire_transaction(tx.conn(), &t.id, self.clock.now())
                .await?;
            self.ent
                .after_change(
                    &mut tx,
                    user_id,
                    before,
                    Some(t.product_id.clone()),
                    Some(t.store.clone()),
                )
                .await
        }
        .await;
        match r {
            Ok(()) => Ok(tx.commit().await?),
            Err(e) => {
                let _ = tx.rollback().await;
                Err(e)
            }
        }
    }

    /// Asks the store for the transaction's state now and applies it.
    pub(crate) async fn refresh(&self, t: &StoreTransaction) -> Result<Refresh, AppError> {
        if t.store == SubscriptionStore::PlayStore.as_str() {
            let st = self
                .stores
                .google_play
                .subscription(&t.original_transaction_id)
                .await
                .map_err(store_err)?;
            if st.pending {
                return Ok(Refresh::Pending);
            }
            self.sync_play(&t.user_id, &st).await?;
            return Ok(Refresh::Done);
        }
        let st = self
            .stores
            .app_store
            .lookup(&t.original_transaction_id, environment(&t.environment))
            .await
            .map_err(store_err)?;
        self.apply(&t.user_id, SubscriptionStore::AppStore, &st)
            .await?;
        Ok(Refresh::Done)
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use crate::app::testing::*;

    fn due(h: &Harness) -> chrono::DateTime<chrono::Utc> {
        h.now() - Duration::minutes(10)
    }

    #[tokio::test]
    async fn expiry_sweep() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        // Nothing due: nothing to do; entitlements still running are not due.
        h.seed(
            &u,
            "APP_STORE",
            "live",
            "ACTIVE",
            h.now() + Duration::days(1),
        );
        assert_eq!(h.cases.sweep_expired().await.unwrap(), 0);
        // Due and the store knows a renewal: refreshed.
        h.seed(&u, "APP_STORE", "o1", "ACTIVE", due(&h));
        h.app
            .set_subscription(h.subscription("o1", "bp_premium_1m", &u));
        // Due and the store cannot be asked: expired.
        let v = h.user();
        h.seed(&v, "PLAY_STORE", "t-down", "ACTIVE", due(&h));
        h.play.set_unavailable(true);
        // A Play purchase still pending is left alone.
        let w = h.user();
        h.seed(&w, "PLAY_STORE", "t-pending", "ACTIVE", due(&h));
        h.play.set_unavailable(false);
        let mut p = h.subscription("t-pending", "bp_premium_1m", &w);
        p.pending = true;
        h.play_purchase(p);
        assert_eq!(h.cases.sweep_expired().await.unwrap(), 3);
        // The renewal moved the end 30 days out.
        assert_eq!(
            h.repo.tx_of("APP_STORE", "o1").unwrap().expires_at,
            h.now() + Duration::days(30)
        );
        // `t-down` was unknown to the (now available) fake Play: invalid is also a failed refresh.
        assert_eq!(
            h.repo.tx_of("PLAY_STORE", "t-down").unwrap().status,
            "EXPIRED"
        );
        assert!(h.repo.ents_of(&v).iter().all(|e| e.status == "EXPIRED"));
        // Pending: untouched.
        assert_eq!(
            h.repo.tx_of("PLAY_STORE", "t-pending").unwrap().status,
            "ACTIVE"
        );
        assert_eq!(h.repo.ents_of(&w)[0].status, "ACTIVE");
        // The job handler succeeds.
        assert!(h.cases.run_expiry_sweep().await.is_ok());
    }

    #[tokio::test]
    async fn expiry_sweep_unavailable_store_expires() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        h.seed(&u, "APP_STORE", "o1", "ACTIVE", due(&h));
        h.app.set_unavailable(true);
        h.cases.sweep_expired().await.unwrap();
        assert_eq!(h.repo.tx_of("APP_STORE", "o1").unwrap().status, "EXPIRED");
        assert_eq!(h.repo.ents_of(&u)[0].status, "EXPIRED");
    }

    #[tokio::test]
    async fn expiry_sweep_publishes_ended() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        h.seed(&u, "APP_STORE", "o1", "ACTIVE", due(&h));
        h.app.set_unavailable(true);
        h.cases.sweep_expired().await.unwrap();
        settle().await;
        assert_eq!(h.events.topics(), ["subscriptions.ended"]);
    }
}
