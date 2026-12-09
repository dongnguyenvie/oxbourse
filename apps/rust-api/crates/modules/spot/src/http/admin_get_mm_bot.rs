//! `adminGetMmBot`: `GET /v1/admin/spot/mm-bot` (XAD-22); its `MmBot` body is also the answer of
//! the start and stop operations.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::meta;
use crate::app::{AdminMmBot, UseCases};

// The net base position of the bot on one market.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = MmBotInventory)]
pub(super) struct MmInventoryBody {
    symbol: String,
    /// Bought minus sold, base units
    net_base: String,
}

// The market-maker bot: whether it is configured, whether the kill switch is raised, its member
// and markets, and its inventory.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = MmBot)]
pub(super) struct MmBotBody {
    /// `MM_ENABLED`
    enabled: bool,
    /// The kill switch is raised: the bot has cancelled everything and stays out
    killed: bool,
    /// Quoting now: enabled and not killed
    running: bool,
    #[schema(format = Uuid, required = true)]
    member_id: Option<String>,
    symbols: Vec<String>,
    inventory: Vec<MmInventoryBody>,
}

// The bot answer (ENG-60): `{ mmBot }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = MmBotResponse)]
pub(super) struct MmBotResponse {
    mm_bot: MmBotBody,
}

impl From<AdminMmBot> for MmBotResponse {
    fn from(b: AdminMmBot) -> Self {
        Self { mm_bot: b.into() }
    }
}

impl From<AdminMmBot> for MmBotBody {
    fn from(b: AdminMmBot) -> Self {
        Self {
            enabled: b.settings.enabled,
            killed: b.settings.killed,
            running: b.settings.enabled && !b.settings.killed,
            member_id: b.settings.member_id.map(|m| m.to_string()),
            symbols: b.settings.symbols,
            inventory: b
                .inventory
                .into_iter()
                .map(|i| MmInventoryBody {
                    symbol: i.symbol,
                    net_base: i.net_base,
                })
                .collect(),
        }
    }
}

#[utoipa::path(
    get,
    path = "/admin/spot/mm-bot",
    operation_id = "adminGetMmBot",
    tag = "admin-spot",
    summary = "The market-maker bot: status and inventory",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = MmBotResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired)
)]
pub(super) async fn admin_get_mm_bot(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<MmBotResponse>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminGetMmBot",
            PermissionKey::ExchangeMarketsWrite,
        )
        .await?;
    Ok(Json(cases.admin_get_mm_bot().await?.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/spot/mm-bot answers its contract (XAD-22)"]
    fn admin_get_mm_bot_http() {}
}
