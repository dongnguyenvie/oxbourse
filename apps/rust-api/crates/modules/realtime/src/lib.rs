//! `oxb_mod_realtime`: the member WebSocket `GET /v1/realtime` (the token offered as a subprotocol,
//! the member guard, the upgrade on `oxb_infra_realtime`), the catalog of the events the modules
//! push, and the listeners that close the sockets of a session that ended
//! (RB-6.1; ENG-36, ENG-37, ENG-590).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: constants and the session event, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: nothing stored; the hub keeps the sockets.
//! - [`http`]: the `realtime` operation, plus the router.
//!
//! `RealtimeModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_infra_events::listen;
use oxb_infra_queue::{JobRegistry, QueueError};
use oxb_kernel_platform::{Deps, EventRouter, Module, ModuleRouter};
use oxb_mod_auth_port::{SIGNED_OUT, SIGNED_OUT_EVERYWHERE};
use oxb_mod_realtime_port::{Event, Source};
use oxb_mod_users_port::DELETED;

use crate::app::{GuardsCheck, UseCases};
use crate::domain::{LANE, SessionEnded};

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "realtime";

/// What the realtime module consumes (ENG-583): the modules that push events, documented on
/// `GET /v1/realtime`.
pub struct Providers {
    /// The modules that push events (chats).
    pub sources: Vec<Arc<dyn Source>>,
}

/// The realtime module, built once at boot by `oxb_app::modules::realtime`.
pub struct RealtimeModule {
    cases: Arc<UseCases>,
    events: Vec<Event>,
}

impl RealtimeModule {
    /// Wires the use cases on the shared components and plugs the per-ping session check into the
    /// hub (the member guard on the socket's token).
    pub fn new(deps: &Deps, providers: Providers) -> Self {
        deps.hub
            .set_session_check(Arc::new(GuardsCheck(deps.guards.clone())));
        Self {
            cases: Arc::new(UseCases::new(
                deps.guards.clone(),
                deps.hub.clone(),
                deps.realtime_closer.clone(),
            )),
            events: app::catalog::catalog(&providers.sources),
        }
    }
}

impl Module for RealtimeModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone(), &self.events)
    }

    /// The listeners that close sockets (ENG-37); each event runs once per deployment (ENG-589).
    /// A single-device sign-out closes only that session's sockets; the per-ping check closes a
    /// revoked session even if an event is late.
    fn jobs(&self, jobs: &mut JobRegistry, outbox: &dyn EventRouter) -> Result<(), QueueError> {
        {
            let cases = self.cases.clone();
            listen(jobs, outbox, LANE, SIGNED_OUT, move |e: SessionEnded, d| {
                let cases = cases.clone();
                async move { cases.close_session(e, d).await }
            })?;
        }
        for topic in [SIGNED_OUT_EVERYWHERE, DELETED] {
            let cases = self.cases.clone();
            listen(jobs, outbox, LANE, topic, move |e: SessionEnded, d| {
                let cases = cases.clone();
                async move { cases.close_member(e, d).await }
            })?;
        }
        // gen:jobs
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    //! Test doubles: a closer that records what it was asked, a member validator that knows one
    //! token, and use cases wired on them (RB-6.2).

    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use oxb_infra_pubsub::memory::MemoryPubSub;
    use oxb_infra_realtime::{Closer, Hub, HubConfig, Result};
    use oxb_kernel_core::{AppError, codes};
    use oxb_kernel_http::{
        ConsentChecker, Guards, MemberPrincipal, MemberValidator, ValidateFuture,
    };

    use crate::app::UseCases;

    /// One recorded close: `(user, session or "", code, reason)`.
    pub type Closed = (String, String, u16, String);

    #[derive(Default)]
    pub struct RecordingCloser(pub Mutex<Vec<Closed>>);

    #[async_trait]
    impl Closer for RecordingCloser {
        async fn close_user(&self, user_id: &str, code: u16, reason: &str) -> Result<()> {
            self.0
                .lock()
                .unwrap()
                .push((user_id.into(), String::new(), code, reason.into()));
            Ok(())
        }
        async fn close_session(
            &self,
            user_id: &str,
            session_id: &str,
            code: u16,
            reason: &str,
        ) -> Result<()> {
            self.0
                .lock()
                .unwrap()
                .push((user_id.into(), session_id.into(), code, reason.into()));
            Ok(())
        }
    }

    /// Accepts the token `good` as member `u1` on session `s1`, and `stale` as member `u2`, who
    /// has not accepted the current consent; refuses every other.
    pub struct OneToken;

    impl MemberValidator for OneToken {
        fn validate_member_token<'a>(
            &'a self,
            token: &'a str,
        ) -> ValidateFuture<'a, MemberPrincipal> {
            Box::pin(async move {
                let user_id = match token {
                    "good" => "u1",
                    "stale" => "u2",
                    _ => return Err(crate::domain::errors::invalid_token()),
                };
                Ok(MemberPrincipal {
                    user_id: user_id.into(),
                    session_id: "s1".into(),
                    status: "ACTIVE".into(),
                })
            })
        }
    }

    impl ConsentChecker for OneToken {
        fn require_consent<'a>(&'a self, member: &'a MemberPrincipal) -> ValidateFuture<'a, ()> {
            Box::pin(async move {
                if member.user_id == "u2" {
                    Err(AppError::new(403, codes::CONSENT_REQUIRED, "consent"))
                } else {
                    Ok(())
                }
            })
        }
    }

    pub fn cases() -> (Arc<UseCases>, Arc<RecordingCloser>) {
        let guards = Arc::new(Guards::new());
        guards.bind_member(Arc::new(OneToken)).unwrap();
        guards.bind_consent(Arc::new(OneToken)).unwrap();
        let hub = Hub::new(
            Arc::new(MemoryPubSub::new(0)),
            HubConfig {
                max_sockets_per_member: 10,
                allowed_origins: vec![],
                ..HubConfig::default()
            },
        );
        let closer = Arc::new(RecordingCloser::default());
        (Arc::new(UseCases::new(guards, hub, closer.clone())), closer)
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, header};
    use oxb_infra_events::Delivery;
    use oxb_infra_realtime::close_code::SESSION_ENDED;
    use oxb_infra_realtime::upgrade::token_from_protocols;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use crate::domain::SessionEnded;
    use crate::testutil::cases;

    fn delivery() -> Delivery {
        Delivery {
            event_id: "e1".into(),
            topic: "auth.signedOut".into(),
            created_at: chrono::Utc::now(),
            attempt: 1,
        }
    }

    fn ended(user: &str, session: &str) -> SessionEnded {
        SessionEnded {
            user_id: user.into(),
            session_id: session.into(),
            ..Default::default()
        }
    }

    #[test]
    fn router_operations() {
        let (cases, _) = cases();
        let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
            .nest(
                "/v1",
                crate::http::router(cases, &crate::app::catalog::catalog(&[])),
            )
            .split_for_parts();
        let v: Value = serde_json::to_value(&doc).unwrap();
        let paths = v["paths"].as_object().unwrap();
        assert_eq!(paths.len(), 1, "one path: {paths:?}");
        let op = &paths["/v1/realtime"]["get"];
        assert_eq!(op["operationId"], "realtime");
        assert_eq!(op["tags"], json!(["realtime"]));
        // A bearer session, or no credentials at all: an anonymous public socket (MKD-26).
        assert_eq!(op["security"], json!([{ "memberBearer": [] }, {}]));
        let responses = op["responses"].as_object().unwrap();
        assert!(responses.contains_key("101"), "101 documented");
        assert!(responses.contains_key("401"), "401 documented");
        assert!(
            responses["101"]["content"]["application/json"]["schema"]["oneOf"].is_array(),
            "the 101 frame is a oneOf: {}",
            responses["101"]
        );
    }

    #[tokio::test]
    async fn listeners_close_sockets() {
        let (cases, closer) = cases();
        // auth.signedOut: only that session.
        cases
            .close_session(ended("u1", "s9"), delivery())
            .await
            .unwrap();
        // auth.signedOutEverywhere / users.deleted: the whole member, whatever the session id.
        cases
            .close_member(ended("u1", "s9"), delivery())
            .await
            .unwrap();
        // No member id: nothing to close.
        cases
            .close_session(ended("", "s9"), delivery())
            .await
            .unwrap();
        cases.close_member(ended("", ""), delivery()).await.unwrap();
        let got = closer.0.lock().unwrap().clone();
        assert_eq!(
            got,
            vec![
                (
                    "u1".to_owned(),
                    "s9".to_owned(),
                    SESSION_ENDED,
                    "session ended".to_owned()
                ),
                (
                    "u1".to_owned(),
                    String::new(),
                    SESSION_ENDED,
                    "session ended".to_owned()
                ),
            ]
        );
        assert_eq!(SESSION_ENDED, 4001);
    }

    #[tokio::test]
    async fn socket_token() {
        // The token travels as the `bearer.<token>` subprotocol, never alone.
        let mut h = axum::http::HeaderMap::new();
        h.insert(
            header::SEC_WEBSOCKET_PROTOCOL,
            "oxb.realtime.v1, bearer.abc.def".parse().unwrap(),
        );
        assert_eq!(token_from_protocols(&h).as_deref(), Some("abc.def"));
        let mut only = axum::http::HeaderMap::new();
        only.insert(
            header::SEC_WEBSOCKET_PROTOCOL,
            "oxb.realtime.v1".parse().unwrap(),
        );
        assert_eq!(token_from_protocols(&only), None);

        // A bad token is refused with 401 before any upgrade is attempted, never downgraded to an
        // anonymous socket (MKD-26).
        // No token at all reaches the anonymous path (XAP-20): without an upgrade request it
        // answers 400, not 401.
        let (cases, _) = cases();
        let app = crate::http::router(cases, &[]);
        let (router, _) = oxb_kernel_http::OpenApiRouter::new()
            .nest("/v1", app)
            .split_for_parts();
        for (protocol, status) in [
            (None, 400),
            (Some("oxb.realtime.v1, bearer.bad"), 401),
            // A member without the current consent is refused too (ACC-27).
            (Some("oxb.realtime.v1, bearer.stale"), 403),
            (Some("oxb.realtime.v1"), 400),
        ] {
            let mut req = Request::builder().uri("/v1/realtime");
            if let Some(p) = protocol {
                req = req.header(header::SEC_WEBSOCKET_PROTOCOL, p);
            }
            let resp = router
                .clone()
                .oneshot(req.body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(resp.status().as_u16(), status, "{protocol:?}");
        }
        // The good token passes the guard: the request then fails as a non-upgrade (not 401).
        let resp = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/realtime")
                    .header(
                        header::SEC_WEBSOCKET_PROTOCOL,
                        "oxb.realtime.v1, bearer.good",
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(resp.status().as_u16(), 401);
    }
}
