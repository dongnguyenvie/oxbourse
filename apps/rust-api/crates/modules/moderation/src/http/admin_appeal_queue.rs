//! `adminAppealQueue`: `GET /v1/admin/moderation/appeals` (MOD-84).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{AppealItemBody, AppealStatusChoice, invalid};
use crate::app::UseCases;

const FIRST_MAX: i64 = 100;

// The query of `adminAppealQueue`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminAppealQueueQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// Defaults to PENDING
    #[serde(default)]
    #[param(schema_with = status_schema)]
    status: Option<AppealStatusChoice>,
}

fn status_schema() -> utoipa::openapi::Object {
    use utoipa::openapi::schema::{ObjectBuilder, SchemaType, Type};
    ObjectBuilder::new()
        .schema_type(SchemaType::Type(Type::String))
        .enum_values(Some(["OVERTURNED", "PENDING", "UPHELD"]))
        .default(Some(serde_json::json!("PENDING")))
        .build()
}

fn default_first() -> i64 {
    20
}

// The response of `adminAppealQueue`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = PageAppealItem)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageAppealItemBody {
    #[schema(nullable = true)]
    data: Vec<AppealItemBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/admin/moderation/appeals",
    operation_id = "adminAppealQueue",
    tag = "admin-moderation",
    summary = "The appeal queue, oldest pending first (MOD-84)",
    security(("adminBearer" = [])),
    params(AdminAppealQueueQuery),
    responses((status = 200, description = "OK", body = PageAppealItemBody))
)]
pub(super) async fn admin_appeal_queue(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    Query(q): Query<AdminAppealQueueQuery>,
) -> HttpResult<Json<PageAppealItemBody>> {
    cases.require(&admin, PermissionKey::ReportRead)?;
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let status = q.status.map_or("PENDING", AppealStatusChoice::as_str);
    let page = cases
        .admin_appeal_queue(
            status,
            PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageAppealItemBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use crate::app::testing::Harness;
    use crate::http::testcall::{admin, on, staff};
    use oxb_kernel_core::enums::ModerationActionType as T;

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_appeal_queue_http() {
        let Some(h) = Harness::with_db() else { return };
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let user = h.user();
        let ban = h.act(&user, T::Ban, None).await;
        let id = h.appeal(&ban).await;
        let path = "/v1/admin/moderation/appeals";
        let (st, _) = on(&h, "GET", path, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", path, Some(&staff("nobody")), None).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));

        // The queue is shared with other tests: walk it until the appeal shows.
        let mut after = None::<String>;
        let mut found = None;
        for _ in 0..200 {
            let q = after
                .as_ref()
                .map_or("?first=100".to_owned(), |a| format!("?first=100&after={a}"));
            let (st, v) = on(&h, "GET", &format!("{path}{q}"), Some(&moderator), None).await;
            assert_eq!(st, 200, "{v}");
            found = found.or_else(|| {
                v["data"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|e| e["id"] == id)
                    .cloned()
            });
            if found.is_some() || v["pageInfo"]["hasNextPage"] != true {
                break;
            }
            after = v["pageInfo"]["endCursor"].as_str().map(str::to_owned);
        }
        let a = found.expect("the appeal is queued");
        assert_eq!(
            (
                a["status"].as_str(),
                a["userId"].as_str(),
                a["userStatus"].as_str()
            ),
            (Some("PENDING"), Some(user.as_str()), Some("BANNED"))
        );
        assert_eq!(a["action"]["type"], "BAN");
        assert!(a["message"].is_string() && a["reports"].is_array());

        for q in ["?first=0", "?first=101", "?status=BOGUS"] {
            let (st, v) = on(&h, "GET", &format!("{path}{q}"), Some(&moderator), None).await;
            assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")), "{q}");
        }
        let (st, v) = on(
            &h,
            "GET",
            &format!("{path}?status=UPHELD&first=1"),
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!(st, 200);
        assert!(
            v["data"]
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e["status"] == "UPHELD")
        );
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
