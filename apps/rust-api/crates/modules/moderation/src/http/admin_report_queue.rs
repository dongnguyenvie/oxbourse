//! `adminReportQueue`: `GET /v1/admin/moderation/reports` (MOD-31, MOD-92).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::queue_schemas::{ReportItemBody, ReportReasonChoice};
use super::schemas::{ReportStatusChoice, invalid};
use crate::app::UseCases;

const FIRST_MAX: i64 = 100;

// The query of `adminReportQueue`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminReportQueueQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// Omitted: open reports (OPEN and IN_REVIEW)
    #[serde(default)]
    #[param(schema_with = status_schema)]
    status: Option<ReportStatusChoice>,
    #[serde(default)]
    #[param(schema_with = reason_schema)]
    reason: Option<ReportReasonChoice>,
}

fn status_schema() -> utoipa::openapi::Object {
    use utoipa::openapi::schema::{ObjectBuilder, SchemaType, Type};
    ObjectBuilder::new()
        .schema_type(SchemaType::Type(Type::String))
        .description(Some("Omitted: open reports (OPEN and IN_REVIEW)"))
        .enum_values(Some(["OPEN", "IN_REVIEW", "ACTIONED", "DISMISSED"]))
        .build()
}

fn reason_schema() -> utoipa::openapi::Object {
    use utoipa::openapi::schema::{ObjectBuilder, SchemaType, Type};
    ObjectBuilder::new()
        .schema_type(SchemaType::Type(Type::String))
        .enum_values(Some([
            "FAKE_PROFILE",
            "INAPPROPRIATE_PHOTOS",
            "INAPPROPRIATE_MESSAGES",
            "HARASSMENT",
            "SPAM_SCAM",
            "UNDERAGE",
            "OFFLINE_BEHAVIOR",
            "OTHER",
        ]))
        .build()
}

fn default_first() -> i64 {
    20
}

// The response of `adminReportQueue`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = PageReportItem)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReportItemBody {
    #[schema(nullable = true)]
    data: Vec<ReportItemBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/admin/moderation/reports",
    operation_id = "adminReportQueue",
    tag = "admin-moderation",
    summary = "Reports by priority, target auto-hide and open-report count (MOD-31)",
    security(("adminBearer" = [])),
    params(AdminReportQueueQuery),
    responses((status = 200, description = "OK", body = PageReportItemBody))
)]
pub(super) async fn admin_report_queue(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    Query(q): Query<AdminReportQueueQuery>,
) -> HttpResult<Json<PageReportItemBody>> {
    cases.require(&admin, PermissionKey::ReportRead)?;
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let status = q.status.map_or("", status_str);
    let page = cases
        .admin_report_queue(
            status,
            q.reason.map_or("", ReportReasonChoice::as_str),
            PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageReportItemBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

fn status_str(s: ReportStatusChoice) -> &'static str {
    match s {
        ReportStatusChoice::Actioned => "ACTIONED",
        ReportStatusChoice::Dismissed => "DISMISSED",
        ReportStatusChoice::InReview => "IN_REVIEW",
        ReportStatusChoice::Open => "OPEN",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::Harness;
    use crate::http::testcall::{admin, on, staff};

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_report_queue_http() {
        let Some(h) = Harness::with_db() else { return };
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let (reporter, target) = (h.user(), h.user());
        let open = h.report(&reporter, &target, "OPEN", 5);
        let done = h.report(&reporter, &target, "DISMISSED", 4);
        let path = "/v1/admin/moderation/reports";
        let (st, _) = on(&h, "GET", path, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", path, Some(&staff("nobody")), None).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        let (st, v) = on(
            &h,
            "GET",
            &format!("{path}?first=100"),
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!(st, 200, "{v}");
        let data = v["data"].as_array().unwrap();
        let item = data
            .iter()
            .find(|x| x["id"] == open.id)
            .expect("the open report is queued");
        assert_eq!(
            (
                item["reporterId"].as_str(),
                item["reportedId"].as_str(),
                item["status"].as_str()
            ),
            (Some(reporter.as_str()), Some(target.as_str()), Some("OPEN"))
        );
        assert_eq!(item["reasons"], json!(["SPAM"]));
        assert!(data.iter().all(|x| x["id"] != done.id));
        let (_, v) = on(
            &h,
            "GET",
            &format!("{path}?first=100&status=DISMISSED"),
            Some(&moderator),
            None,
        )
        .await;
        assert!(
            v["data"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["id"] == done.id)
        );
        for q in ["?first=0", "?first=101", "?status=BOGUS", "?reason=BOGUS"] {
            let (st, v) = on(&h, "GET", &format!("{path}{q}"), Some(&moderator), None).await;
            assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")), "{q}");
        }
        let (st, v) = on(
            &h,
            "GET",
            &format!("{path}?after=%25%25%25"),
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!((st, code(&v)), (400, Some("INVALID_CURSOR")));
    }
}
