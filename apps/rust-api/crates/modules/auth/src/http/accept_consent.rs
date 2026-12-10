//! `acceptConsent`: `POST /v1/auth/consent`; no consent needed (it grants it).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuthSkipConsent, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{OkResponse, client_meta, invalid};
use crate::app::{LegalVersions, UseCases};

/// The longest version string accepted.
const VERSION_MAX: usize = 32;

// The Terms and Privacy versions the member accepts.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AcceptConsentRequest {
    #[schema(max_length = 32)]
    terms_version: String,
    #[schema(max_length = 32)]
    privacy_version: String,
}

#[utoipa::path(
    post,
    path = "/auth/consent",
    operation_id = "acceptConsent",
    tag = "auth",
    summary = "Accept the current Terms and Privacy",
    request_body = AcceptConsentRequest,
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = OkResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn accept_consent(
    State(cases): State<Arc<UseCases>>,
    MemberAuthSkipConsent(m): MemberAuthSkipConsent,
    ctx: RequestContext,
    Json(body): Json<AcceptConsentRequest>,
) -> HttpResult<Json<OkResponse>> {
    if body.terms_version.chars().count() > VERSION_MAX {
        return Err(invalid("body.termsVersion", "expected length <= 32").into());
    }
    if body.privacy_version.chars().count() > VERSION_MAX {
        return Err(invalid("body.privacyVersion", "expected length <= 32").into());
    }
    let versions = LegalVersions {
        terms: body.terms_version,
        privacy: body.privacy_version,
    };
    cases
        .accept_consent(&m.user_id, &versions, &client_meta(&ctx))
        .await?;
    Ok(Json(OkResponse::new(true)))
}
