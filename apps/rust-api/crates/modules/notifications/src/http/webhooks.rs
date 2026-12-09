//! The plain routes for mail clients and the email provider: no member auth and not in the OpenAPI
//! document, so they are plain axum routes on the module router (nested under `/v1`):
//! - `POST /email/unsubscribe?token=`: RFC 8058 one-click (MKT-14), body `List-Unsubscribe=One-Click`;
//! - `POST /email/events`: provider events (MKT-17, MKT-18), shared secret header;
//! - `POST /email/events/ses`: Amazon SES events through SNS (MKT-20), SNS signature.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use oxb_kernel_core::enums::MarketingConsentSource;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_http::{HttpError, RequestContext};
use serde::Deserialize;

use crate::app::{Meta, ProviderEvent, SnsEnvelope, UseCases, sns_events};

/// Caps a provider or SNS body.
const BODY_MAX: usize = 256 * 1024;

/// The header carrying the shared secret of `POST /email/events`.
const SECRET_HEADER: &str = "x-email-webhook-secret";

fn unauthorized() -> Response {
    HttpError(AppError::unauthenticated("unauthorized")).into_response()
}

fn empty_object() -> Response {
    (StatusCode::OK, axum::Json(serde_json::json!({}))).into_response()
}

#[derive(Debug, Deserialize)]
pub(super) struct TokenQuery {
    #[serde(default)]
    token: String,
}

pub(super) async fn one_click(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    Query(q): Query<TokenQuery>,
) -> Response {
    let meta = Meta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
    };
    match cases
        .unsubscribe(&q.token, MarketingConsentSource::OneClick, &meta)
        .await
    {
        Ok(()) => StatusCode::OK.into_response(),
        Err(e) if e.code() == codes::INVALID_UNSUBSCRIBE_TOKEN => unauthorized(),
        Err(e) => HttpError(e).into_response(),
    }
}

pub(super) async fn provider_events(
    State(cases): State<Arc<UseCases>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let secret = headers
        .get(SECRET_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !cases.webhook_authorized(secret) {
        return unauthorized();
    }
    let raw = &body[..body.len().min(BODY_MAX)];
    let list: Vec<ProviderEvent> = serde_json::from_slice(raw)
        .or_else(|_| serde_json::from_slice::<ProviderEvent>(raw).map(|e| vec![e]))
        .unwrap_or_default();
    for ev in list
        .iter()
        .filter(|e| matches!(e.kind.as_str(), "bounce" | "complaint" | "open"))
    {
        if let Err(e) = cases.provider_event(ev).await {
            return HttpError(e).into_response();
        }
    }
    empty_object()
}

/// SNS posts JSON as `text/plain`, so the body is read raw.
pub(super) async fn ses_events(State(cases): State<Arc<UseCases>>, body: Bytes) -> Response {
    if !cases.sns_enabled() || body.len() > BODY_MAX {
        return unauthorized();
    }
    let Ok(env) = serde_json::from_slice::<SnsEnvelope>(&body) else {
        return unauthorized();
    };
    if !cases.verify_sns(&env).await {
        return unauthorized();
    }
    match env.r#type.as_str() {
        "SubscriptionConfirmation" => {
            if let Err(e) = cases.confirm_sns(&env).await {
                return HttpError(e).into_response();
            }
        }
        "Notification" => {
            for ev in sns_events(&env) {
                if let Err(e) = cases.provider_event(&ev).await {
                    return HttpError(e).into_response();
                }
            }
        }
        _ => {}
    }
    empty_object()
}
