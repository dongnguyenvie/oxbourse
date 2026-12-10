//! The realtime side of the module (BIN-16, BIN-25, XAP-20, XAP-21, MKD-20): `binary.round.<SYMBOL>`,
//! a public stream with every change of a round's status, prices and stake totals, and
//! `binary.order`, the private event of a member's order when it is placed and when it is settled. Sent after the commit; a
//! failed send is logged, never an error of the use case: a client refetches over REST.

use serde_json::{Value, json};
use uuid::Uuid;

use super::{OrderView, RoundView, UseCases};
use oxb_infra_realtime::Envelope;

/// The type of the private order event (XAP-20).
pub const ORDER_EVENT: &str = "binary.order";

/// The prefix of the public round streams: `binary.round.BTCUSDT1M` for `BTC-USDT-1M` (MKD-20).
pub const ROUND_EVENT: &str = "binary.round";

/// The public stream of a symbol's rounds: its code without separators, `binary.round.BTCUSDT1M`.
#[must_use]
pub fn round_stream(symbol_code: &str) -> String {
    let symbol: String = symbol_code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    format!("{ROUND_EVENT}.{symbol}")
}

/// The wire shape of a round: the item of `listBinaryRounds` and the data of `binary.round`.
#[must_use]
pub fn round_json(r: &RoundView) -> Value {
    json!({
        "id": r.id.to_string(),
        "symbol": r.symbol_code,
        "status": r.status,
        "opensAt": r.opens_at,
        "locksAt": r.locks_at,
        "settlesAt": r.settles_at,
        "payoutRate": r.payout_rate,
        "openPrice": r.open_price,
        "openTickId": r.open_tick_id,
        "closePrice": r.close_price,
        "closeTickId": r.close_tick_id,
        "upStake": r.up_stake,
        "downStake": r.down_stake,
    })
}

/// The wire shape of an order: the item of `listMyBinaryOrders` and the data of `binary.order`
/// (without the member's id).
#[must_use]
pub fn order_json(o: &OrderView) -> Value {
    json!({
        "id": o.id.to_string(),
        "symbol": o.symbol_code,
        "roundId": o.round_id.to_string(),
        "side": o.side.to_ascii_uppercase(),
        "stake": o.stake,
        "payoutRate": o.payout_rate,
        "status": o.status,
        "payout": o.payout,
        "book": o.book,
        "createdAt": o.created_at,
        "settledAt": o.settled_at,
        "roundStatus": o.round_status,
        "locksAt": o.locks_at,
        "settlesAt": o.settles_at,
        "openPrice": o.open_price,
        "closePrice": o.close_price,
    })
}

impl UseCases {
    /// Sends the current state of round `id` on its symbol's stream.
    pub(super) async fn publish_round(&self, id: Uuid) {
        let round = match self.views.round(self.db.conn(), id).await {
            Ok(Some(r)) => r,
            Ok(None) => return,
            Err(e) => {
                tracing::warn!(round = %id, error = %e, "binary: round event not read");
                return;
            }
        };
        let stream = round_stream(&round.symbol_code);
        if let Err(e) = self
            .streams
            .send_to_stream(&stream, &round_json(&round))
            .await
        {
            tracing::warn!(round = %id, error = %e, "binary: round event not sent");
        }
    }

    /// Sends the current state of order `id` to its member as `binary.order` with `seq`, the
    /// member's counter taken when the order changed (XAP-21).
    pub(super) async fn publish_order(&self, id: Uuid, seq: i64) {
        let order = match self.views.order(self.db.conn(), id).await {
            Ok(Some(o)) => o,
            Ok(None) => return,
            Err(e) => {
                tracing::warn!(order = %id, error = %e, "binary: order event not read");
                return;
            }
        };
        let mut data = order_json(&order);
        if let Some(map) = data.as_object_mut() {
            map.insert("seq".to_owned(), json!(seq));
        }
        let sent = match Envelope::new(ORDER_EVENT, &data) {
            Ok(envelope) => {
                self.realtime
                    .send_to_user(&order.user_id.to_string(), &envelope)
                    .await
            }
            Err(e) => Err(e),
        };
        if let Err(e) = sent {
            tracing::warn!(order = %id, error = %e, "binary: order event not sent");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_stream_strips_separators() {
        assert_eq!(round_stream("BTC-USDT-1M"), "binary.round.BTCUSDT1M");
        assert_eq!(round_stream("eth-usdt-5m"), "binary.round.ETHUSDT5M");
        assert_eq!(ROUND_EVENT, "binary.round");
    }
}
