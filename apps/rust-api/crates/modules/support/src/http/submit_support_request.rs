//! `submitSupportRequest`: `POST /v1/support-requests`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_http::{HttpError, Json, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{
    CategoryChoice, PlatformChoice, SupportLocaleChoice, SupportRequest, invalid,
};
use crate::app::{SubmitSupportRequestInput, UseCases};

// The body of `submitSupportRequest`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubmitSupportRequestRequest {
    #[schema(inline)]
    category: CategoryChoice,
    /// 10 to 2000 characters after trimming
    message: String,
    /// Required when not signed in
    #[serde(default)]
    #[schema(max_length = 254, nullable = false)]
    email: Option<String>,
    #[serde(default)]
    #[schema(max_length = 32, nullable = false)]
    app_version: Option<String>,
    #[serde(default)]
    #[schema(inline, nullable = false)]
    platform: Option<PlatformChoice>,
    #[serde(default)]
    #[schema(inline, nullable = false)]
    locale: Option<SupportLocaleChoice>,
    /// A confirmed SUPPORT_SCREENSHOT upload of the signed-in member
    #[serde(default)]
    #[schema(format = Uuid, nullable = false)]
    attachment_file_id: Option<String>,
}

// The response of `submitSupportRequest`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SubmitSupportRequestResponse {
    request: SupportRequest,
}

#[utoipa::path(
    post,
    path = "/support-requests",
    operation_id = "submitSupportRequest",
    tag = "support",
    summary = "Send a support or feedback request (signed in or anonymous)",
    request_body = SubmitSupportRequestRequest,
    responses((status = 201, description = "Created", body = SubmitSupportRequestResponse), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn submit_support_request(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    headers: HeaderMap,
    Json(body): Json<SubmitSupportRequestRequest>,
) -> Response {
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let user_id = cases.optional_member(auth).await;
    if let Some(wait) = cases
        .submit_retry_after(user_id.as_deref(), &ctx.client.ip)
        .await
    {
        return HttpError(AppError::rate_limited_for(wait)).into_response();
    }
    match run(&cases, user_id, body).await {
        Ok(out) => (StatusCode::CREATED, Json(out)).into_response(),
        Err(e) => HttpError(e).into_response(),
    }
}

async fn run(
    cases: &UseCases,
    user_id: Option<String>,
    body: SubmitSupportRequestRequest,
) -> Result<SubmitSupportRequestResponse, AppError> {
    if let Some(e) = &body.email
        && e.chars().count() > 254
    {
        return Err(invalid("body.email", "expected length <= 254"));
    }
    if let Some(v) = &body.app_version
        && v.chars().count() > 32
    {
        return Err(invalid("body.appVersion", "expected length <= 32"));
    }
    if let Some(f) = &body.attachment_file_id
        && !ids::valid(f)
    {
        return Err(invalid(
            "body.attachmentFileId",
            "expected string to be RFC 4122 uuid",
        ));
    }
    let row = cases
        .submit_support_request(
            user_id.as_deref(),
            SubmitSupportRequestInput {
                category: body.category.into(),
                message: body.message,
                email: body.email.unwrap_or_default(),
                app_version: body.app_version.unwrap_or_default(),
                platform: body.platform.map(Into::into),
                locale: body
                    .locale
                    .map(|l| oxb_kernel_core::enums::Locale::from(l).as_str().to_owned())
                    .unwrap_or_default(),
                attachment_file_id: body.attachment_file_id.unwrap_or_default(),
            },
        )
        .await?;
    Ok(SubmitSupportRequestResponse {
        request: row.into(),
    })
}
