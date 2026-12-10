//! `oxb_mod_apikeys`: members' API keys and the check of signed requests (trading-api.md XAP-3,
//! XAP-4, XAP-6, XAP-7): the key operations under tag `apikeys`, the secret stored only encrypted
//! under `APP_ENCRYPTION_KEY`, the HMAC-SHA256 check with `recvWindow` and replay refusal, and the
//! per-member and per-IP rate limits on the shared limiter.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! A consumer of signed requests (the compat API, XAP-30) builds a [`SignedRequests`] from `Deps`
//! in an `oxb_app` adapter and reaches it through the trait it declares in its own crate, with the
//! types of `oxb_mod_apikeys_port` (ENG-581, ENG-583).
//!
//! `ApikeysModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_infra_events::{Delivery, listen};
use oxb_kernel_core::AppError;
use oxb_kernel_http::{MemberPrincipal, OrderLimiter, guard::ValidateFuture};
use oxb_kernel_platform::{Deps, EventRouter, JobRegistry, Module, ModuleRouter, QueueError};
use oxb_mod_apikeys_port::{ApiPrincipal, KeyRequest, RateClass, SignedRequest};
use oxb_mod_users_port::{DELETED, Deleted, PURGED, Purged};

use crate::app::verify::RateLimits;
use crate::app::{Members, UseCases};

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "apikeys";

fn cases(deps: &Deps, members: Arc<dyn Members>) -> UseCases {
    UseCases::new(
        deps.db.clone(),
        deps.clock.clone(),
        deps.cipher.clone(),
        deps.cache.clone(),
        deps.ratelimit.clone(),
        deps.guards.clone(),
        members,
    )
    .with_rate_limits(RateLimits {
        order: deps.config.limits.api_rate_order_limit,
        other: deps.config.limits.api_rate_other_limit,
    })
}

/// The apikeys module, built once at boot by `oxb_app::modules::apikeys`.
pub struct ApikeysModule {
    cases: Arc<UseCases>,
}

impl ApikeysModule {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps, members: Arc<dyn Members>) -> Self {
        Self {
            cases: Arc::new(cases(deps, members)),
        }
    }
}

impl Module for ApikeysModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }

    /// `users.deleted` revokes the member's keys, `users.purged` deletes them (ENG-129).
    fn jobs(&self, jobs: &mut JobRegistry, outbox: &dyn EventRouter) -> Result<(), QueueError> {
        let cases = self.cases.clone();
        listen(
            jobs,
            outbox,
            NAME,
            DELETED,
            move |e: Deleted, _: Delivery| {
                let cases = cases.clone();
                async move { cases.on_user_deleted(&e.user_id).await }
            },
        )?;
        let cases = self.cases.clone();
        listen(jobs, outbox, NAME, PURGED, move |e: Purged, _: Delivery| {
            let cases = cases.clone();
            async move { cases.on_user_purged(&e.user_id).await }
        })?;
        Ok(())
    }
}

/// The check of signed requests (XAP-4, XAP-7), for the adapters of `oxb_app`: stateless over the
/// shared components, so an adapter builds its own from `Deps`.
pub struct SignedRequests {
    cases: UseCases,
}

impl SignedRequests {
    /// Wires the check on the shared components (no query, no dial).
    pub fn new(deps: &Deps, members: Arc<dyn Members>) -> Self {
        Self {
            cases: cases(deps, members),
        }
    }

    /// Verifies `req` and counts it against the rate limits; the principal it acts for.
    ///
    /// # Errors
    /// The refusals of XAP-7 (`API_KEY_INVALID`, `IP_NOT_ALLOWED`, `BAD_REQUEST`,
    /// `TIMESTAMP_OUT_OF_WINDOW`, `SIGNATURE_INVALID`, `SIGNATURE_REPLAY`, `RATE_LIMITED`,
    /// `SCOPE_REQUIRED`), `CONSENT_REQUIRED` (ACC-27), or a server error.
    pub async fn verify(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError> {
        self.cases.verify_signed(req).await
    }

    /// Authenticates a request by its API key header alone, with no signature (XAP-35), and
    /// counts it against the rate limits; the principal it acts for.
    ///
    /// # Errors
    /// `API_KEY_INVALID`, `IP_NOT_ALLOWED`, `RATE_LIMITED`, `SCOPE_REQUIRED`, `CONSENT_REQUIRED`,
    /// or a server error.
    pub async fn verify_key(&self, req: &KeyRequest) -> Result<ApiPrincipal, AppError> {
        self.cases.verify_key(req).await
    }

    /// Counts one request of `class` for a member authenticated some other way (a bearer session
    /// on an order operation, XAP-4) against the member's and the IP's limits, the same counters
    /// the signed requests use.
    ///
    /// # Errors
    /// `RATE_LIMITED` with `Retry-After`, or a server error.
    pub async fn limit(
        &self,
        member_id: uuid::Uuid,
        client_ip: &str,
        class: RateClass,
    ) -> Result<(), AppError> {
        self.cases.limit(member_id, client_ip, class).await
    }
}

/// The order class of a bearer session on the order operations that take
/// [`oxb_kernel_http::OrderMemberAuth`] (XAP-4).
impl OrderLimiter for SignedRequests {
    fn count_order<'a>(
        &'a self,
        member: &'a MemberPrincipal,
        client_ip: &'a str,
    ) -> ValidateFuture<'a, ()> {
        Box::pin(async move {
            let id = member
                .user_id
                .parse()
                .map_err(|_| AppError::internal("member id is not a uuid"))?;
            self.limit(id, client_ip, RateClass::Order).await
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: router exposes the operations of the module under tag apikeys"]
    fn router_operations() {}
}
