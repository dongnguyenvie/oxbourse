//! Who calls an order operation, and the order-class rate limit (trading-api.md XAP-4, XAP-7): a
//! request carrying `X-OXB-APIKEY` is a native signed request (`X-OXB-TIMESTAMP`,
//! `X-OXB-RECV-WINDOW`, `X-OXB-SIGNATURE` over `timestamp + METHOD + path?query + body`) needing
//! the `TRADE` scope; any other request is a member bearer session, which must hold the current
//! consent (accounts.md ACC-27, ACC-92). Both are counted per member and per IP in the order class,
//! the signed ones when verified, the bearer ones here.

use axum::body::{Body, to_bytes};
use axum::extract::{FromRequest, OriginalUri, Request};
use axum::http::request::Parts;
use axum::http::{HeaderMap, header::AUTHORIZATION};
use oxb_kernel_core::signing::native_payload;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_http::{GuardState, Guards, HttpError, Json, RequestContext};
use oxb_mod_apikeys_port::{
    ApiKeyScope, HEADER_API_KEY, HEADER_RECV_WINDOW, HEADER_SIGNATURE, HEADER_TIMESTAMP, RateClass,
    SignedRequest,
};
use serde::de::DeserializeOwned;
use std::sync::Arc;
use uuid::Uuid;

use crate::app::{Signer, UseCases};

/// The largest order request body.
const BODY_MAX: usize = 64 * 1024;

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

fn bad_request(message: &str) -> AppError {
    AppError::new(400, codes::BAD_REQUEST, message)
}

/// Authenticates an order request and counts it in the order class; the member it acts for.
pub(super) async fn caller(
    guards: &Guards,
    signer: Option<&Arc<dyn Signer>>,
    parts: &Parts,
    body: &[u8],
) -> Result<Uuid, AppError> {
    let ip = parts
        .extensions
        .get::<RequestContext>()
        .map(|c| c.client.ip.clone())
        .unwrap_or_default();
    if let Some(api_key) = header(&parts.headers, HEADER_API_KEY) {
        let signer = signer.ok_or_else(|| {
            AppError::new(
                401,
                codes::API_KEY_INVALID,
                "signed requests are not served",
            )
        })?;
        let timestamp = header(&parts.headers, HEADER_TIMESTAMP)
            .ok_or_else(|| bad_request("X-OXB-TIMESTAMP is required"))?
            .parse::<i64>()
            .map_err(|_| bad_request("X-OXB-TIMESTAMP must be milliseconds since the epoch"))?;
        let recv_window = header(&parts.headers, HEADER_RECV_WINDOW)
            .map(|v| {
                v.parse::<i64>()
                    .map_err(|_| bad_request("X-OXB-RECV-WINDOW must be milliseconds"))
            })
            .transpose()?;
        let signature = header(&parts.headers, HEADER_SIGNATURE)
            .ok_or_else(|| bad_request("X-OXB-SIGNATURE is required"))?;
        // the path as the client sent it: the router below `/v1` sees it stripped
        let target = parts
            .extensions
            .get::<OriginalUri>()
            .map_or(&parts.uri, |o| &o.0)
            .path_and_query()
            .map_or("", |p| p.as_str());
        let payload = native_payload(
            timestamp,
            parts.method.as_str(),
            target,
            &String::from_utf8_lossy(body),
        );
        let principal = signer
            .verify(&SignedRequest {
                api_key: api_key.to_owned(),
                timestamp,
                recv_window,
                signature: signature.to_owned(),
                payload,
                client_ip: ip,
                class: RateClass::Order,
                scope: ApiKeyScope::Trade,
            })
            .await?;
        return Ok(principal.member_id);
    }

    let authorization = parts
        .headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let me = guards.member(authorization).await?;
    guards.require_consent(&me).await?;
    let member: Uuid = me
        .user_id
        .parse()
        .map_err(|_| AppError::internal("member id is not a uuid"))?;
    if let Some(signer) = signer {
        signer.limit(member, &ip, RateClass::Order).await?;
    }
    Ok(member)
}

/// The member of an order request with no body to read (cancel): a bearer session or a native
/// signed request.
pub(super) struct OrderCaller(pub Uuid);

impl FromRequest<Arc<UseCases>> for OrderCaller {
    type Rejection = HttpError;

    async fn from_request(req: Request, state: &Arc<UseCases>) -> Result<Self, Self::Rejection> {
        let (parts, body) = req.into_parts();
        let bytes = to_bytes(body, BODY_MAX)
            .await
            .map_err(|_| AppError::new(413, codes::BAD_REQUEST, "the request body is too large"))?;
        Ok(Self(
            caller(state.guards(), state.signer(), &parts, &bytes).await?,
        ))
    }
}

/// The member and the JSON body of an order request: the body is signed as sent, then parsed.
pub(super) struct OrderJson<T>(pub Uuid, pub T);

impl<T: DeserializeOwned> FromRequest<Arc<UseCases>> for OrderJson<T> {
    type Rejection = HttpError;

    async fn from_request(req: Request, state: &Arc<UseCases>) -> Result<Self, Self::Rejection> {
        let (parts, body) = req.into_parts();
        let bytes = to_bytes(body, BODY_MAX)
            .await
            .map_err(|_| AppError::new(413, codes::BAD_REQUEST, "the request body is too large"))?;
        let member = caller(state.guards(), state.signer(), &parts, &bytes).await?;
        let rebuilt = Request::from_parts(parts, Body::from(bytes));
        let Json(value) = Json::<T>::from_request(rebuilt, state).await?;
        Ok(Self(member, value))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use axum::http::Request as HttpRequest;
    use oxb_kernel_http::{
        Client, ConsentChecker, MemberPrincipal, MemberValidator, guard::ValidateFuture,
    };
    use oxb_mod_apikeys_port::{ApiPrincipal, KeyRequest};

    use super::*;

    const MEMBER: &str = "0190f5c0-0000-7000-8000-000000000001";

    struct Member;
    impl MemberValidator for Member {
        fn validate_member_token<'a>(&'a self, _: &'a str) -> ValidateFuture<'a, MemberPrincipal> {
            Box::pin(async {
                Ok(MemberPrincipal {
                    user_id: MEMBER.into(),
                    session_id: "s".into(),
                    status: "ACTIVE".into(),
                })
            })
        }
    }

    struct Consent(bool);
    impl ConsentChecker for Consent {
        fn require_consent<'a>(&'a self, _: &'a MemberPrincipal) -> ValidateFuture<'a, ()> {
            Box::pin(async {
                if self.0 {
                    Ok(())
                } else {
                    Err(AppError::new(403, codes::CONSENT_REQUIRED, "consent"))
                }
            })
        }
    }

    #[derive(Default)]
    struct Spy {
        limited: Mutex<Vec<(Uuid, String, RateClass)>>,
        signed: Mutex<Vec<SignedRequest>>,
        refuse: bool,
    }

    #[async_trait]
    impl Signer for Spy {
        async fn verify(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError> {
            self.signed.lock().unwrap().push(req.clone());
            Ok(ApiPrincipal {
                key_id: Uuid::nil(),
                member_id: MEMBER.parse().unwrap(),
                scopes: vec![ApiKeyScope::Trade],
            })
        }
        async fn verify_key(&self, _: &KeyRequest) -> Result<ApiPrincipal, AppError> {
            unreachable!()
        }
        async fn limit(&self, m: Uuid, ip: &str, c: RateClass) -> Result<(), AppError> {
            self.limited.lock().unwrap().push((m, ip.to_owned(), c));
            if self.refuse {
                return Err(AppError::rate_limited_for(std::time::Duration::from_secs(
                    1,
                )));
            }
            Ok(())
        }
    }

    fn guards() -> Guards {
        guards_with_consent(true)
    }

    fn guards_with_consent(accepted: bool) -> Guards {
        let g = Guards::new();
        g.bind_member(Arc::new(Member)).ok().unwrap();
        g.bind_consent(Arc::new(Consent(accepted))).ok().unwrap();
        g
    }

    fn parts(builder: axum::http::request::Builder) -> Parts {
        let mut p = builder.body(()).unwrap().into_parts().0;
        p.extensions.insert(RequestContext {
            request_id: String::new(),
            client: Client {
                ip: "203.0.113.9".into(),
                user_agent: String::new(),
            },
        });
        p
    }

    #[tokio::test]
    async fn bearer_order_is_counted_per_member_and_ip() {
        let spy = Arc::new(Spy::default());
        let signer: Arc<dyn Signer> = spy.clone();
        let p = parts(HttpRequest::post("/spot/orders").header("authorization", "Bearer t"));
        let member = caller(&guards(), Some(&signer), &p, b"{}").await.unwrap();
        assert_eq!(member.to_string(), MEMBER);
        let limited = spy.limited.lock().unwrap();
        assert_eq!(
            *limited,
            vec![(member, "203.0.113.9".to_owned(), RateClass::Order)]
        );
    }

    #[tokio::test]
    async fn bearer_order_without_consent_is_refused_before_it_is_counted() {
        let spy = Arc::new(Spy::default());
        let signer: Arc<dyn Signer> = spy.clone();
        let p = parts(HttpRequest::post("/spot/orders").header("authorization", "Bearer t"));
        let err = caller(&guards_with_consent(false), Some(&signer), &p, b"{}")
            .await
            .unwrap_err();
        assert_eq!(err.status(), 403);
        assert!(spy.limited.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn bearer_order_over_the_limit_is_429() {
        let signer: Arc<dyn Signer> = Arc::new(Spy {
            refuse: true,
            ..Spy::default()
        });
        let p = parts(HttpRequest::post("/spot/orders").header("authorization", "Bearer t"));
        let err = caller(&guards(), Some(&signer), &p, b"{}")
            .await
            .unwrap_err();
        assert_eq!(err.status(), 429);
    }

    #[tokio::test]
    async fn native_signed_order_hands_the_original_target_and_body_to_the_check() {
        let spy = Arc::new(Spy::default());
        let signer: Arc<dyn Signer> = spy.clone();
        let mut p = parts(
            HttpRequest::delete("/spot/orders/7")
                .header(HEADER_API_KEY, "oxbabc")
                .header(HEADER_TIMESTAMP, "1700000000000")
                .header(HEADER_RECV_WINDOW, "3000")
                .header(HEADER_SIGNATURE, "ab12"),
        );
        p.extensions
            .insert(OriginalUri("/v1/spot/orders/7?x=1".parse().unwrap()));
        let member = caller(&guards(), Some(&signer), &p, b"").await.unwrap();
        assert_eq!(member.to_string(), MEMBER);
        let signed = spy.signed.lock().unwrap();
        let req = &signed[0];
        assert_eq!(req.payload, "1700000000000DELETE/v1/spot/orders/7?x=1");
        assert_eq!(req.recv_window, Some(3000));
        assert_eq!(
            (req.class, req.scope),
            (RateClass::Order, ApiKeyScope::Trade)
        );
        // the check counts a signed request itself: nothing counted twice
        assert!(spy.limited.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn native_signed_order_needs_its_headers() {
        let signer: Arc<dyn Signer> = Arc::new(Spy::default());
        let p = parts(HttpRequest::post("/spot/orders").header(HEADER_API_KEY, "oxbabc"));
        let err = caller(&guards(), Some(&signer), &p, b"{}")
            .await
            .unwrap_err();
        assert_eq!(err.status(), 400);
    }
}
