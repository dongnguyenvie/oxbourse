//! `marketingEmailConsent` (MKT-1): the member's current consent, plus the consent tables' storage
//! contract and entities.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::MarketingConsentSource;
use oxb_kernel_db::{Conn, DbError};

use super::UseCases;

/// The current marketing email consent of a member (table `marketing_consents`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consent {
    pub user_id: String,
    pub opt_in: bool,
    pub source: String,
    pub changed_at: DateTime<Utc>,
}

/// One change of consent (table `marketing_consent_events`), append only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentEvent {
    pub id: String,
    pub user_id: String,
    pub opt_in: bool,
    pub source: String,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// An address that must not get marketing mail, keyed by the hash of the address (table
/// `email_suppressions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suppression {
    pub email_hash: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

/// The tables `marketing_consents`, `marketing_consent_events` and `email_suppressions`, plus the
/// delivery reads of the provider events.
#[async_trait]
pub trait ConsentRepository: Send + Sync {
    /// The current consent, or `None` when the member never chose.
    async fn consent(&self, conn: Conn<'_>, user_id: &str) -> Result<Option<Consent>, DbError>;

    /// Upserts the current state and appends the event (the caller opens the transaction).
    async fn save_consent(
        &self,
        conn: Conn<'_>,
        c: &Consent,
        e: &ConsentEvent,
    ) -> Result<(), DbError>;

    /// Records a suppressed address; an existing row stays.
    async fn add_suppression(&self, conn: Conn<'_>, s: &Suppression) -> Result<(), DbError>;

    /// Sets `opened_at` on the delivery with this provider message id.
    async fn mark_opened(
        &self,
        conn: Conn<'_>,
        message_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// The member of the delivery with this provider message id.
    async fn delivery_user_id(
        &self,
        conn: Conn<'_>,
        message_id: &str,
    ) -> Result<Option<String>, DbError>;

    /// Drops consent, its history and the deliveries of a purged member (MKT-6).
    async fn delete_user_marketing(&self, conn: Conn<'_>, user_id: &str) -> Result<(), DbError>;
}

/// The consent a member sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentState {
    pub opt_in: bool,
    pub changed_at: Option<DateTime<Utc>>,
    pub source: Option<MarketingConsentSource>,
}

/// The source column back to its enum; an unknown value reads as no source.
fn parse_source(s: &str) -> Option<MarketingConsentSource> {
    MarketingConsentSource::ALL
        .iter()
        .copied()
        .find(|v| v.as_str() == s)
}

impl UseCases {
    /// Opted out with no time until the member chose.
    pub async fn marketing_consent(&self, user_id: &str) -> Result<ConsentState, AppError> {
        let c = self.consents.consent(self.db.conn(), user_id).await?;
        Ok(c.map_or(
            ConsentState {
                opt_in: false,
                changed_at: None,
                source: None,
            },
            |c| ConsentState {
                opt_in: c.opt_in,
                changed_at: Some(c.changed_at),
                source: parse_source(&c.source),
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use oxb_kernel_core::enums::MarketingConsentSource;
    use oxb_kernel_core::ids;

    #[tokio::test]
    async fn marketing_consent_default() {
        let Some(h) = Harness::with_db() else { return };
        let uid = ids::new_string();
        // before a choice: opted out, no time, no source
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert_eq!(
            c,
            ConsentState {
                opt_in: false,
                changed_at: None,
                source: None
            }
        );
        // then the stored row
        h.cases
            .set_marketing_consent(
                &uid,
                true,
                MarketingConsentSource::Onboarding,
                &Default::default(),
            )
            .await
            .unwrap();
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert!(c.opt_in);
        assert_eq!(c.source, Some(MarketingConsentSource::Onboarding));
        assert_eq!(c.changed_at, Some(h.now()));
    }
}
