//! The parameters of a compat request: the query string and a form body, percent-decoded, and the
//! typed reads (XAP-30, XAP-36).

use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::{DateTime, TimeZone, Utc};
use rust_decimal::Decimal;

use super::error::Fail;

/// The parameters of one request by name.
#[derive(Debug, Default)]
pub struct Params(BTreeMap<String, String>);

fn decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len()
                && hex(bytes[i + 1]).is_some()
                && hex(bytes[i + 2]).is_some() =>
            {
                out.push(hex(bytes[i + 1]).unwrap_or(0) * 16 + hex(bytes[i + 2]).unwrap_or(0));
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

impl Params {
    /// The pairs of `query` and then of `body` (a form body); a later one wins.
    pub fn parse(query: &str, body: &str) -> Self {
        let mut map = BTreeMap::new();
        for pair in query.split('&').chain(body.split('&')) {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            map.insert(decode(k), decode(v));
        }
        Self(map)
    }

    /// A parameter, absent when empty.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0
            .get(name)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// A mandatory parameter (`-1102`).
    pub fn req(&self, name: &str) -> Result<&str, Fail> {
        self.get(name).ok_or_else(|| Fail::missing(name))
    }

    /// An optional whole number (`-1100` when malformed).
    pub fn int(&self, name: &str) -> Result<Option<i64>, Fail> {
        self.get(name)
            .map(|v| v.parse::<i64>().map_err(|_| Fail::illegal(name)))
            .transpose()
    }

    /// An optional positive decimal.
    pub fn decimal(&self, name: &str) -> Result<Option<Decimal>, Fail> {
        self.get(name)
            .map(|v| match Decimal::from_str(v) {
                Ok(d) if d > Decimal::ZERO => Ok(d),
                _ => Err(Fail::illegal(name)),
            })
            .transpose()
    }

    /// An optional time in milliseconds since the epoch.
    pub fn time(&self, name: &str) -> Result<Option<DateTime<Utc>>, Fail> {
        Ok(self
            .int(name)?
            .and_then(|ms| Utc.timestamp_millis_opt(ms).single()))
    }

    /// An optional `limit`, defaulting to `default` and capped at `max`.
    pub fn limit(&self, default: i64, max: i64) -> Result<i64, Fail> {
        let n = self.int("limit")?.unwrap_or(default);
        if n < 1 {
            return Err(Fail::illegal("limit"));
        }
        Ok(n.min(max))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: compat params decode and typed reads (XAP-30, XAP-36)"]
    fn params() {}
}
