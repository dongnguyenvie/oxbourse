//! `verifyAppStorePurchase`: `POST /v1/subscriptions/app-store/purchases`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{SubscriptionBody, check_len, validated};
use crate::app::UseCases;

// The body of `verifyAppStorePurchase`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifyAppStorePurchaseInput {
    #[schema(min_length = 1, max_length = 20000)]
    signed_transaction: String,
}

#[utoipa::path(
    post,
    path = "/subscriptions/app-store/purchases",
    operation_id = "verifyAppStorePurchase",
    tag = "subscriptions",
    summary = "Verify a signed App Store transaction and grant its plan (SUB-7); the app finishes the transaction after this",
    security(("memberBearer" = [])),
    request_body = VerifyAppStorePurchaseInput,
    responses((status = 200, description = "OK", body = SubscriptionBody))
)]
pub(super) async fn verify_app_store_purchase(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<VerifyAppStorePurchaseInput>,
) -> HttpResult<Json<SubscriptionBody>> {
    let mut errs = Vec::new();
    check_len(
        &mut errs,
        "body.signedTransaction",
        &body.signed_transaction,
        20000,
    );
    validated(errs)?;
    let s = cases
        .verify_app_store_purchase(&member.user_id, &body.signed_transaction)
        .await?;
    Ok(Json(SubscriptionBody::of(s)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::app::testing::*;
    use crate::http::testcall::on;

    const PATH: &str = "/v1/subscriptions/app-store/purchases";

    #[tokio::test]
    async fn verify_app_store_purchase_http() {
        let Some(h) = Harness::with_db() else { return };
        let (u, other) = (h.user(), h.user());
        let body = |s: &str| Some(json!({"signedTransaction": s}));
        assert_eq!(on(&h, "POST", PATH, None, body("s1")).await.0, 401);
        // Grants the plan.
        h.app_purchase("s1", h.subscription("o1", "bp_premium_1m", &u));
        let (s, b) = on(&h, "POST", PATH, Some(&u), body("s1")).await;
        assert_eq!(s, 200);
        assert_eq!(b["subscription"]["plan"], "PREMIUM");
        assert_eq!(b["subscription"]["status"], "ACTIVE");
        assert_eq!(b["subscription"]["willRenew"], true);
        // The error codes.
        let code =
            |r: (u16, serde_json::Value)| (r.0, r.1["code"].as_str().unwrap_or("").to_owned());
        assert_eq!(
            code(on(&h, "POST", PATH, Some(&u), body("forged")).await),
            (400, "INVALID_PURCHASE".into())
        );
        h.app_purchase("s2", h.subscription("o2", "bp_premium_3m", &u));
        assert_eq!(
            code(on(&h, "POST", PATH, Some(&u), body("s2")).await),
            (400, "UNKNOWN_PRODUCT".into())
        );
        h.app_purchase("s3", h.subscription("o3", "bp_premium_1m", &other));
        assert_eq!(
            code(on(&h, "POST", PATH, Some(&u), body("s3")).await),
            (409, "PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT".into())
        );
        h.app.set_unavailable(true);
        assert_eq!(
            code(on(&h, "POST", PATH, Some(&u), body("s1")).await),
            (503, "STORE_UNAVAILABLE".into())
        );
        // 422 on length.
        for s in ["", &"x".repeat(20001)] {
            assert_eq!(on(&h, "POST", PATH, Some(&u), body(s)).await.0, 422);
        }
    }
}
