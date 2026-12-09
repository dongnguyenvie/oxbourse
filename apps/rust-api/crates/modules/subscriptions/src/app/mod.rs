//! The use cases of the subscriptions module, one per file. [`UseCases`] holds what they share; the
//! traits they need are declared in [`ports`], so a use case never sees sqlx.

mod app_store;
mod apply;
mod entitlements;
mod expiry_sweep_job;
mod google_play;
mod my_subscription;
mod on_user_purged;
mod ports;
mod provider;
mod reconcile_job;
mod restore_purchases;
mod store_notifications;
mod subscription_products;
#[cfg(test)]
pub(crate) mod testing;

pub use entitlements::Entitlements;
pub use google_play::PlayPush;
pub use my_subscription::MySubscription;
pub use ports::{Accounts, PlanCount, PlanRow, Repository, RevenueRow};
pub use provider::{MetricRow, SubscriptionsProvider};
pub use subscription_products::SubscriptionProduct;

use std::sync::Arc;

use oxb_infra_storeverify::{StoreError, Stores};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::Db;
use oxb_kernel_http::{GuardState, Guards};

use crate::domain::errors;

/// The providers the module consumes.
#[derive(Clone)]
pub struct Consumers {
    pub accounts: Arc<dyn Accounts>,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    pub(crate) db: Db,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) repo: Arc<dyn Repository>,
    pub(crate) stores: Stores,
    pub(crate) ent: Arc<Entitlements>,
    pub(crate) consumers: Consumers,
    guards: Arc<Guards>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        repo: Arc<dyn Repository>,
        stores: Stores,
        ent: Arc<Entitlements>,
        consumers: Consumers,
        guards: Arc<Guards>,
    ) -> Self {
        Self {
            db,
            clock,
            repo,
            stores,
            ent,
            consumers,
            guards,
        }
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}

/// A store failure as the API answers it.
pub(crate) fn store_err(e: StoreError) -> AppError {
    match e {
        StoreError::Invalid => errors::invalid_purchase(),
        StoreError::Unavailable => errors::store_unavailable().wrap(e),
    }
}
