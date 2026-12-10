//! `adminStartMmBot`: `POST /v1/admin/spot/mm-bot/start` (XAD-22).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};

use super::admin_get_mm_bot::MmBotResponse;
use super::schemas::meta;
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/admin/spot/mm-bot/start",
    operation_id = "adminStartMmBot",
    tag = "admin-spot",
    summary = "Start the market-maker bot: lower the kill switch",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = MmBotResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired)
)]
pub(super) async fn admin_start_mm_bot(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<MmBotResponse>> {
    let meta = meta(ctx);
    cases
        .require(
            &admin,
            &meta,
            "adminStartMmBot",
            PermissionKey::ExchangeMarketsWrite,
        )
        .await?;
    Ok(Json(
        cases
            .admin_start_mm_bot(&admin.admin_id, meta)
            .await?
            .into(),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/admin/spot/mm-bot/start answers its contract (XAD-22)"]
    fn admin_start_mm_bot_http() {}
}
