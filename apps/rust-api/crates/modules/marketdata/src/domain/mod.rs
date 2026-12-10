//! Entities and rules of the marketdata module (no IO): candle intervals and their UTC-aligned
//! buckets (MKD-10), the candle shape (MKD-11).

pub mod errors;

/// What a candle series is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Index ticks (MKD-4): the series of a binary symbol, volume 0.
    Index,
    /// Public trades of a spot or perp symbol.
    Market,
}

impl Kind {
    /// The stored and wire name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Index => "index",
            Self::Market => "market",
        }
    }

    /// Parses the wire name.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "index" => Some(Self::Index),
            "market" => Some(Self::Market),
            _ => None,
        }
    }
}

/// A candle interval (MKD-10); every bucket starts at a multiple of its length on the UTC epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interval {
    S15,
    M1,
    M5,
    M15,
    H1,
    H4,
    D1,
}

impl Interval {
    /// Every interval, shortest first.
    pub const ALL: [Interval; 7] = [
        Self::S15,
        Self::M1,
        Self::M5,
        Self::M15,
        Self::H1,
        Self::H4,
        Self::D1,
    ];

    /// The stored and wire name (`15s` … `1d`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::S15 => "15s",
            Self::M1 => "1m",
            Self::M5 => "5m",
            Self::M15 => "15m",
            Self::H1 => "1h",
            Self::H4 => "4h",
            Self::D1 => "1d",
        }
    }

    /// Parses the wire name.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.as_str() == s)
    }

    /// Length in milliseconds.
    #[must_use]
    pub fn millis(self) -> i64 {
        match self {
            Self::S15 => 15_000,
            Self::M1 => 60_000,
            Self::M5 => 300_000,
            Self::M15 => 900_000,
            Self::H1 => 3_600_000,
            Self::H4 => 14_400_000,
            Self::D1 => 86_400_000,
        }
    }

    /// The start of the bucket holding `ts_ms` (UTC-aligned, floor also for negative times).
    #[must_use]
    pub fn bucket(self, ts_ms: i64) -> i64 {
        ts_ms.div_euclid(self.millis()) * self.millis()
    }
}

/// One candle as the chart reads it (MKD-11): `time` in whole UTC seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Candle {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

impl Candle {
    /// The candle as the `data` of a `candles.<symbol>.<interval>` or
    /// `candles.index.<symbol>.<interval>` frame and as an item of the REST `candles` answer
    /// (MKD-25).
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "time": self.time, "open": self.open, "high": self.high,
            "low": self.low, "close": self.close, "volume": self.volume,
        })
    }
}

/// A decimal string as the engine and the index write it: digits with an optional fraction.
#[must_use]
pub fn is_decimal(s: &str) -> bool {
    let (int, frac) = s
        .split_once('.')
        .map_or((s, Some("0")), |(a, b)| (a, Some(b)));
    !int.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && frac.is_some_and(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

/// A symbol: 1–32 of `A-Z0-9` (MKD-20).
#[must_use]
pub fn is_symbol(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// The most candles one `candles` call returns.
pub const MAX_CANDLES: i64 = 1500;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_parse_and_round_trip() {
        for i in Interval::ALL {
            assert_eq!(Interval::parse(i.as_str()), Some(i));
        }
        for bad in ["", "2m", "1M", "1w", "60s", " 1m"] {
            assert_eq!(Interval::parse(bad), None, "{bad:?}");
        }
        assert_eq!(Kind::parse("index"), Some(Kind::Index));
        assert_eq!(Kind::parse("market"), Some(Kind::Market));
        assert_eq!(Kind::parse("Index"), None);
    }

    #[test]
    fn buckets_are_utc_aligned() {
        // 2026-12-09 15:21:42.123 UTC.
        let ts = 1_796_829_702_123_i64;
        for i in Interval::ALL {
            let b = i.bucket(ts);
            assert_eq!(b % i.millis(), 0, "{}", i.as_str());
            assert!(b <= ts && ts < b + i.millis(), "{}", i.as_str());
        }
        assert_eq!(Interval::S15.bucket(29_999), 15_000);
        assert_eq!(Interval::M1.bucket(60_000), 60_000);
        assert_eq!(Interval::M1.bucket(119_999), 60_000);
        assert_eq!(Interval::D1.bucket(86_399_999), 0);
        assert_eq!(Interval::H4.bucket(14_400_000 * 3 + 5), 14_400_000 * 3);
        // Floor also before the epoch.
        assert_eq!(Interval::M1.bucket(-1), -60_000);
    }

    #[test]
    fn symbols_and_decimals() {
        assert!(is_symbol("BTCUSDT") && is_symbol("A") && is_symbol(&"A".repeat(32)));
        assert!(!is_symbol("") && !is_symbol(&"A".repeat(33)));
        assert!(!is_symbol("btcusdt") && !is_symbol("BTC-USDT") && !is_symbol("BTC USDT"));
        for ok in ["1", "0", "64000.10", "0.00000001"] {
            assert!(is_decimal(ok), "{ok}");
        }
        for bad in ["", ".5", "5.", "-1", "1e5", "1,5", "1.2.3", "abc", " 1"] {
            assert!(!is_decimal(bad), "{bad:?}");
        }
    }
}
