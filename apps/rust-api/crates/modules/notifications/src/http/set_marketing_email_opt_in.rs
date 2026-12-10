//! `setMarketingEmailOptIn`: `PUT /v1/marketing-email-consent` (MKT-2, MKT-3).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::MarketingConsentSource;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::marketing_email_consent::MarketingEmailConsentResponse;
use crate::app::{Meta, UseCases};

/// Where the member made the choice.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum MarketingConsentSourceInput {
    #[serde(rename = "SETTINGS")]
    Settings,
    #[serde(rename = "ONBOARDING")]
    Onboarding,
}

impl From<MarketingConsentSourceInput> for MarketingConsentSource {
    fn from(s: MarketingConsentSourceInput) -> Self {
        match s {
            MarketingConsentSourceInput::Settings => Self::Settings,
            MarketingConsentSourceInput::Onboarding => Self::Onboarding,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetMarketingEmailOptInRequest {
    opt_in: bool,
    #[schema(inline)]
    source: MarketingConsentSourceInput,
}

#[utoipa::path(
    put,
    path = "/marketing-email-consent",
    operation_id = "setMarketingEmailOptIn",
    tag = "notifications",
    summary = "Opt in or out of marketing email",
    request_body = SetMarketingEmailOptInRequest,
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = MarketingEmailConsentResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn set_marketing_email_opt_in(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    ctx: RequestContext,
    Json(body): Json<SetMarketingEmailOptInRequest>,
) -> HttpResult<Json<MarketingEmailConsentResponse>> {
    let meta = Meta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
    };
    let c = cases
        .set_marketing_consent(&m.user_id, body.opt_in, body.source.into(), &meta)
        .await?;
    Ok(Json(c.into()))
}
