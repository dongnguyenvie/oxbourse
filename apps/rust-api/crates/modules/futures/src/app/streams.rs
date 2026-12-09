//! The private streams of the futures module (XAP-20, XAP-21, FUT-17): `orders`, `trades` and
//! `positions` frames to the member's sockets. Each message takes the member's next private
//! sequence in the transaction that made the change, and is sent once that transaction committed;
//! a client that sees a gap refetches over REST. A send failure is logged, never retried (the
//! socket closes and the client refetches, ENG-37). The frame shapes are documented by
//! `crate::http::streams`.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use oxb_infra_realtime::{Envelope, Sender};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use serde::Serialize;
use uuid::Uuid;

use super::{FuturesOrder, FuturesPosition};
use crate::infra;

/// The stream of order changes.
pub const ORDERS: &str = "orders";
/// The stream of the member's fills.
pub const TRADES: &str = "trades";
/// The stream of position changes.
pub const POSITIONS: &str = "positions";

// An order change on the private `orders` stream (FUT-17). Decimals are strings.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderUpdate {
    /// The member's private message sequence (XAP-21)
    pub seq: i64,
    /// `futures`
    pub product: &'static str,
    /// The engine order id, as digits
    pub order_id: String,
    pub symbol: String,
    pub client_order_id: Option<String>,
    /// `buy` or `sell`
    pub side: String,
    /// `limit`, `market`, `stop_market`, `stop_limit`, `take_profit` or `stop_loss`
    #[serde(rename = "type")]
    pub order_type: String,
    pub price: Option<String>,
    pub quantity: String,
    pub reduce_only: bool,
    pub executed_quantity: String,
    /// `untriggered`, `pending`, `new`, `partially_filled`, `filled`, `canceled`, `expired` or
    /// `rejected`
    pub status: String,
    pub reject_reason: Option<String>,
    /// The trigger price of a conditional order (FUT-18)
    pub stop_price: Option<String>,
    /// `mark` or `last`, a conditional order only
    pub working_type: Option<String>,
    pub close_position: bool,
    /// The order a TP/SL is attached to, as digits (FUT-8)
    pub parent_order_id: Option<String>,
    pub updated_at: DateTime<Utc>,
}

// A fill of the member on the private `trades` stream (FUT-17).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeUpdate {
    /// The member's private message sequence (XAP-21)
    pub seq: i64,
    /// `futures`
    pub product: &'static str,
    /// The trade id, as digits
    pub trade_id: String,
    pub symbol: String,
    /// The member's order, as digits
    pub order_id: String,
    pub side: String,
    pub is_maker: bool,
    pub price: String,
    pub quantity: String,
    /// The member's fee, settle asset
    pub fee: String,
    /// The realized `PnL` of the fill, settle asset
    pub realized_pnl: String,
}

// A position change on the private `positions` stream (FUT-17).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionUpdate {
    /// The member's private message sequence (XAP-21)
    pub seq: i64,
    pub symbol: String,
    /// `long`, `short` or `flat`
    pub direction: String,
    pub quantity: String,
    pub entry_price: Option<String>,
    pub margin: String,
    pub leverage: u32,
    pub realized_pnl: String,
    pub updated_at: DateTime<Utc>,
    /// `both` (one-way), `long` or `short` (hedge mode, RSK-53)
    pub position_side: &'static str,
}

/// Messages of one transaction, each with its member's sequence, sent after the commit.
#[derive(Default)]
pub struct Outbox {
    messages: Vec<(Uuid, Envelope)>,
}

impl Outbox {
    async fn seq(tx: &mut Tx<'_>, member: Uuid) -> Result<i64, AppError> {
        Ok(infra::next_stream_seq(tx, member).await?)
    }

    fn push<T: Serialize>(&mut self, member: Uuid, kind: &str, data: &T) -> Result<(), AppError> {
        let envelope = Envelope::new(kind, data).map_err(AppError::internal)?;
        self.messages.push((member, envelope));
        Ok(())
    }

    /// Queues an `orders` frame of `order`.
    pub async fn order(&mut self, tx: &mut Tx<'_>, order: &FuturesOrder) -> Result<(), AppError> {
        let seq = Self::seq(tx, order.member_id).await?;
        self.push(
            order.member_id,
            ORDERS,
            &OrderUpdate {
                seq,
                product: "futures",
                order_id: order.id.to_string(),
                symbol: order.symbol.clone(),
                client_order_id: order.client_order_id.clone(),
                side: order.side.clone(),
                order_type: order.order_type.clone(),
                price: order.price.clone(),
                quantity: order.quantity.clone(),
                reduce_only: order.reduce_only,
                executed_quantity: order.executed_quantity.clone(),
                status: order.status.as_str().to_owned(),
                reject_reason: order.reject_reason.clone(),
                stop_price: order.stop_price.clone(),
                working_type: order.working_type.clone(),
                close_position: order.close_position,
                parent_order_id: order.parent_order_id.map(|id| id.to_string()),
                updated_at: order.updated_at,
            },
        )
    }

    /// Queues a `trades` frame.
    pub async fn trade(
        &mut self,
        tx: &mut Tx<'_>,
        member: Uuid,
        mut update: TradeUpdate,
    ) -> Result<(), AppError> {
        update.seq = Self::seq(tx, member).await?;
        self.push(member, TRADES, &update)
    }

    /// Queues a `positions` frame of `position`.
    pub async fn position(
        &mut self,
        tx: &mut Tx<'_>,
        member: Uuid,
        position: &FuturesPosition,
    ) -> Result<(), AppError> {
        let seq = Self::seq(tx, member).await?;
        self.push(
            member,
            POSITIONS,
            &PositionUpdate {
                seq,
                symbol: position.symbol.clone(),
                direction: position.direction.to_owned(),
                quantity: position.quantity.clone(),
                entry_price: position.entry_price.clone(),
                margin: position.margin.clone(),
                leverage: position.leverage,
                realized_pnl: position.realized_pnl.clone(),
                updated_at: position.updated_at,
                position_side: position.position_side.as_str(),
            },
        )
    }

    /// Sends the queued frames; call after the commit.
    pub async fn send(self, realtime: &Arc<dyn Sender>) {
        for (member, envelope) in self.messages {
            if let Err(e) = realtime.send_to_user(&member.to_string(), &envelope).await {
                tracing::warn!(member_id = %member, kind = %envelope.kind, error = %e, "futures stream: send failed");
            }
        }
    }
}
