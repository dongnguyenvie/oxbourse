//! One request to the module router, for the http tests.

use std::sync::Arc;

use crate::app::UseCases;
use crate::app::testing::Harness;

/// The router under `/v1` (as `oxb_app` nests it) called with bearer `token` (a member id, or
/// `<role>:<adminId>` for staff); the status and the JSON body.
pub async fn call(
    cases: Arc<UseCases>,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<serde_json::Value>,
) -> (u16, serde_json::Value) {
    use tower::ServiceExt;
    let (router, _) = oxb_kernel_http::OpenApiRouter::new()
        .nest("/v1", super::router(cases))
        .split_for_parts();
    let mut req = axum::http::Request::builder().method(method).uri(path);
    if let Some(t) = token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    let req = match body {
        Some(b) => req
            .header("content-type", "application/json")
            .body(axum::body::Body::from(b.to_string())),
        None => req.body(axum::body::Body::empty()),
    }
    .unwrap();
    let res = router.oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

/// [`call`] on the harness use cases.
pub async fn on(
    h: &Harness,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<serde_json::Value>,
) -> (u16, serde_json::Value) {
    call(h.cases.clone(), method, path, token, body).await
}

/// A staff token of `role`.
pub fn staff(role: &str) -> String {
    format!("{role}:{}", oxb_kernel_core::ids::new_string())
}

/// A staff account of `role` with an email: the bearer token and the admin id.
pub fn admin(h: &Harness, role: &str, email: &str) -> (String, String) {
    let id = h.staffer(email);
    (format!("{role}:{id}"), id)
}
