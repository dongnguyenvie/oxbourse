//! `verifyPlayPurchase`: `POST /v1/subscriptions/play/purchases`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{SubscriptionBody, check_len, validated};
use crate::app::UseCases;

// The body of `verifyPlayPurchase`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VerifyPlayPurchaseInput {
    #[schema(min_length = 1, max_length = 200)]
    product_id: String,
    #[schema(min_length = 1, max_length = 4000)]
    purchase_token: String,
}

#[utoipa::path(
    post,
    path = "/subscriptions/play/purchases",
    operation_id = "verifyPlayPurchase",
    tag = "subscriptions",
    summary = "Verify, bind and acknowledge a Google Play subscription (SUB-7); the app finishes the purchase after this",
    security(("memberBearer" = [])),
    request_body = VerifyPlayPurchaseInput,
    responses((status = 200, description = "OK", body = SubscriptionBody))
)]
pub(super) async fn verify_play_purchase(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<VerifyPlayPurchaseInput>,
) -> HttpResult<Json<SubscriptionBody>> {
    let mut errs = Vec::new();
    check_len(&mut errs, "body.productId", &body.product_id, 200);
    check_len(&mut errs, "body.purchaseToken", &body.purchase_token, 4000);
    validated(errs)?;
    let s = cases
        .verify_play_purchase(&member.user_id, &body.product_id, &body.purchase_token)
        .await?;
    Ok(Json(SubscriptionBody::of(s)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::app::testing::*;
    use crate::http::testcall::on;

    const PATH: &str = "/v1/subscriptions/play/purchases";

    #[tokio::test]
    async fn verify_play_purchase_http() {
        let Some(h) = Harness::with_db() else { return };
        let (u, other) = (h.user(), h.user());
        let body = |p: &str, t: &str| Some(json!({"productId": p, "purchaseToken": t}));
        assert_eq!(
            on(&h, "POST", PATH, None, body("bp_premium_1m", "t1"))
                .await
                .0,
            401
        );
        // Binds, acknowledges and grants.
        h.play_purchase(h.subscription("t1", "bp_premium_1m", &u));
        let (s, b) = on(&h, "POST", PATH, Some(&u), body("bp_premium_1m", "t1")).await;
        assert_eq!(s, 200);
        assert_eq!(b["subscription"]["plan"], "PREMIUM");
        assert_eq!(b["subscription"]["store"], "PLAY_STORE");
        assert!(h.play.is_acknowledged("bp_premium_1m", "t1"));
        assert_eq!(h.repo.tx_of("PLAY_STORE", "t1").unwrap().user_id, u);
        // The error codes.
        let code =
            |r: (u16, serde_json::Value)| (r.0, r.1["code"].as_str().unwrap_or("").to_owned());
        assert_eq!(
            code(on(&h, "POST", PATH, Some(&u), body("bp_premium_1m", "unknown")).await),
            (400, "INVALID_PURCHASE".into())
        );
        h.play_purchase(h.subscription("t2", "bp_premium_3m", &u));
        assert_eq!(
            code(on(&h, "POST", PATH, Some(&u), body("bp_premium_3m", "t2")).await),
            (400, "UNKNOWN_PRODUCT".into())
        );
        h.play_purchase(h.subscription("t3", "bp_premium_1m", &other));
        assert_eq!(
            code(on(&h, "POST", PATH, Some(&u), body("bp_premium_1m", "t3")).await),
            (409, "PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT".into())
        );
        h.play.set_unavailable(true);
        assert_eq!(
            code(on(&h, "POST", PATH, Some(&u), body("bp_premium_1m", "t1")).await),
            (503, "STORE_UNAVAILABLE".into())
        );
        // 422 on length.
        for (p, t) in [
            ("", "t"),
            ("p", ""),
            (&"x".repeat(201), "t"),
            ("p", &"x".repeat(4001)),
        ] {
            assert_eq!(on(&h, "POST", PATH, Some(&u), body(p, t)).await.0, 422);
        }
    }
}
