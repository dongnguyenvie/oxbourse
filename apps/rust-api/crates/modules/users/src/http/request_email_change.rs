//! `requestEmailChange`: `POST /v1/me/email-change`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{ConsentedMember, ContactChangeResponse, OtpLocaleInput, invalid};
use crate::app::UseCases;

// The new address; `locale` is the code mail's language (default: mine).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestEmailChangeRequest {
    #[schema(max_length = 320)]
    new_email: String,
    #[schema(inline, nullable = false)]
    locale: Option<OtpLocaleInput>,
}

#[utoipa::path(
    post,
    path = "/me/email-change",
    operation_id = "requestEmailChange",
    tag = "users",
    summary = "Send a code to a new email",
    security(("memberBearer" = [])),
    description = "Needs an email OTP step-up within the last 5 minutes (SEC-9): 403 `STEP_UP_REQUIRED` otherwise.",
    request_body = RequestEmailChangeRequest,
    responses((status = 200, description = "OK", body = ContactChangeResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn request_email_change(
    State(cases): State<Arc<UseCases>>,
    member: ConsentedMember,
    ctx: RequestContext,
    Json(body): Json<RequestEmailChangeRequest>,
) -> HttpResult<Json<ContactChangeResponse>> {
    member.require_step_up(&cases).await?;
    if body.new_email.chars().count() > 320 {
        return Err(invalid("body.newEmail", "expected length <= 320").into());
    }
    let r = cases
        .request_email_change(
            &member.user_id,
            &body.new_email,
            body.locale.map(Into::into),
            &ctx.client.ip,
        )
        .await?;
    Ok(Json(r.into()))
}
