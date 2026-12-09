//! `adminFlagQueue`: `GET /v1/admin/moderation/flags` (MOD-39).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::queue_schemas::{FlagItemBody, FlagTypeChoice};
use super::schemas::invalid;
use crate::app::UseCases;

const FIRST_MAX: i64 = 100;

// The query of `adminFlagQueue`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminFlagQueueQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    #[serde(default, rename = "type")]
    #[param(schema_with = type_schema)]
    r#type: Option<FlagTypeChoice>,
}

fn type_schema() -> utoipa::openapi::Object {
    use utoipa::openapi::schema::{ObjectBuilder, SchemaType, Type};
    ObjectBuilder::new()
        .schema_type(SchemaType::Type(Type::String))
        .enum_values(Some(["RATE_LIMITED", "AUTO_HIDDEN"]))
        .build()
}

fn default_first() -> i64 {
    20
}

// The response of `adminFlagQueue`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = PageFlagItem)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFlagItemBody {
    #[schema(nullable = true)]
    data: Vec<FlagItemBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/admin/moderation/flags",
    operation_id = "adminFlagQueue",
    tag = "admin-moderation",
    summary = "Unresolved automatic flags, urgent first (MOD-39)",
    security(("adminBearer" = [])),
    params(AdminFlagQueueQuery),
    responses((status = 200, description = "OK", body = PageFlagItemBody))
)]
pub(super) async fn admin_flag_queue(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    Query(q): Query<AdminFlagQueueQuery>,
) -> HttpResult<Json<PageFlagItemBody>> {
    cases.require(&admin, PermissionKey::FlagReview)?;
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let page = cases
        .admin_flag_queue(
            q.r#type.map_or("", FlagTypeChoice::as_str),
            PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageFlagItemBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use crate::app::testing::Harness;
    use crate::http::testcall::{admin, on, staff};

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_flag_queue_http() {
        let Some(h) = Harness::with_db() else { return };
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let user = h.user();
        let f = h.flag(&user, "RATE_LIMITED", "URGENT", 5);
        let path = "/v1/admin/moderation/flags";
        let (st, _) = on(&h, "GET", path, None, None).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "GET", path, Some(&staff("nobody")), None).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        let (st, v) = on(
            &h,
            "GET",
            &format!("{path}?first=100&type=RATE_LIMITED"),
            Some(&moderator),
            None,
        )
        .await;
        assert_eq!(st, 200, "{v}");
        let item = v["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == f.id)
            .expect("the flag is queued");
        assert_eq!(
            (
                item["userId"].as_str(),
                item["type"].as_str(),
                item["priority"].as_str()
            ),
            (Some(user.as_str()), Some("RATE_LIMITED"), Some("URGENT"))
        );
        assert!(item["resolvedAt"].is_null() && item["createdAt"].is_string());
        assert!(v["pageInfo"]["hasPreviousPage"] == false);
        let (_, v) = on(
            &h,
            "GET",
            &format!("{path}?first=100&type=AUTO_HIDDEN"),
            Some(&moderator),
            None,
        )
        .await;
        assert!(
            v["data"]
                .as_array()
                .unwrap()
                .iter()
                .all(|x| x["type"] == "AUTO_HIDDEN" && x["id"] != f.id)
        );
        for q in ["?first=0", "?first=101", "?type=BOGUS"] {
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
