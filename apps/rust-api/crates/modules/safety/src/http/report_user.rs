//! `reportUser`: `POST /v1/safety/reports` (SAF-9..17).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::{ReportContext, ReportReason};
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{SafetyOkOutputBody, uuid_error};
use crate::app::{ReportUserInput, UseCases};
use crate::domain::constants::DETAILS_MAX;

// The reasons of a report.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum ReportReasonInput {
    #[serde(rename = "FAKE_PROFILE")]
    FakeProfile,
    #[serde(rename = "INAPPROPRIATE_PHOTOS")]
    InappropriatePhotos,
    #[serde(rename = "INAPPROPRIATE_MESSAGES")]
    InappropriateMessages,
    #[serde(rename = "HARASSMENT")]
    Harassment,
    #[serde(rename = "SPAM_SCAM")]
    SpamScam,
    #[serde(rename = "UNDERAGE")]
    Underage,
    #[serde(rename = "OFFLINE_BEHAVIOR")]
    OfflineBehavior,
    #[serde(rename = "OTHER")]
    Other,
}

impl From<ReportReasonInput> for ReportReason {
    fn from(r: ReportReasonInput) -> Self {
        match r {
            ReportReasonInput::FakeProfile => Self::FakeProfile,
            ReportReasonInput::InappropriatePhotos => Self::InappropriatePhotos,
            ReportReasonInput::InappropriateMessages => Self::InappropriateMessages,
            ReportReasonInput::Harassment => Self::Harassment,
            ReportReasonInput::SpamScam => Self::SpamScam,
            ReportReasonInput::Underage => Self::Underage,
            ReportReasonInput::OfflineBehavior => Self::OfflineBehavior,
            ReportReasonInput::Other => Self::Other,
        }
    }
}

// Where the report was filed from.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
pub enum ReportContextInput {
    #[serde(rename = "PROFILE")]
    Profile,
    #[serde(rename = "CHAT")]
    Chat,
}

impl From<ReportContextInput> for ReportContext {
    fn from(c: ReportContextInput) -> Self {
        match c {
            ReportContextInput::Profile => Self::Profile,
            ReportContextInput::Chat => Self::Chat,
        }
    }
}

// The member to report and why.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = ReportUserInput)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportUserInputBody {
    #[schema(format = Uuid)]
    user_id: String,
    #[schema(inline)]
    reason: ReportReasonInput,
    /// Required for OTHER
    #[schema(max_length = 500, nullable = false)]
    details: Option<String>,
    #[schema(inline)]
    context: ReportContextInput,
    #[schema(format = Uuid, nullable = false)]
    conversation_id: Option<String>,
}

#[utoipa::path(
    post,
    path = "/safety/reports",
    operation_id = "reportUser",
    tag = "safety",
    summary = "Reports a member and blocks them (SAF-9..17)",
    request_body = ReportUserInputBody,
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = SafetyOkOutputBody))
)]
pub(super) async fn report_user(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    Json(body): Json<ReportUserInputBody>,
) -> HttpResult<Json<SafetyOkOutputBody>> {
    let mut errs = Vec::new();
    if !ids::valid(&body.user_id) {
        errs.push(uuid_error("body.userId"));
    }
    if let Some(d) = &body.details
        && d.chars().count() > DETAILS_MAX
    {
        errs.push(oxb_kernel_core::FieldError::new(
            "body.details",
            format!("expected length <= {DETAILS_MAX}"),
        ));
    }
    if let Some(c) = &body.conversation_id
        && !ids::valid(c)
    {
        errs.push(uuid_error("body.conversationId"));
    }
    if !errs.is_empty() {
        return Err(AppError::validation(errs).into());
    }
    cases
        .report_user(
            &m.user_id,
            ReportUserInput {
                user_id: body.user_id,
                reason: body.reason.into(),
                details: body.details.unwrap_or_default(),
                context: body.context.into(),
                conversation_id: body.conversation_id,
            },
        )
        .await?;
    Ok(Json(SafetyOkOutputBody::new()))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::on;

    #[tokio::test]
    async fn report_user_http() {
        let Some(h) = Harness::with_db() else { return };
        let me = h.member();
        let target = h.member();
        let path = "/v1/safety/reports";
        let body = |user: &str, reason: &str, ctx: &str| json!({"userId": user, "reason": reason, "context": ctx});
        let post = |who: Option<String>, b: Value| {
            let h = &h;
            async move { on(h, "POST", path, who.as_deref(), Some(b)).await }
        };
        let (s, _) = post(None, body(&target, "SPAM_SCAM", "PROFILE")).await;
        assert_eq!(s, 401);
        // 422: a bad reason, context, uuid, conversation id or a 501-char note
        let long = "x".repeat(501);
        for bad in [
            body(&target, "NOPE", "PROFILE"),
            body(&target, "SPAM_SCAM", "NOPE"),
            body("nope", "SPAM_SCAM", "PROFILE"),
            json!({"userId": target, "reason": "SPAM_SCAM", "context": "CHAT", "conversationId": "nope"}),
            json!({"userId": target, "reason": "SPAM_SCAM", "context": "PROFILE", "details": long}),
        ] {
            let (s, b) = post(Some(me.clone()), bad.clone()).await;
            assert_eq!(s, 422, "{bad} {b}");
        }
        let at_limit = "x".repeat(500);
        let (s, b) = post(
            Some(me.clone()),
            json!({"userId": target, "reason": "OTHER", "context": "PROFILE", "details": at_limit}),
        )
        .await;
        assert_eq!((s, &b), (200, &json!({"ok": true})), "{b}");
        // 400s and 404
        let (s, b) = post(Some(me.clone()), body(&target, "OTHER", "PROFILE")).await;
        assert_eq!((s, b["code"].as_str()), (400, Some("DETAILS_REQUIRED")));
        let (s, b) = post(Some(me.clone()), body(&me, "SPAM_SCAM", "PROFILE")).await;
        assert_eq!((s, b["code"].as_str()), (400, Some("INVALID_TARGET")));
        let (s, b) = post(Some(me.clone()), body(&new_id(), "SPAM_SCAM", "PROFILE")).await;
        assert_eq!((s, b["code"].as_str()), (404, Some("NOT_FOUND")));
        let (s, b) = post(
            Some(me.clone()),
            json!({"userId": target, "reason": "SPAM_SCAM", "context": "CHAT", "conversationId": new_id()}),
        )
        .await;
        assert_eq!((s, b["code"].as_str()), (404, Some("NOT_FOUND")));

        // the 11th report in a day is 429 (one went through above)
        let rep = h.member();
        for i in 0..10 {
            let t = h.member();
            let (s, b) = post(Some(rep.clone()), body(&t, "SPAM_SCAM", "PROFILE")).await;
            assert_eq!(s, 200, "{i} {b}");
        }
        let t = h.member();
        let (s, b) = post(Some(rep), body(&t, "SPAM_SCAM", "PROFILE")).await;
        assert_eq!((s, b["code"].as_str()), (429, Some("RATE_LIMITED")));
    }
}
