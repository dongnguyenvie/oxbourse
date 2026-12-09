//! The plan catalog (SUB-1..5): one paid tier, three periods. Product ids are the store product ids
//! (`bp_premium_<months>m`); prices come from the store.

use oxb_kernel_core::enums::{Entitlement, SubscriptionPeriod, SubscriptionTier};

/// One product of the paywall.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub id: String,
    pub tier: SubscriptionTier,
    pub period: SubscriptionPeriod,
}

/// The paywall products, shortest period first.
pub fn products() -> Vec<Product> {
    [
        SubscriptionPeriod::Month1,
        SubscriptionPeriod::Month6,
        SubscriptionPeriod::Month12,
    ]
    .into_iter()
    .map(|period| Product {
        id: format!("bp_premium_{}m", period.months()),
        tier: SubscriptionTier::Premium,
        period,
    })
    .collect()
}

/// The product with store id `id`.
pub fn product(id: &str) -> Option<Product> {
    products().into_iter().find(|p| p.id == id)
}

/// The rank of a tier: the best current entitlement wins.
pub fn rank(tier: &str) -> u8 {
    if tier == SubscriptionTier::Premium.as_str() {
        1
    } else {
        0
    }
}

/// The features of a tier.
pub fn features(tier: SubscriptionTier) -> &'static [Entitlement] {
    match tier {
        SubscriptionTier::Free => &[],
        SubscriptionTier::Premium => &[Entitlement::Premium],
    }
}

/// A stored tier; an unknown value reads as FREE.
pub fn tier(s: &str) -> SubscriptionTier {
    if s == SubscriptionTier::Premium.as_str() {
        SubscriptionTier::Premium
    } else {
        SubscriptionTier::Free
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_products() {
        let all = products();
        let ids: Vec<&str> = all.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["bp_premium_1m", "bp_premium_6m", "bp_premium_12m"]);
        assert!(all.iter().all(|p| p.tier == SubscriptionTier::Premium));
        let months: Vec<_> = all.iter().map(|p| p.period.months()).collect();
        assert_eq!(months, [1, 6, 12]);
        for id in ids {
            assert_eq!(product(id).map(|p| p.id), Some(id.to_owned()));
        }
        for unknown in ["", "bp_premium_3m", "BP_PREMIUM_1M", "bp_premium_1m "] {
            assert_eq!(product(unknown), None, "{unknown:?}");
        }
    }

    #[test]
    fn tiers_rank_and_features() {
        assert!(rank("PREMIUM") > rank("FREE"));
        assert_eq!(rank("anything"), 0);
        assert_eq!(tier("PREMIUM"), SubscriptionTier::Premium);
        assert_eq!(tier("bogus"), SubscriptionTier::Free);
        assert_eq!(features(SubscriptionTier::Free), &[] as &[Entitlement]);
        assert_eq!(features(SubscriptionTier::Premium), &[Entitlement::Premium]);
    }
}
