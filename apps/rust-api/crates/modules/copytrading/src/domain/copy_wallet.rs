//! The copy wallet and its controls (CPY-10..CPY-14): modes, bounds and the validation of what a
//! copier sets. No IO.

use oxb_kernel_core::FieldError;

/// The ledger system account that holds a copy wallet's funds no position holds (CPY-16):
/// `copy:<walletId>` of the futures wallet; the wallet's futures account is keyed by its id.
pub fn funds_account(wallet: uuid::Uuid) -> String {
    format!("copy:{wallet}")
}

/// The idempotency-key prefix of the market closes of a copy wallet's positions (CPY-14,
/// CPY-28): `copy-close:<walletId>:<symbol>:<size>:<attempt>`.
pub const CLOSE_KEY_PREFIX: &str = "copy-close";

/// A copier follows at most this many portfolios at once (CPY-10).
pub const MAX_FOLLOWS: i64 = 10;
/// The largest leverage override (CPY-12); the symbol tier caps it again at mirroring (RSK-50).
pub const MAX_LEVERAGE: i32 = 125;
/// The largest take-profit, in basis points of the position's margin (CPY-13).
pub const MAX_TAKE_PROFIT_BPS: i32 = 100_000;
/// The largest stop-loss and max-loss stop, in basis points (CPY-13).
pub const MAX_LOSS_BPS: i32 = 10_000;

/// How mirrored orders are sized (CPY-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyMode {
    /// Each mirrored order uses a fixed margin.
    FixedAmount,
    /// Size = lead size × copy-wallet equity / lead-portfolio equity.
    FixedRatio,
}

impl CopyMode {
    /// The stored and wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FixedAmount => "fixed_amount",
            Self::FixedRatio => "fixed_ratio",
        }
    }

    /// The value of a stored string.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "fixed_amount" => Some(Self::FixedAmount),
            "fixed_ratio" => Some(Self::FixedRatio),
            _ => None,
        }
    }
}

/// The state of a copy wallet (CPY-10, CPY-13, CPY-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletStatus {
    /// Mirrored.
    Active,
    /// The max loss stop hit: positions closed, copying stopped.
    Stopped,
    /// Unfollowed with the positions being closed; the funds return after.
    Unfollowing,
    /// Unfollowed with positions left open as the copier's own, no longer mirrored.
    Detached,
    /// The funds returned.
    Closed,
}

impl WalletStatus {
    /// The stored and wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Stopped => "stopped",
            Self::Unfollowing => "unfollowing",
            Self::Detached => "detached",
            Self::Closed => "closed",
        }
    }

    /// The value of a stored string.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "stopped" => Some(Self::Stopped),
            "unfollowing" => Some(Self::Unfollowing),
            "detached" => Some(Self::Detached),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// The controls of a copy wallet as the copier sets them (CPY-11..CPY-13); 0 is off, and 0
/// leverage follows the lead's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Controls {
    pub mode: CopyMode,
    /// Minor units of USDT; present exactly in `fixed_amount` mode.
    pub fixed_margin: Option<i64>,
    pub leverage: i32,
    pub take_profit_bps: i32,
    pub stop_loss_bps: i32,
    pub max_loss_bps: i32,
}

impl Controls {
    /// What is wrong with the controls; empty when valid. `prefix` is the location of the body.
    pub fn problems(&self, prefix: &str) -> Vec<FieldError> {
        let mut bad = Vec::new();
        let at = |f: &str| format!("{prefix}.{f}");
        match (self.mode, self.fixed_margin) {
            (CopyMode::FixedAmount, Some(m)) if m > 0 => {}
            (CopyMode::FixedAmount, _) => bad.push(FieldError::new(
                at("fixedMargin"),
                "expected an amount > 0 in fixed_amount mode",
            )),
            (CopyMode::FixedRatio, Some(_)) => bad.push(FieldError::new(
                at("fixedMargin"),
                "expected no fixedMargin in fixed_ratio mode",
            )),
            (CopyMode::FixedRatio, None) => {}
        }
        if !(0..=MAX_LEVERAGE).contains(&self.leverage) {
            bad.push(FieldError::new(
                at("leverage"),
                "expected 0 (the lead's) to 125",
            ));
        }
        if !(0..=MAX_TAKE_PROFIT_BPS).contains(&self.take_profit_bps) {
            bad.push(FieldError::new(at("takeProfitBps"), "expected 0 to 100000"));
        }
        if !(0..=MAX_LOSS_BPS).contains(&self.stop_loss_bps) {
            bad.push(FieldError::new(at("stopLossBps"), "expected 0 to 10000"));
        }
        if !(0..=MAX_LOSS_BPS).contains(&self.max_loss_bps) {
            bad.push(FieldError::new(at("maxLossBps"), "expected 0 to 10000"));
        }
        bad
    }
}

/// What a copy wallet is worth and has earned (CPY-76), in minor units of USDT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Performance {
    /// Free funds + position margin + unrealized PnL at the marks.
    pub equity: i128,
    /// Realized PnL net of fees, funding and the profit shares paid; `None` once the wallet is
    /// closed (its funds went back to the copier).
    pub realized_pnl: Option<i128>,
    /// Return on `invested` in basis points, rounded toward zero; `None` without a realized PnL or
    /// with nothing invested.
    pub roi_bps: Option<i64>,
}

/// The performance of a wallet from its funds (CPY-76). `free` is the funds no position holds,
/// `margin` what open orders and positions hold, `unrealized` the open PnL at the marks and
/// `invested` the net amount put in. Equity is after the profit shares paid (they left the wallet,
/// CPY-31), so realized PnL = equity − invested − unrealized is net of fees, funding and shares,
/// and ROI = (equity − invested) ÷ invested.
pub fn performance(
    free: i128,
    margin: i128,
    unrealized: i128,
    invested: i64,
    closed: bool,
) -> Performance {
    if closed {
        return Performance {
            equity: 0,
            realized_pnl: None,
            roi_bps: None,
        };
    }
    let equity = free.saturating_add(margin).saturating_add(unrealized);
    let net = equity.saturating_sub(i128::from(invested));
    let realized = net.saturating_sub(unrealized);
    let roi_bps = (invested > 0)
        .then(|| net.saturating_mul(10_000) / i128::from(invested))
        .map(|r| i64::try_from(r).unwrap_or(if r < 0 { i64::MIN } else { i64::MAX }));
    Performance {
        equity,
        realized_pnl: Some(realized),
        roi_bps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equity_is_free_plus_margin_plus_unrealized() {
        let p = performance(600, 300, 50, 1000, false);
        assert_eq!(p.equity, 950);
        assert_eq!(p.realized_pnl, Some(-100));
        assert_eq!(p.roi_bps, Some(-500));
    }

    #[test]
    fn realized_excludes_the_unrealized_part() {
        let p = performance(1_200, 400, -100, 1_000, false);
        assert_eq!(p.equity, 1_500);
        assert_eq!(p.realized_pnl, Some(600));
        assert_eq!(p.roi_bps, Some(5_000));
    }

    #[test]
    fn roi_truncates_toward_zero() {
        assert_eq!(performance(1_003, 0, 0, 3, false).roi_bps, Some(3_333_333));
        assert_eq!(performance(1, 0, 0, 3, false).roi_bps, Some(-6_666));
    }

    #[test]
    fn no_roi_without_invested() {
        assert_eq!(performance(10, 0, 0, 0, false).roi_bps, None);
    }

    #[test]
    fn closed_wallet_has_no_funds_and_no_pnl() {
        let p = performance(5, 5, 5, 1_000, true);
        assert_eq!((p.equity, p.realized_pnl, p.roi_bps), (0, None, None));
    }

    #[test]
    fn extremes_do_not_overflow() {
        let p = performance(i128::MAX, i128::MAX, i128::MAX, 1, false);
        assert_eq!(p.roi_bps, Some(i64::MAX));
    }

    fn base() -> Controls {
        Controls {
            mode: CopyMode::FixedRatio,
            fixed_margin: None,
            leverage: 0,
            take_profit_bps: 0,
            stop_loss_bps: 0,
            max_loss_bps: 0,
        }
    }

    #[test]
    fn fixed_margin_goes_with_fixed_amount() {
        assert!(base().problems("body").is_empty());
        let amount = Controls {
            mode: CopyMode::FixedAmount,
            ..base()
        };
        assert_eq!(amount.problems("body").len(), 1);
        let ok = Controls {
            fixed_margin: Some(5),
            ..amount
        };
        assert!(ok.problems("body").is_empty());
        let both = Controls {
            fixed_margin: Some(5),
            ..base()
        };
        assert_eq!(both.problems("body").len(), 1);
    }

    #[test]
    fn bounds() {
        let c = Controls {
            leverage: 126,
            stop_loss_bps: 10_001,
            ..base()
        };
        assert_eq!(c.problems("body").len(), 2);
    }
}
