//! `marketingEmailConsent`: `GET /v1/marketing-email-consent` (MKT-1), plus the consent shapes
//! `setMarketingEmailOptIn` returns too.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::MarketingConsentSource;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::{ConsentState, UseCases};

/// Where a consent change came from (MKT-3).
#[derive(Debug, Serialize)]
pub enum MarketingConsentSourceValue {
    #[serde(rename = "SETTINGS")]
    Settings,
    #[serde(rename = "ONBOARDING")]
    Onboarding,
    #[serde(rename = "UNSUBSCRIBE_LINK")]
    UnsubscribeLink,
    #[serde(rename = "ONE_CLICK")]
    OneClick,
    #[serde(rename = "BOUNCE")]
    Bounce,
    #[serde(rename = "COMPLAINT")]
    Complaint,
}

impl From<MarketingConsentSource> for MarketingConsentSourceValue {
    fn from(s: MarketingConsentSource) -> Self {
        match s {
            MarketingConsentSource::Settings => Self::Settings,
            MarketingConsentSource::Onboarding => Self::Onboarding,
            MarketingConsentSource::UnsubscribeLink => Self::UnsubscribeLink,
            MarketingConsentSource::OneClick => Self::OneClick,
            MarketingConsentSource::Bounce => Self::Bounce,
            MarketingConsentSource::Complaint => Self::Complaint,
        }
    }
}

/// `source` as the contract has it: a nullable string with the six values (not a `oneOf`).
fn source_schema() -> utoipa::openapi::Schema {
    use utoipa::openapi::schema::{ObjectBuilder, SchemaType, Type};
    ObjectBuilder::new()
        .schema_type(SchemaType::from_iter([Type::String, Type::Null]))
        .description(Some("Where a consent change came from (MKT-3)."))
        .enum_values(Some([
            "SETTINGS",
            "ONBOARDING",
            "UNSUBSCRIBE_LINK",
            "ONE_CLICK",
            "BOUNCE",
            "COMPLAINT",
        ]))
        .build()
        .into()
}

/// The marketing email consent of a member.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MarketingConsent {
    opt_in: bool,
    #[schema(required = true)]
    changed_at: Option<DateTime<Utc>>,
    #[schema(schema_with = source_schema, required = true)]
    source: Option<MarketingConsentSourceValue>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MarketingEmailConsentResponse {
    consent: MarketingConsent,
}

impl From<ConsentState> for MarketingEmailConsentResponse {
    fn from(c: ConsentState) -> Self {
        Self {
            consent: MarketingConsent {
                opt_in: c.opt_in,
                changed_at: c.changed_at,
                source: c.source.map(Into::into),
            },
        }
    }
}

#[utoipa::path(
    get,
    path = "/marketing-email-consent",
    operation_id = "marketingEmailConsent",
    tag = "notifications",
    summary = "Marketing email consent",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = MarketingEmailConsentResponse), oxb_kernel_http::openapi::Unauthorized)
)]
pub(super) async fn marketing_email_consent(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
) -> HttpResult<Json<MarketingEmailConsentResponse>> {
    let c = cases.marketing_consent(&m.user_id).await?;
    Ok(Json(c.into()))
}
