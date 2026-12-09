//! Settlement rules (BIN-12, BIN-14, BIN-23): the result of a round from its prices, and what each
//! order receives. Pure: the use case reads the rows and posts what these functions decide.

use oxb_kernel_money::{Amount, Decimal, Rounding};
use uuid::Uuid;

pub use super::orders::POOL_ACCOUNT;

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
    use std::str::FromStr;

    use oxb_kernel_money::{Amount, Decimal};

    use super::*;
    use crate::domain::orders::{potential_payout, rate_ten_thousandths};

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn amt(minor: i128) -> Amount {
        Amount::from_minor(minor)
    }

    /// BIN-17 settlement table: every round result against both sides, the payout of a winner
    /// floored against the member (EXC-11), ties and void rounds refunded (EXC-96, BIN-14).
    #[test]
    fn settle_order_table() {
        use OrderSide::{Down, Up};
        use OrderStatus::{Lost, Tie, Void, Won};
        #[rustfmt::skip]
        let table: &[(RoundResult, OrderSide, i128, &str, OrderStatus, i128)] = &[
            // result,            side, stake,        rate,     status, payout
            (RoundResult::Up,     Up,   1_000_000,    "0.85",   Won,    1_850_000),
            (RoundResult::Up,     Down, 1_000_000,    "0.85",   Lost,   0),
            (RoundResult::Down,   Down, 1_000_000,    "0.85",   Won,    1_850_000),
            (RoundResult::Down,   Up,   1_000_000,    "0.85",   Lost,   0),
            (RoundResult::Tie,    Up,   1_000_000,    "0.85",   Tie,    1_000_000),
            (RoundResult::Tie,    Down, 1_000_000,    "0.85",   Tie,    1_000_000),
            (RoundResult::Void,   Up,   1_000_000,    "0.85",   Void,   1_000_000),
            (RoundResult::Void,   Down, 1_000_000,    "0.85",   Void,   1_000_000),
            // rounding (EXC-11): floor(stake × rate), never more than the exact value
            (RoundResult::Up,     Up,   1,            "0.85",   Won,    1),
            (RoundResult::Up,     Up,   3,            "0.85",   Won,    5),
            (RoundResult::Up,     Up,   7,            "0.85",   Won,    12),
            (RoundResult::Down,   Down, 99,           "0.85",   Won,    183),
            (RoundResult::Up,     Up,   1_234_567,    "0.85",   Won,    2_283_948),
            (RoundResult::Up,     Up,   1_000_001,    "0.8333", Won,    1_833_301),
            (RoundResult::Up,     Up,   9_999,        "0.0001", Won,    9_999),
            (RoundResult::Up,     Up,   10_000,       "0.0001", Won,    10_001),
            (RoundResult::Up,     Up,   123,          "1",      Won,    246),
            (RoundResult::Up,     Up,   1_000_000_000,"0.85",   Won,    1_850_000_000),
            // the database returns the rate as numeric(6,4) text
            (RoundResult::Up,     Up,   3,            "0.8500", Won,    5),
            // a refund never rounds: the exact stake comes back
            (RoundResult::Tie,    Up,   7,            "0.8333", Tie,    7),
            (RoundResult::Void,   Down, 7,            "0.8333", Void,   7),
        ];
        for &(result, side, stake, rate, status, payout) in table {
            let got = settle_order(result, side, amt(stake), dec(rate)).unwrap();
            assert_eq!(
                got,
                OrderSettlement {
                    status,
                    payout: amt(payout)
                },
                "{result:?} {side:?} stake {stake} rate {rate}"
            );
        }
    }

    /// A payout too large for an amount is an error, never a wrapped value.
    #[test]
    fn settle_order_overflow_is_an_error() {
        let got = settle_order(RoundResult::Up, OrderSide::Up, amt(i128::MAX), dec("0.85"));
        assert!(got.is_err());
    }

    /// The payout of settlement equals the potential payout the exposure check counted (BIN-22):
    /// both are `stake + floor(stake × rate)`, one computed on `Decimal`, the other on integer
    /// ten-thousandths. A deterministic sweep over stakes and every rate step of numeric(6,4).
    #[test]
    fn winner_payout_matches_potential_payout() {
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..20_000 {
            let stake = i128::from(next() % 2_000_000_000) + 1;
            let ten_thousandths = i128::from(next() % 10_000) + 1;
            let rate = Decimal::from_i128_with_scale(ten_thousandths, 4);
            let text = format!("{rate:.4}");
            assert_eq!(rate_ten_thousandths(&text), Some(ten_thousandths), "{text}");
            let won = settle_order(RoundResult::Up, OrderSide::Up, amt(stake), rate).unwrap();
            assert_eq!(
                Some(won.payout.minor()),
                potential_payout(stake, ten_thousandths),
                "stake {stake} rate {text}"
            );
            // floored: the gain is at most the exact product and less than one minor unit under it
            let gain = won.payout.minor() - stake;
            assert!(gain * 10_000 <= stake * ten_thousandths);
            assert!((gain + 1) * 10_000 > stake * ten_thousandths);
        }
    }

    #[test]
    fn round_result_compares_close_with_open() {
        let (a, b) = (Some(dec("64000.10")), Some(dec("64000.1000")));
        assert_eq!(
            round_result(false, a, Some(dec("64000.11"))),
            RoundResult::Up
        );
        assert_eq!(
            round_result(false, a, Some(dec("64000.09"))),
            RoundResult::Down
        );
        // equal values at another scale are a tie (EXC-96)
        assert_eq!(round_result(false, a, b), RoundResult::Tie);
        assert_eq!(
            round_result(
                false,
                Some(dec("0.000000000000000001")),
                Some(dec("0.000000000000000002"))
            ),
            RoundResult::Up
        );
    }

    #[test]
    fn round_result_void() {
        let p = Some(dec("1"));
        assert_eq!(round_result(true, p, p), RoundResult::Void);
        assert_eq!(round_result(true, None, None), RoundResult::Void);
        assert_eq!(round_result(false, None, p), RoundResult::Void);
        assert_eq!(round_result(false, p, None), RoundResult::Void);
        assert_eq!(round_result(false, None, None), RoundResult::Void);
    }

    #[test]
    fn payout_key_and_quote_asset() {
        let (r, o) = (uuid::Uuid::nil(), uuid::Uuid::max());
        assert_eq!(
            payout_key(r, o),
            format!("binary:{r}:{o}"),
            "binary:<roundId>:<orderId> (LED-20)"
        );
        assert_eq!(quote_asset("BTC-USDT-1M"), Some("USDT"));
        assert_eq!(quote_asset("ETH-USDT-5M"), Some("USDT"));
        assert_eq!(quote_asset("BTC-USDT"), None);
        assert_eq!(quote_asset("BTC--1M"), None);
        assert_eq!(OrderSide::parse("up"), Some(OrderSide::Up));
        assert_eq!(OrderSide::parse("down"), Some(OrderSide::Down));
        assert_eq!(OrderSide::parse("UP"), None);
    }
}
