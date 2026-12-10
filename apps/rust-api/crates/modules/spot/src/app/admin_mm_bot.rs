//! `adminGetMmBot`, `adminStartMmBot`, `adminStopMmBot` (XAD-22): the market-maker bot's status,
//! inventory and kill switch.

use oxb_kernel_core::AppError;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use super::{Meta, MmSettings, UseCases};
use crate::infra;

/// The audit entity of the bot.
pub const AUDIT_ENTITY_MM_BOT: &str = "MmBot";
/// The audit action of a stop.
pub const AUDIT_ACTION_MM_STOP: &str = "mm_bot.stop";
/// The audit action of a start.
pub const AUDIT_ACTION_MM_START: &str = "mm_bot.start";

/// The net base position of the bot on one market.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmInventory {
    pub symbol: String,
    /// Bought minus sold, base units as decimal text.
    pub net_base: String,
}

/// The status `adminGetMmBot` answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminMmBot {
    pub settings: MmSettings,
    pub inventory: Vec<MmInventory>,
}

impl UseCases {
    /// The bot's settings (`MM_*`), its kill switch, and its net position per market: spot from
    /// the member's fills, perps from its positions.
    ///
    /// # Errors
    /// A database error.
    pub async fn admin_get_mm_bot(&self) -> Result<AdminMmBot, AppError> {
        let settings = self.mm.settings();
        let inventory = match settings.member_id {
            Some(member) => self.mm_inventory(member, &settings.symbols).await?,
            None => Vec::new(),
        };
        Ok(AdminMmBot {
            settings,
            inventory,
        })
    }

    /// Stops the bot: raises the kill switch, so it cancels everything and stays out (PAP-12). A
    /// repeat is a no-op.
    ///
    /// # Errors
    /// The switch cannot be written; a database error.
    pub async fn admin_stop_mm_bot(
        &self,
        actor_id: &str,
        meta: Meta,
    ) -> Result<AdminMmBot, AppError> {
        self.mm_switch(actor_id, true, AUDIT_ACTION_MM_STOP, meta)
            .await
    }

    /// Starts the bot again: lowers the kill switch. A repeat is a no-op.
    ///
    /// # Errors
    /// The switch cannot be written; a database error.
    pub async fn admin_start_mm_bot(
        &self,
        actor_id: &str,
        meta: Meta,
    ) -> Result<AdminMmBot, AppError> {
        self.mm_switch(actor_id, false, AUDIT_ACTION_MM_START, meta)
            .await
    }

    async fn mm_switch(
        &self,
        actor_id: &str,
        killed: bool,
        action: &str,
        meta: Meta,
    ) -> Result<AdminMmBot, AppError> {
        let before = self.mm.settings();
        if before.killed != killed {
            self.mm.set_killed(killed).await?;
            let mut tx = self.db.begin().await.map_err(AppError::internal)?;
            let r = self
                .record(
                    &mut tx,
                    actor_id,
                    action,
                    AUDIT_ENTITY_MM_BOT,
                    "system:mm",
                    Some(json!({ "killed": before.killed })),
                    Some(json!({ "killed": killed })),
                    &meta,
                )
                .await;
            match r {
                Ok(()) => tx.commit().await.map_err(AppError::internal)?,
                Err(e) => {
                    return Err(e);
                }
            }
        }
        self.admin_get_mm_bot().await
    }

    /// The net position of `member` on each of `symbols`, in their order, from one aggregate
    /// query for spot and the perp positions; a market without one is 0, and a sum that is not a
    /// decimal is an error, never 0.
    async fn mm_inventory(
        &self,
        member: Uuid,
        symbols: &[String],
    ) -> Result<Vec<MmInventory>, AppError> {
        let mut sums = infra::net_base(self.db.conn(), member, symbols).await?;
        sums.extend(self.mm.perp_inventory(member).await?);
        symbols
            .iter()
            .map(|symbol| {
                let net = match sums.iter().find(|(s, _)| s == symbol) {
                    Some((_, text)) => Decimal::from_str_exact(text).map_err(|e| {
                        AppError::internal(format!("mm bot inventory of {symbol}: {text}: {e}"))
                    })?,
                    None => Decimal::ZERO,
                };
                Ok(MmInventory {
                    symbol: symbol.clone(),
                    net_base: net.normalize().to_string(),
                })
            })
            .collect()
    }
}

// Tested through the router in `crates/app/tests/operations_http.rs`
// (`staff_switch_the_market_maker_and_the_faucet`, OXB-15.37, XAD-22, ENG-444).
