//! `subscriptionProducts` (SUB-5): the paywall catalog; prices come from the store.

use super::UseCases;
use crate::domain::catalog;

/// One product of the paywall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionProduct {
    pub product_id: String,
    pub plan: String,
    pub period_months: i64,
}

impl UseCases {
    /// `subscriptionProducts`.
    pub fn subscription_products(&self) -> Vec<SubscriptionProduct> {
        catalog::products()
            .into_iter()
            .map(|p| SubscriptionProduct {
                product_id: p.id,
                plan: p.tier.as_str().to_string(),
                period_months: i64::from(p.period.months()),
            })
            .collect()
    }
}
