//! `unsubscribeMarketingEmail`: `POST /v1/marketing-email-unsubscriptions`, public: the signed
//! token is the authority (MKT-16), rate limited per client address (30 per hour).

use std::sync::Arc;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use oxb_kernel_core::enums::MarketingConsentSource;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{HttpError, Json, OkAckResponse, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::app::{Meta, TOKEN_MAX, UseCases};

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnsubscribeMarketingEmailRequest {
    /// The token of the unsubscribe link
    #[schema(min_length = 1, max_length = 200)]
    token: String,
}

#[utoipa::path(
    post,
    path = "/marketing-email-unsubscriptions",
    operation_id = "unsubscribeMarketingEmail",
    tag = "notifications",
    summary = "Unsubscribe with the signed link token (public)",
    request_body = UnsubscribeMarketingEmailRequest,
    responses((status = 200, description = "OK", body = OkAckResponse), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn unsubscribe_marketing_email(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    Json(body): Json<UnsubscribeMarketingEmailRequest>,
) -> Response {
    if let Some(wait) = cases.unsubscribe_retry_after(&ctx.client.ip).await {
        return HttpError(AppError::rate_limited_for(wait)).into_response();
    }
    let n = body.token.chars().count();
    if !(1..=TOKEN_MAX).contains(&n) {
        let msg = if n < 1 {
            "expected length >= 1".to_owned()
        } else {
            format!("expected length <= {TOKEN_MAX}")
        };
        return HttpError(AppError::validation([FieldError::new("body.token", msg)]))
            .into_response();
    }
    let meta = Meta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
    };
    match cases
        .unsubscribe(&body.token, MarketingConsentSource::UnsubscribeLink, &meta)
        .await
    {
        Ok(()) => Json(OkAckResponse::new(true)).into_response(),
        Err(e) => HttpError(e).into_response(),
    }
}
