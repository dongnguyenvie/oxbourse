//! `setMarketingEmailOptIn` (MKT-3): a no-op when the state already matches, so repeated
//! unsubscribes add no history. Unsubscribe and the provider events share it.

use oxb_kernel_core::enums::MarketingConsentSource;
use oxb_kernel_core::{AppError, ids};

use super::UseCases;
use super::get_consent::{Consent, ConsentEvent, ConsentState};

/// The client of a request, for the consent history.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub ip: String,
    pub user_agent: String,
}

impl UseCases {
    /// Sets the consent and returns the state after.
    pub async fn set_marketing_consent(
        &self,
        user_id: &str,
        opt_in: bool,
        source: MarketingConsentSource,
        meta: &Meta,
    ) -> Result<ConsentState, AppError> {
        let cur = self.consents.consent(self.db.conn(), user_id).await?;
        let unchanged = match &cur {
            Some(c) => c.opt_in == opt_in,
            None => !opt_in,
        };
        if unchanged {
            return self.marketing_consent(user_id).await;
        }
        let now = self.clock.now();
        let event = ConsentEvent {
            id: ids::new_string(),
            user_id: user_id.to_owned(),
            opt_in,
            source: source.as_str().to_owned(),
            ip: (!meta.ip.is_empty()).then(|| meta.ip.clone()),
            user_agent: (!meta.user_agent.is_empty()).then(|| meta.user_agent.clone()),
            created_at: now,
        };
        let consent = Consent {
            user_id: user_id.to_owned(),
            opt_in,
            source: source.as_str().to_owned(),
            changed_at: now,
        };
        let mut tx = self.db.begin().await?;
        self.consents
            .save_consent(tx.conn(), &consent, &event)
            .await?;
        tx.commit().await?;
        self.marketing_consent(user_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use oxb_kernel_testkit::{fetch_i64, fetch_string};

    async fn events(h: &Harness, uid: &str) -> i64 {
        fetch_i64(
            &h.db,
            "SELECT count(*) FROM marketing_consent_events WHERE user_id = $1::uuid",
            &[uid.into()],
        )
        .await
    }

    #[tokio::test]
    async fn set_marketing_consent_repo() {
        let Some(h) = Harness::with_db() else { return };
        let uid = ids::new_string();
        let none = Meta::default();

        // a first opt-out is a no-op: no row, no event
        let c = h
            .cases
            .set_marketing_consent(&uid, false, MarketingConsentSource::Settings, &none)
            .await
            .unwrap();
        assert!(!c.opt_in && c.changed_at.is_none());
        assert_eq!(events(&h, &uid).await, 0);

        // opt-in writes the row and one event; ip and user agent are NULL when unset
        let c = h
            .cases
            .set_marketing_consent(&uid, true, MarketingConsentSource::Settings, &none)
            .await
            .unwrap();
        assert!(c.opt_in);
        assert_eq!(events(&h, &uid).await, 1);
        let ip_null = fetch_i64(
            &h.db,
            "SELECT count(*) FROM marketing_consent_events \
             WHERE user_id = $1::uuid AND ip IS NULL AND user_agent IS NULL",
            &[uid.as_str().into()],
        )
        .await;
        assert_eq!(ip_null, 1);

        // the same state again is a no-op, whatever the source or client
        let meta = Meta {
            ip: "203.0.113.9".into(),
            user_agent: "ua/1".into(),
        };
        h.set_now(h.now() + chrono::TimeDelta::minutes(5));
        let again = h
            .cases
            .set_marketing_consent(&uid, true, MarketingConsentSource::Onboarding, &meta)
            .await
            .unwrap();
        assert_eq!(again.changed_at, c.changed_at);
        assert_eq!(events(&h, &uid).await, 1);

        // a change stores the client's ip and user agent
        h.cases
            .set_marketing_consent(&uid, false, MarketingConsentSource::OneClick, &meta)
            .await
            .unwrap();
        assert_eq!(events(&h, &uid).await, 2);
        let ua = fetch_string(
            &h.db,
            "SELECT user_agent FROM marketing_consent_events \
             WHERE user_id = $1::uuid AND opt_in = false",
            &[uid.as_str().into()],
        )
        .await;
        assert_eq!(ua, "ua/1");
        let now = h.cases.marketing_consent(&uid).await.unwrap();
        assert_eq!(now.source, Some(MarketingConsentSource::OneClick));
    }
}
