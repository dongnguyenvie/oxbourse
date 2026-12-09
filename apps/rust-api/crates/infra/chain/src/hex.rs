//! Minimal `0x` hex helpers for JSON-RPC values.

use crate::ChainError;

fn bad(what: &str, s: &str) -> ChainError {
    ChainError::Malformed(format!("{what}: `{s}`"))
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Bytes of a `0x` hex string of any even length.
pub fn decode(s: &str) -> Result<Vec<u8>, ChainError> {
    let body = s.strip_prefix("0x").ok_or_else(|| bad("missing 0x", s))?;
    if body.len() % 2 != 0 {
        return Err(bad("odd hex length", s));
    }
    body.as_bytes()
        .chunks(2)
        .map(|p| match (nibble(p[0]), nibble(p[1])) {
            (Some(h), Some(l)) => Ok(h << 4 | l),
            _ => Err(bad("not hex", s)),
        })
        .collect()
}

/// Fixed-size bytes of a `0x` hex string.
pub fn decode_fixed<const N: usize>(s: &str) -> Result<[u8; N], ChainError> {
    decode(s)?
        .try_into()
        .map_err(|_| bad("wrong byte length", s))
}

/// Lowercase `0x` hex of bytes.
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(2 + bytes.len() * 2);
    out.push_str("0x");
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// A JSON-RPC quantity (`0x1a`).
pub fn quantity(s: &str) -> Result<u64, ChainError> {
    let body = s.strip_prefix("0x").ok_or_else(|| bad("missing 0x", s))?;
    u64::from_str_radix(body, 16).map_err(|_| bad("bad quantity", s))
}

/// Big-endian bytes (at most 16 significant) as an amount.
pub fn amount(bytes: &[u8]) -> Result<u128, ChainError> {
    let split = bytes.len().saturating_sub(16);
    if bytes[..split].iter().any(|b| *b != 0) {
        return Err(ChainError::Malformed("amount over 128 bits".into()));
    }
    Ok(bytes[split..]
        .iter()
        .fold(0u128, |acc, b| acc << 8 | u128::from(*b)))
}
