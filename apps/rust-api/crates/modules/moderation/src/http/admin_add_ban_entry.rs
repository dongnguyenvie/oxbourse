//! `adminAddBanEntry`: `POST /v1/admin/moderation/ban-entries` (MOD-23).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{BanEntryOutputBody, BanKindChoice, invalid, meta};
use crate::app::{AddBanEntryInput, UseCases};

// The body of `adminAddBanEntry`.
#[derive(Debug, Deserialize, ToSchema)]
#[schema(as = AddBanEntryInputBody)]
#[serde(deny_unknown_fields)]
pub struct AdminAddBanEntryInputBody {
    #[schema(inline)]
    kind: BanKindChoice,
    /// Hashed on the way in, never stored
    #[schema(min_length = 1, max_length = 320)]
    value: String,
    #[schema(max_length = 64)]
    reason: String,
    /// At least 10 characters
    #[schema(max_length = 2000)]
    note: String,
}

#[utoipa::path(
    post,
    path = "/admin/moderation/ban-entries",
    operation_id = "adminAddBanEntry",
    tag = "admin-moderation",
    summary = "Lists a value by hand (MOD-23)",
    request_body = AdminAddBanEntryInputBody,
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = BanEntryOutputBody))
)]
pub(super) async fn admin_add_ban_entry(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Json(body): Json<AdminAddBanEntryInputBody>,
) -> HttpResult<Json<BanEntryOutputBody>> {
    cases.require(&admin, PermissionKey::BanListWrite)?;
    let n = body.value.chars().count();
    if !(1..=320).contains(&n) {
        return Err(invalid("body.value", "expected length between 1 and 320").into());
    }
    if body.reason.chars().count() > 64 {
        return Err(invalid("body.reason", "expected length <= 64").into());
    }
    if body.note.chars().count() > 2000 {
        return Err(invalid("body.note", "expected length <= 2000").into());
    }
    let entry = cases
        .admin_add_ban_entry(
            &admin.admin_id,
            AddBanEntryInput {
                kind: body.kind.as_str().to_owned(),
                value: body.value,
                reason: body.reason,
                note: body.note,
            },
            &meta(&ctx),
        )
        .await?;
    Ok(Json(BanEntryOutputBody {
        entry: entry.into(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::app::testing::{Harness, new_id};
    use crate::http::testcall::{admin, on};

    const NOTE: &str = "a long enough note";

    fn code(v: &Value) -> Option<&str> {
        v["code"].as_str()
    }

    #[tokio::test]
    async fn admin_add_ban_entry_http() {
        let Some(h) = Harness::with_db() else { return };
        let (adm, adm_id) = admin(&h, "admin", "admin@example.test");
        let (moderator, _) = admin(&h, "moderator", "mod@example.test");
        let path = "/v1/admin/moderation/ban-entries";
        let body = |value: &str| json!({ "kind": "EMAIL", "value": value, "reason": "SPAM", "note": NOTE });
        let value = format!("list.{}@example.test", new_id());
        let (st, _) = on(&h, "POST", path, None, Some(body(&value))).await;
        assert_eq!(st, 401);
        let (st, v) = on(&h, "POST", path, Some(&moderator), Some(body(&value))).await;
        assert_eq!((st, code(&v)), (403, Some("PERMISSION_REQUIRED")));
        let (st, v) = on(&h, "POST", path, Some(&adm), Some(body(&value))).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(
            (v["entry"]["kind"].as_str(), v["entry"]["reason"].as_str()),
            (Some("EMAIL"), Some("SPAM"))
        );
        assert_eq!(v["entry"]["actorId"], adm_id);
        assert_eq!(v["entry"]["actorEmail"], "admin@example.test");
        assert!(!v.to_string().contains(&value));
        // The same address again is the same entry, not a second one.
        let (st, again) = on(&h, "POST", path, Some(&adm), Some(body(&value))).await;
        assert_eq!(st, 200, "{again}");

        let (st, v) = on(
            &h,
            "POST",
            path,
            Some(&adm),
            Some(json!({ "kind": "EMAIL", "value": value, "reason": "SPAM", "note": "short" })),
        )
        .await;
        assert_eq!((st, code(&v)), (400, Some("NOTE_REQUIRED")));
        for bad in [
            json!({ "kind": "EMAIL", "value": "", "reason": "SPAM", "note": NOTE }),
            json!({ "kind": "NOPE", "value": "a@b.test", "reason": "SPAM", "note": NOTE }),
            json!({ "kind": "EMAIL", "value": "a@b.test", "reason": "x".repeat(65), "note": NOTE }),
        ] {
            let (st, v) = on(&h, "POST", path, Some(&adm), Some(bad)).await;
            assert_eq!((st, code(&v)), (422, Some("VALIDATION_FAILED")));
        }
    }
}
