//! `mySubscription`: `GET /v1/subscriptions/me`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::schemas::SubscriptionBody;
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/subscriptions/me",
    operation_id = "mySubscription",
    tag = "subscriptions",
    summary = "The member's plan, status, renewal and the store's management link (SUB-4, SUB-16)",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = SubscriptionBody))
)]
pub(super) async fn my_subscription(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
) -> HttpResult<Json<SubscriptionBody>> {
    let s = cases.my_subscription(&member.user_id).await?;
    Ok(Json(SubscriptionBody::of(s)))
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;
    use crate::http::testcall::on;

    #[tokio::test]
    async fn my_subscription_http() {
        let h = Harness::new();
        let path = "/v1/subscriptions/me";
        assert_eq!(on(&h, "GET", path, None, None).await.0, 401);
        // FREE with nulls.
        let u = h.user();
        let (s, b) = on(&h, "GET", path, Some(&u), None).await;
        assert_eq!(s, 200);
        let sub = &b["subscription"];
        assert_eq!(sub["plan"], "FREE");
        for k in ["status", "expiresAt", "store", "managementUrl", "source"] {
            assert!(sub[k].is_null(), "{k}");
        }
        assert_eq!(
            (sub["willRenew"].clone(), sub["isTrial"].clone()),
            (false.into(), false.into())
        );
        // The store plan after a purchase.
        h.seed(
            &u,
            "APP_STORE",
            "o1",
            "ACTIVE",
            h.now() + chrono::Duration::days(3),
        );
        h.ent.invalidate(&u).await;
        let (s, b) = on(&h, "GET", path, Some(&u), None).await;
        assert_eq!(s, 200);
        let sub = &b["subscription"];
        assert_eq!(sub["plan"], "PREMIUM");
        assert_eq!(sub["status"], "ACTIVE");
        assert_eq!(sub["source"], "STORE");
        assert_eq!(sub["store"], "APP_STORE");
        assert_eq!(sub["willRenew"], true);
        assert!(
            sub["managementUrl"]
                .as_str()
                .unwrap()
                .starts_with("https://apps.apple.com")
        );
    }
}
