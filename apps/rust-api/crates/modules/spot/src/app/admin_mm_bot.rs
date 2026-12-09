//! `adminGetMmBot`, `adminStartMmBot`, `adminStopMmBot` (XAD-22): the market-maker bot's status,
//! inventory and kill switch.

use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::PageInput;
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use super::{Meta, MmSettings, UseCases};
use crate::domain::Side;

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
    /// The bot's settings (`MM_*`), its kill switch, and its net position per market from the
    /// member's fills.
    ///
    /// # Errors
    /// A database error.
    pub async fn admin_get_mm_bot(&self) -> Result<AdminMmBot, AppError> {
        let settings = self.mm.settings();
        let mut inventory = Vec::new();
        if let Some(member) = settings.member_id {
            for symbol in &settings.symbols {
                inventory.push(MmInventory {
                    symbol: symbol.clone(),
                    net_base: self.mm_net(member, symbol).await?.normalize().to_string(),
                });
            }
        }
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
                    let _ = tx.rollback().await;
                    return Err(e);
                }
            }
        }
        self.admin_get_mm_bot().await
    }

    async fn mm_net(&self, member: Uuid, symbol: &str) -> Result<Decimal, AppError> {
        let mut net = Decimal::ZERO;
        let mut input = PageInput {
            first: 100,
            after: None,
        };
        loop {
            let page = self
                .list_spot_my_trades(member, Some(symbol), &input)
                .await?;
            for t in &page.data {
                let q: Decimal = t.quantity.parse().unwrap_or_default();
                if t.side == Side::Buy.as_str() {
                    net += q;
                } else {
                    net -= q;
                }
            }
            if !page.page_info.has_next_page {
                return Ok(net);
            }
            input.after = page.page_info.end_cursor;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: the kill switch is audited once per change (XAD-22)"]
    fn admin_mm_bot_rules() {}
}
