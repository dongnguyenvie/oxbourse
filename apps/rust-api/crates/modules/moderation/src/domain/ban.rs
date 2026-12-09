//! The ban list's keyed hash (ACC-70, MOD-22): the list never holds a value, only
//! `HMAC-SHA256(BAN_LIST_SECRET, value)` in hex.

use oxb_infra_security::hmac_sha256_hex;

pub const KIND_EMAIL: &str = "EMAIL";
pub const KIND_PROVIDER_SUBJECT: &str = "PROVIDER_SUBJECT";
pub const KIND_PHONE: &str = "PHONE";

/// Characters of the hash shown to staff.
pub const HASH_PREFIX_LEN: usize = 12;

/// Trimmed, address part only, lower case; the input unchanged when it does not parse as an
/// address.
pub fn canonical_email(raw: &str) -> String {
    let t = raw.trim();
    // `Name <a@b>` form: the address between the angle brackets.
    let addr = match (t.rfind('<'), t.rfind('>')) {
        (Some(open), Some(close)) if open < close => &t[open + 1..close],
        _ => t,
    };
    addr.trim().to_lowercase()
}

/// The value as the hash takes it: an email is canonicalised, the rest is as given.
pub fn normalise(kind: &str, value: &str) -> String {
    if kind == KIND_EMAIL {
        canonical_email(value)
    } else {
        value.trim().to_owned()
    }
}

/// `HMAC-SHA256(secret, value)` in hex.
pub fn hash(secret: &[u8], value: &str) -> String {
    hmac_sha256_hex(secret, value.as_bytes())
}

/// The first [`HASH_PREFIX_LEN`] characters of a hash.
pub fn prefix(hash: &str) -> String {
    hash.chars().take(HASH_PREFIX_LEN).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ban_hash() {
        // RFC 4231 test case 2: HMAC-SHA256 in hex, the algorithm used for BAN_LIST_SECRET.
        let h = hash(b"Jefe", "what do ya want for nothing?");
        assert_eq!(
            h,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(prefix(&h), "5bdcc146bf60");
        assert_eq!(prefix(&h).len(), HASH_PREFIX_LEN);
        assert_eq!(prefix("abc"), "abc");
        // A different secret or value gives a different hash.
        assert_ne!(hash(b"other", "what do ya want for nothing?"), h);
        assert_ne!(hash(b"Jefe", "something else"), h);
    }

    #[test]
    fn email_canonical_form() {
        assert_eq!(canonical_email("  Foo@Example.COM "), "foo@example.com");
        assert_eq!(
            canonical_email("Foo Bar <Foo@Example.com>"),
            "foo@example.com"
        );
        assert_eq!(canonical_email("not an address"), "not an address");
        // Two spellings of one address hash alike; other kinds are only trimmed.
        let a = hash(b"k", &normalise(KIND_EMAIL, "A@B.com"));
        let b = hash(b"k", &normalise(KIND_EMAIL, " <a@b.com> "));
        assert_eq!(a, b);
        assert_eq!(normalise(KIND_PHONE, " +84 123 "), "+84 123");
        assert_eq!(normalise(KIND_PROVIDER_SUBJECT, " Sub "), "Sub");
    }
}
