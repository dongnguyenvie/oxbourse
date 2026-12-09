//! Applies what a store reports to the member's transaction and entitlement (SUB-7, SUB-8, SUB-11).

use oxb_infra_storeverify::Subscription;
use oxb_kernel_core::enums::{
    EntitlementSource, StoreTransactionStatus, SubscriptionStore, SubscriptionTier,
};
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::{ConstraintKind, DbError, Tx};

use super::UseCases;
use crate::domain::{Entitlement, StoreTransaction, catalog, entitlement_of, errors};

/// A write that lost a race on the (store, original transaction) key, or another failure.
enum WriteError {
    Duplicate,
    Other(AppError),
}

impl From<DbError> for WriteError {
    fn from(e: DbError) -> Self {
        if e.constraint_kind() == Some(ConstraintKind::Unique) {
            Self::Duplicate
        } else {
            Self::Other(e.into())
        }
    }
}

impl From<AppError> for WriteError {
    fn from(e: AppError) -> Self {
        Self::Other(e)
    }
}

impl From<WriteError> for AppError {
    fn from(e: WriteError) -> Self {
        match e {
            // A second duplicate: the row exists, so the retry should have found it.
            WriteError::Duplicate => AppError::internal("subscriptions: duplicate transaction"),
            WriteError::Other(e) => e,
        }
    }
}

impl UseCases {
    /// Records `st` for the member in one transaction, then publishes the plan change. An unknown
    /// product is refused; a purchase bound to another member is a 409.
    pub(crate) async fn apply(
        &self,
        user_id: &str,
        store: SubscriptionStore,
        st: &Subscription,
    ) -> Result<(), AppError> {
        let product = catalog::product(&st.product_id).ok_or_else(errors::unknown_product)?;
        let before = self.ent.plan_from_database(self.db.conn(), user_id).await?;
        let mut tx = self.db.begin().await?;
        match self
            .apply_in(&mut tx, user_id, store, st, product.tier, before)
            .await
        {
            Ok(()) => Ok(tx.commit().await?),
            Err(e) => {
                let _ = tx.rollback().await;
                Err(e)
            }
        }
    }

    async fn apply_in(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        store: SubscriptionStore,
        st: &Subscription,
        plan: SubscriptionTier,
        before: SubscriptionTier,
    ) -> Result<(), AppError> {
        match self.write(tx, user_id, store, st, plan).await {
            Err(WriteError::Duplicate) => self.write(tx, user_id, store, st, plan).await?,
            r => r?,
        }
        self.ent
            .after_change(
                tx,
                user_id,
                before,
                Some(st.product_id.clone()),
                Some(store.as_str().to_string()),
            )
            .await
    }

    /// One attempt, in a savepoint so a lost race rolls back alone.
    async fn write(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        store: SubscriptionStore,
        st: &Subscription,
        plan: SubscriptionTier,
    ) -> Result<(), WriteError> {
        let mut sp = tx.nested().await?;
        match self.write_rows(&mut sp, user_id, store, st, plan).await {
            Ok(()) => Ok(sp.commit().await?),
            Err(e) => {
                let _ = sp.rollback().await;
                Err(e)
            }
        }
    }

    async fn write_rows(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        store: SubscriptionStore,
        st: &Subscription,
        plan: SubscriptionTier,
    ) -> Result<(), WriteError> {
        let now = self.clock.now();
        let end = match st.status {
            StoreTransactionStatus::Grace => st.grace_expires_at.unwrap_or(st.expires_at),
            StoreTransactionStatus::Revoked => st.revoked_at.unwrap_or(now),
            _ => st.expires_at,
        };
        let payload = match &st.payload {
            serde_json::Value::Null => serde_json::json!({}),
            v => v.clone(),
        };
        let existing = self
            .repo
            .transaction_by_original(tx.conn(), store.as_str(), &st.original_transaction_id)
            .await
            .map_err(AppError::from)?;
        if let Some(t) = &existing
            && t.user_id != user_id
        {
            return Err(errors::purchase_belongs_to_another_account().into());
        }
        let create = existing.is_none();
        let mut t = existing.unwrap_or_else(|| StoreTransaction {
            id: ids::new_string(),
            user_id: user_id.to_string(),
            store: store.as_str().to_string(),
            original_transaction_id: st.original_transaction_id.clone(),
            product_id: String::new(),
            transaction_id: String::new(),
            environment: String::new(),
            purchased_at: now,
            expires_at: now,
            auto_renew: false,
            status: String::new(),
            revoked_at: None,
            is_trial: false,
            offer_type: None,
            payload: serde_json::json!({}),
            created_at: now,
            updated_at: now,
        });
        t.product_id = st.product_id.clone();
        t.transaction_id = st.transaction_id.clone();
        t.environment = st.environment.as_str().to_string();
        t.purchased_at = st.purchased_at;
        t.expires_at = st.expires_at;
        t.auto_renew = st.auto_renew;
        t.status = st.status.as_str().to_string();
        t.revoked_at = st.revoked_at;
        t.is_trial = st.is_trial;
        t.offer_type = st.offer_type.map(|o| o.as_str().to_string());
        t.payload = payload;
        t.updated_at = now;
        if create {
            self.repo.create_transaction(tx.conn(), &t).await?;
        } else {
            self.repo
                .update_transaction(tx.conn(), &t)
                .await
                .map_err(AppError::from)?;
        }
        self.repo
            .upsert_store_entitlement(
                tx.conn(),
                &Entitlement {
                    id: ids::new_string(),
                    user_id: user_id.to_string(),
                    plan: plan.as_str().to_string(),
                    transaction_id: Some(t.id.clone()),
                    source: EntitlementSource::Store.as_str().to_string(),
                    starts_at: st.purchased_at,
                    expires_at: end,
                    status: entitlement_of(st.status).as_str().to_string(),
                    created_at: now,
                    updated_at: now,
                },
            )
            .await
            .map_err(AppError::from)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::{StoreTransactionStatus as S, SubscriptionStore as St};

    use crate::app::testing::*;

    #[tokio::test]
    async fn apply_rows() {
        let Some(h) = Harness::with_db() else { return };
        let (u, other) = (h.user(), h.user());
        // An unknown product is refused and nothing is written.
        let bad = h.subscription("o0", "bp_premium_3m", &u);
        let e = h.cases.apply(&u, St::AppStore, &bad).await.unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::UNKNOWN_PRODUCT));
        assert!(h.repo.state().txs.is_empty());
        // One transaction and one entitlement per purchase, created then updated.
        let mut st = h.subscription("o1", "bp_premium_1m", &u);
        h.cases.apply(&u, St::AppStore, &st).await.unwrap();
        let t = h.repo.tx_of("APP_STORE", "o1").unwrap();
        assert_eq!(
            (t.user_id.as_str(), t.status.as_str()),
            (u.as_str(), "ACTIVE")
        );
        assert_eq!(t.product_id, "bp_premium_1m");
        let ents = h.repo.ents_of(&u);
        assert_eq!(ents.len(), 1);
        assert_eq!(ents[0].plan, "PREMIUM");
        assert_eq!(ents[0].source, "STORE");
        assert_eq!(ents[0].transaction_id.as_deref(), Some(t.id.as_str()));
        assert_eq!(ents[0].expires_at, st.expires_at);
        st.expires_at += Duration::days(30);
        st.transaction_id = "o1-t2".into();
        h.cases.apply(&u, St::AppStore, &st).await.unwrap();
        assert_eq!(h.repo.state().txs.len(), 1);
        let t2 = h.repo.tx_of("APP_STORE", "o1").unwrap();
        assert_eq!(
            (t2.id.as_str(), t2.transaction_id.as_str()),
            (t.id.as_str(), "o1-t2")
        );
        let ents = h.repo.ents_of(&u);
        assert_eq!(ents.len(), 1);
        assert_eq!(ents[0].expires_at, st.expires_at);
        // Bound to another member: 409, nothing changes.
        let e = h.cases.apply(&other, St::AppStore, &st).await.unwrap_err();
        assert_eq!(
            (e.status(), e.code()),
            (409, codes::PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT)
        );
        assert!(h.repo.ents_of(&other).is_empty());
        // GRACE ends at grace_expires_at.
        let mut g = h.subscription("o2", "bp_premium_1m", &u);
        g.status = S::Grace;
        g.grace_expires_at = Some(h.now() + Duration::days(3));
        h.cases.apply(&u, St::AppStore, &g).await.unwrap();
        let e = h.repo.tx_of("APP_STORE", "o2").unwrap();
        let ent = h
            .repo
            .ents_of(&u)
            .into_iter()
            .find(|x| x.transaction_id.as_deref() == Some(e.id.as_str()))
            .unwrap();
        assert_eq!(
            (ent.status.as_str(), ent.expires_at),
            ("GRACE", h.now() + Duration::days(3))
        );
        // REVOKED ends at revoked_at, or now without one.
        let at = h.now() - Duration::hours(2);
        for (original, revoked_at, end) in [("o3", Some(at), at), ("o4", None, h.now())] {
            let mut r = h.subscription(original, "bp_premium_1m", &u);
            r.status = S::Revoked;
            r.revoked_at = revoked_at;
            h.cases.apply(&u, St::AppStore, &r).await.unwrap();
            let t = h.repo.tx_of("APP_STORE", original).unwrap();
            assert_eq!(t.status, "REVOKED");
            let ent = h
                .repo
                .ents_of(&u)
                .into_iter()
                .find(|x| x.transaction_id.as_deref() == Some(t.id.as_str()))
                .unwrap();
            assert_eq!((ent.status.as_str(), ent.expires_at), ("REVOKED", end));
        }
        // The first purchase made the member PREMIUM: one `subscriptions.started`.
        assert_eq!(h.events.topics(), ["subscriptions.started"]);
    }

    #[tokio::test]
    async fn apply_duplicate_retry() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        let st = h.subscription("o1", "bp_premium_1m", &u);
        // A concurrent verify created the same (store, original) first: the retry updates it.
        let winner = h.seed(&u, "APP_STORE", "o1", "ACTIVE", st.expires_at);
        h.repo.state().txs.clear();
        h.repo.state().ents.clear();
        h.repo.state().race = Some(winner.clone());
        h.cases.apply(&u, St::AppStore, &st).await.unwrap();
        assert_eq!(h.repo.state().txs.len(), 1);
        assert_eq!(h.repo.tx_of("APP_STORE", "o1").unwrap().id, winner.id);
        assert_eq!(h.repo.ents_of(&u).len(), 1);
    }
}
