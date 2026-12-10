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
    use super::*;

    /// The mixed-case vectors of EIP-55.
    const VECTORS: [&str; 4] = [
        "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
        "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359",
        "0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB",
        "0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb",
    ];

    #[test]
    fn eip55_vectors() {
        for v in VECTORS {
            // a valid checksum is kept as it is
            assert_eq!(parse_address(v).as_deref(), Some(v), "{v}");
            // a single-case address carries no checksum: accepted, answered in EIP-55 form
            let lower = format!("0x{}", v[2..].to_lowercase());
            let upper = format!("0x{}", v[2..].to_uppercase());
            assert_eq!(parse_address(&lower).as_deref(), Some(v), "{lower}");
            assert_eq!(parse_address(&upper).as_deref(), Some(v), "{upper}");
        }
    }

    #[test]
    fn a_bad_checksum_and_malformed_addresses_are_refused() {
        // one letter of a valid vector with its case flipped
        let flipped = VECTORS[0].replacen("aA", "AA", 1);
        assert_eq!(parse_address(&flipped), None, "WAL-20: a wrong mixed case");
        for raw in [
            "5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
            "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAe",
            "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAedd",
            "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeg",
            "",
            "0x",
        ] {
            assert_eq!(parse_address(raw), None, "{raw:?}");
        }
    }

    #[test]
    fn the_zero_address_is_refused() {
        assert_eq!(parse_address(&format!("0x{}", "0".repeat(40))), None);
    }
}
