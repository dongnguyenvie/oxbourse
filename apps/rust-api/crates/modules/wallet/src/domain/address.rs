//! EVM addresses and their EIP-55 checksum (WAL-20).

use sha3::{Digest, Keccak256};

/// The EIP-55 form of 20 address bytes: `0x` + hex, a letter upper-cased when the matching
/// nibble of `keccak256(lowercase hex)` is ≥ 8.
pub fn checksum_address(bytes: &[u8; 20]) -> String {
    let lower: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let hash = Keccak256::digest(lower.as_bytes());
    let mut out = String::with_capacity(42);
    out.push_str("0x");
    for (i, c) in lower.chars().enumerate() {
        let byte = hash[i / 2];
        let nibble = if i % 2 == 0 { byte >> 4 } else { byte & 0x0f };
        if c.is_ascii_alphabetic() && nibble >= 8 {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Checks a destination address (WAL-20) and returns its EIP-55 form: `0x` + 40 hex digits; a
/// mixed-case address must carry a valid EIP-55 checksum, an all-lower or all-upper one carries
/// none and is accepted; the zero address is refused. `None` when the address is refused.
pub fn parse_address(raw: &str) -> Option<String> {
    let hex = raw.strip_prefix("0x")?;
    if hex.len() != 40 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0u8; 20];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    if bytes == [0u8; 20] {
        return None;
    }
    let checksummed = checksum_address(&bytes);
    let has_lower = hex.bytes().any(|b| b.is_ascii_lowercase());
    let has_upper = hex.bytes().any(|b| b.is_ascii_uppercase());
    if has_lower && has_upper && checksummed.get(2..) != Some(hex) {
        return None;
    }
    Some(checksummed)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: EIP-55 vectors (mixed case valid / invalid, single case, zero address)"]
    fn eip55_vectors() {}
}
