//! Settlement rules (BIN-12, BIN-14, BIN-21): the result of a round from its prices, and what each
//! order receives. Pure: the use case reads the rows and posts what these functions decide.

use oxb_kernel_money::{Amount, Decimal, Rounding};
use uuid::Uuid;

/// The system account the stakes go to and the payouts come from (LED-1, BIN-10, BIN-12), in the
/// order's book (PAP-7), wallet `binary`, sub-balance `available`.
pub const POOL_ACCOUNT: &str = "binary_pool";

/// The side of an order (Postgres enum `binary_side`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSide {
    /// Bets the close is above the open.
    Up,
    /// Bets the close is below the open.
    Down,
}

impl OrderSide {
    /// The side of a database value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "up" => Some(OrderSide::Up),
            "down" => Some(OrderSide::Down),
            _ => None,
        }
    }
}

/// The status of an order (BIN-18, Postgres enum `binary_order_status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus {
    /// Accepted, not settled.
    Open,
    /// On the winning side: stake plus the payout.
    Won,
    /// On the losing side: the stake stays in the pool.
    Lost,
    /// Close equals open: the stake is refunded (EXC-96).
    Tie,
    /// The round is void: the stake is refunded (BIN-14).
    Void,
}

impl OrderStatus {
    /// The database value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            OrderStatus::Open => "open",
            OrderStatus::Won => "won",
            OrderStatus::Lost => "lost",
            OrderStatus::Tie => "tie",
            OrderStatus::Void => "void",
        }
    }
}

/// How a round ended (BIN-12, BIN-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundResult {
    /// Close > open.
    Up,
    /// Close < open.
    Down,
    /// Close == open: every stake is refunded.
    Tie,
    /// No valid price at lock or settle: every stake is refunded.
    Void,
}

/// The result of a round: `void` when the round is void or a price is missing, else the
/// comparison of the close price with the open price.
#[must_use]
pub fn round_result(void: bool, open: Option<Decimal>, close: Option<Decimal>) -> RoundResult {
    match (void, open, close) {
        (false, Some(open), Some(close)) => match close.cmp(&open) {
            std::cmp::Ordering::Greater => RoundResult::Up,
            std::cmp::Ordering::Less => RoundResult::Down,
            std::cmp::Ordering::Equal => RoundResult::Tie,
        },
        _ => RoundResult::Void,
    }
}

/// What one order receives at settlement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSettlement {
    /// The order's final status.
    pub status: OrderStatus,
    /// Minor units credited from the pool to the member; zero for a loser, which posts no entry.
    pub payout: Amount,
}

/// Settles an order of `stake` on `side` at the order's `payout_rate` (BIN-12): a winner gets
/// `stake + floor(stake × payout_rate)` (rounded against the member, EXC-11), a tie or a void round
/// refunds the stake, a loser gets nothing.
///
/// # Errors
/// [`oxb_kernel_money::MoneyError`] when the payout leaves the range of an amount.
pub fn settle_order(
    result: RoundResult,
    side: OrderSide,
    stake: Amount,
    payout_rate: Decimal,
) -> Result<OrderSettlement, oxb_kernel_money::MoneyError> {
    let settled = match (result, side) {
        (RoundResult::Void, _) => OrderSettlement {
            status: OrderStatus::Void,
            payout: stake,
        },
        (RoundResult::Tie, _) => OrderSettlement {
            status: OrderStatus::Tie,
            payout: stake,
        },
        (RoundResult::Up, OrderSide::Up) | (RoundResult::Down, OrderSide::Down) => {
            let gain = stake.mul_rate(payout_rate, Rounding::AGAINST_MEMBER_CREDIT)?;
            OrderSettlement {
                status: OrderStatus::Won,
                payout: stake.checked_add(gain.amount)?,
            }
        }
        (RoundResult::Up, OrderSide::Down) | (RoundResult::Down, OrderSide::Up) => {
            OrderSettlement {
                status: OrderStatus::Lost,
                payout: Amount::ZERO,
            }
        }
    };
    Ok(settled)
}

/// The ledger key of an order's settlement entry: `binary:<roundId>:<orderId>` (BIN-12, LED-20).
#[must_use]
pub fn payout_key(round_id: Uuid, order_id: Uuid) -> String {
    format!("binary:{round_id}:{order_id}")
}

/// The quote asset of a binary symbol code (`BTC-USDT-1M` → `USDT`): stakes and payouts are in it
/// (BIN-18).
#[must_use]
pub fn quote_asset(symbol_code: &str) -> Option<&str> {
    let mut parts = symbol_code.split('-');
    let (_base, quote) = (parts.next()?, parts.next()?);
    parts.next()?;
    (!quote.is_empty()).then_some(quote)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: settlement table: win, lose, tie, void and floor rounding (BIN-17)"]
    fn settle_order_table() {}

    #[test]
    #[ignore = "test ticket: round_result is void without both prices"]
    fn round_result_void() {}
}
