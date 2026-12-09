//! `notificationPreferences`: `GET /v1/notification-preferences` (NTF-13).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::schemas::NotificationPreferencesResponse;
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/notification-preferences",
    operation_id = "notificationPreferences",
    tag = "notifications",
    summary = "Push toggles per notification type",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = NotificationPreferencesResponse), oxb_kernel_http::openapi::Unauthorized)
)]
pub(super) async fn notification_preferences(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
) -> HttpResult<Json<NotificationPreferencesResponse>> {
    let p = cases.notification_preferences(&m.user_id).await?;
    Ok(Json(p.into()))
}
