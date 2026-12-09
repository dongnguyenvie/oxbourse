//! The DTOs the operations share.

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::MySubscription as Subscription;

/// The member's subscription.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MySubscription {
    plan: String,
    /// GRACE drives the update-your-payment-method banner (SUB-16)
    #[schema(required = true)]
    status: Option<String>,
    #[schema(required = true)]
    expires_at: Option<DateTime<Utc>>,
    will_renew: bool,
    #[schema(required = true)]
    store: Option<String>,
    /// The store's own subscription page; the app never cancels or changes a plan itself
    #[schema(required = true)]
    management_url: Option<String>,
    /// SUB-25: in a store free-trial period
    is_trial: bool,
    /// What granted the plan; null on the free plan
    #[schema(required = true)]
    source: Option<String>,
}

/// The answer of the operations that change or read the subscription.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionBody {
    subscription: MySubscription,
}

impl SubscriptionBody {
    pub fn of(s: Subscription) -> Self {
        Self {
            subscription: MySubscription {
                plan: s.plan,
                status: s.status,
                expires_at: s.expires_at,
                will_renew: s.will_renew,
                store: s.store,
                management_url: s.management_url,
                is_trial: s.is_trial,
                source: s.source,
            },
        }
    }
}

/// Pushes the length errors of a `minLength: 1` / `maxLength: max` string.
pub fn check_len(errs: &mut Vec<FieldError>, location: &str, v: &str, max: usize) {
    let n = v.chars().count();
    if n < 1 {
        errs.push(FieldError::new(location, "expected length >= 1"));
    } else if n > max {
        errs.push(FieldError::new(
            location,
            format!("expected length <= {max}"),
        ));
    }
}

/// The validation problem of `errs`, if any.
pub fn validated(errs: Vec<FieldError>) -> Result<(), AppError> {
    if errs.is_empty() {
        Ok(())
    } else {
        Err(AppError::validation(errs))
    }
}
