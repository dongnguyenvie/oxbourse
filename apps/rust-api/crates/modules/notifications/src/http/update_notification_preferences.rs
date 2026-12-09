//! `updateNotificationPreferences`: `PATCH /v1/notification-preferences` (NTF-13).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::NotificationPreferencesOutputBody;
use crate::app::UseCases;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateNotificationPreferencesInputBody {
    #[serde(default)]
    #[schema(nullable = false)]
    new_message: Option<bool>,
}

#[utoipa::path(
    patch,
    path = "/notification-preferences",
    operation_id = "updateNotificationPreferences",
    tag = "notifications",
    summary = "Change push toggles",
    request_body = UpdateNotificationPreferencesInputBody,
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = NotificationPreferencesOutputBody))
)]
pub(super) async fn update_notification_preferences(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    Json(body): Json<UpdateNotificationPreferencesInputBody>,
) -> HttpResult<Json<NotificationPreferencesOutputBody>> {
    let p = cases
        .update_notification_preferences(&m.user_id, body.new_message)
        .await?;
    Ok(Json(p.into()))
}
