//! `submitBanAppeal`: `POST /v1/moderation/appeals` (MOD-82), no session: the token of a refused
//! sign-in identifies the sanction.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{HttpResult, Json, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{AppealStatusChoice, SanctionKind, invalid};
use crate::app::{SubmittedAppeal, UseCases};

// The locale of the outcome mail.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum AppealLocaleChoice {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "vi")]
    Vi,
}

// The body of `submitBanAppeal`.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = SubmitBanAppealInputBody)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubmitBanAppealInputBody {
    /// The token of the refused sign-in
    #[schema(min_length = 1, max_length = 200)]
    appeal_token: String,
    /// 20 to 2000 characters
    message: String,
    #[serde(default)]
    #[schema(inline, nullable = false)]
    locale: Option<AppealLocaleChoice>,
}

// The receipt.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = SubmittedAppeal)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubmittedAppealItemBody {
    id: String,
    #[schema(inline)]
    status: AppealStatusChoice,
    #[schema(inline)]
    sanction_type: SanctionKind,
    created_at: DateTime<Utc>,
}

// The body of the answer of `submitBanAppeal`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = SubmittedAppealOutput)]
#[serde(deny_unknown_fields)]
pub struct SubmittedAppealOutputBody {
    appeal: SubmittedAppealItemBody,
}

impl From<SubmittedAppeal> for SubmittedAppealOutputBody {
    fn from(a: SubmittedAppeal) -> Self {
        Self {
            appeal: SubmittedAppealItemBody {
                id: a.id,
                status: AppealStatusChoice::of(&a.status),
                sanction_type: SanctionKind::of(&a.sanction_type),
                created_at: a.created_at,
            },
        }
    }
}

#[utoipa::path(
    post,
    path = "/moderation/appeals",
    operation_id = "submitBanAppeal",
    tag = "moderation",
    summary = "Appeal a refused sign-in with its token, no session (MOD-82)",
    request_body = SubmitBanAppealInputBody,
    responses((status = 200, description = "OK", body = SubmittedAppealOutputBody))
)]
pub(super) async fn submit_ban_appeal(
    State(cases): State<Arc<UseCases>>,
    ctx: RequestContext,
    Json(body): Json<SubmitBanAppealInputBody>,
) -> HttpResult<Json<SubmittedAppealOutputBody>> {
    let len = body.appeal_token.chars().count();
    if !(1..=200).contains(&len) {
        return Err(invalid("body.appealToken", "expected length between 1 and 200").into());
    }
    let locale = body.locale.map(|l| match l {
        AppealLocaleChoice::En => "en",
        AppealLocaleChoice::Vi => "vi",
    });
    let appeal = cases
        .submit_ban_appeal(&ctx.client.ip, &body.appeal_token, &body.message, locale)
        .await?;
    Ok(Json(appeal.into()))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::Harness;
    use crate::http::testcall::on;
    use oxb_kernel_core::enums::ModerationActionType as T;

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn submit_ban_appeal_http() {
        let Some(h) = Harness::with_db() else { return };
        let user = h.user();
        let ban = h.act(&user, T::Ban, None).await;
        let token = h.token_for(&ban).await;
        let msg = "I did nothing wrong, please look again";
        let post = |b: Value| on(&h, "POST", "/v1/moderation/appeals", None, Some(b));

        // Validation answers before anything is counted.
        let (st, v) = post(json!({ "appealToken": "", "message": msg })).await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        let (st, v) = post(json!({ "appealToken": token, "message": msg, "locale": "xx" })).await;
        assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));

        // No session needed; the receipt is the contract.
        let (st, v) = post(json!({ "appealToken": token, "message": "short" })).await;
        assert_eq!((st, code(&v)), (400, Some("MESSAGE_LENGTH")));
        let (st, v) = post(json!({ "appealToken": token, "message": msg, "locale": "vi" })).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(v["appeal"]["status"], "PENDING");
        assert_eq!(v["appeal"]["sanctionType"], "BAN");
        assert!(v["appeal"]["id"].is_string() && v["appeal"]["createdAt"].is_string());
        let (st, v) = post(json!({ "appealToken": token, "message": msg })).await;
        assert_eq!((st, code(&v)), (400, Some("APPEAL_TOKEN_INVALID")));
        let again = h.token_for(&ban).await;
        let (st, v) = post(json!({ "appealToken": again, "message": msg })).await;
        assert_eq!((st, code(&v)), (409, Some("ALREADY_APPEALED")));
    }
}
