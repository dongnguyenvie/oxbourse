//! Entities and rules of the copytrading module (no IO): the lead trader requirements (CPY-1) and
//! the portfolio settings and their limits (CPY-3).

pub mod copy_wallet;
pub mod errors;
pub mod jobs;
pub mod lead_desk;
pub mod mirror;
pub mod profit_share;
pub mod stats;

/// The member's account is at least this many days old to apply (CPY-1).
pub const LEAD_MIN_ACCOUNT_AGE_DAYS: i64 = 30;
/// Closed futures trades needed to apply (CPY-1).
pub const LEAD_MIN_CLOSED_TRADES: i64 = 10;
/// `LEAD_MIN_BALANCE`: whole USDT the futures wallet holds to apply (CPY-1).
pub const LEAD_MIN_BALANCE: i64 = 100;

/// Nickname length in characters, after trimming.
pub const NICKNAME_MIN: usize = 3;
/// Nickname length in characters, after trimming.
pub const NICKNAME_MAX: usize = 32;
/// Bio length in characters.
pub const BIO_MAX: usize = 500;

/// The default `maxCopiers` of a new portfolio (CPY-3).
pub const DEFAULT_MAX_COPIERS: i32 = 100;
/// The default staff cap on `maxCopiers` (CPY-3).
pub const DEFAULT_STAFF_MAX_COPIERS: i32 = 1000;
/// The default profit share, in basis points: 10 % (CPY-3).
pub const DEFAULT_PROFIT_SHARE_BPS: i32 = 1000;
/// The largest profit share, in basis points: 20 % (CPY-3).
pub const MAX_PROFIT_SHARE_BPS: i32 = 2000;
/// Most symbols in `allowedSymbols`.
pub const SYMBOLS_MAX: usize = 200;

/// Who can join a portfolio (CPY-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// Listed and joinable by anyone.
    Public,
    /// Joinable only with the invite code.
    Private,
}

impl Visibility {
    /// The stored and wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
        }
    }

    /// The value of a stored string.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "public" => Some(Self::Public),
            "private" => Some(Self::Private),
            _ => None,
        }
    }
}

/// A nickname trimmed, 3 to 32 characters; `None` when it does not fit.
pub fn nickname(raw: &str) -> Option<String> {
    let s = raw.trim();
    let n = s.chars().count();
    ((NICKNAME_MIN..=NICKNAME_MAX).contains(&n)).then(|| s.to_owned())
}

/// A bio trimmed, at most 500 characters; `None` when too long.
pub fn bio(raw: &str) -> Option<String> {
    let s = raw.trim();
    (s.chars().count() <= BIO_MAX).then(|| s.to_owned())
}

/// A symbol as stored: 1 to 20 upper-case letters and digits.
pub fn symbol(raw: &str) -> Option<String> {
    let s = raw.trim().to_ascii_uppercase();
    (!s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(s)
}

/// An invite code for a private portfolio: 16 hex characters.
pub fn new_invite_code() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..16].to_owned()
}

/// What the requirements of CPY-1 find wrong with an applicant; empty when eligible.
pub fn unmet(age_days: i64, balance_units: i64, closed_trades: i64) -> Vec<&'static str> {
    let mut out = Vec::new();
    if age_days < LEAD_MIN_ACCOUNT_AGE_DAYS {
        out.push("account is younger than 30 days");
    }
    if balance_units < LEAD_MIN_BALANCE {
        out.push("futures wallet is below the minimum balance");
    }
    if closed_trades < LEAD_MIN_CLOSED_TRADES {
        out.push("fewer than 10 closed futures trades");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nickname_is_trimmed_and_bounded() {
        assert_eq!(nickname("  abc "), Some("abc".to_owned()));
        assert_eq!(nickname("ab"), None);
        assert_eq!(nickname(&"x".repeat(33)), None);
    }

    #[test]
    fn requirements() {
        assert!(unmet(30, 100, 10).is_empty());
        assert_eq!(unmet(29, 99, 9).len(), 3);
    }

    #[test]
    fn symbols_are_upper_case() {
        assert_eq!(symbol(" btcusdt "), Some("BTCUSDT".to_owned()));
        assert_eq!(symbol("BTC-USDT"), None);
    }
}
