//! Keeps secrets out of logs (OBS-5): OTPs, tokens, private keys, mnemonics, full member
//! addresses in error text, raw bodies of auth routes.

/// Keys whose value is replaced by `[redacted]` in `key=value` / `key: value` text.
const SECRET_KEYS: &[&str] = &[
    "password",
    "passcode",
    "secret",
    "token",
    "otp",
    "code",
    "mnemonic",
    "seed",
    "private_key",
    "privatekey",
    "api_key",
    "apikey",
    "authorization",
];

/// True for routes whose request and response bodies are never logged (sign-in, OTP, tokens).
pub fn is_auth_route(path: &str) -> bool {
    path.starts_with("/v1/auth") || path.starts_with("/v1/admin/auth")
}

/// Shortens a wallet address to `0x1234…abcd`; other text is returned unchanged.
pub fn short_address(addr: &str) -> String {
    let n = addr.len();
    if n > 12 && addr.is_char_boundary(6) && addr.is_char_boundary(n - 4) {
        format!("{}…{}", &addr[..6], &addr[n - 4..])
    } else {
        addr.to_owned()
    }
}

fn is_hex(c: char) -> bool {
    c.is_ascii_hexdigit()
}

/// Scrubs free text before it is logged: `key=value` secrets, `Bearer` tokens, 64-hex keys and
/// full 0x addresses.
pub fn scrub(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let words: Vec<&str> = text.split(' ').collect();
    let mut after_bearer = false;
    for (i, word) in words.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        if after_bearer {
            after_bearer = false;
            out.push_str("[redacted]");
            continue;
        }
        if word.eq_ignore_ascii_case("bearer") {
            after_bearer = true;
            out.push_str(word);
            continue;
        }
        out.push_str(&scrub_word(word));
    }
    out
}

fn scrub_word(word: &str) -> String {
    if let Some(i) = word.find(['=', ':']) {
        let key = word[..i].trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
        if SECRET_KEYS.iter().any(|k| key.eq_ignore_ascii_case(k)) && i + 1 < word.len() {
            return format!("{}[redacted]", &word[..=i]);
        }
    }
    let core = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let hex = core.strip_prefix("0x").unwrap_or(core);
    if hex.len() >= 40 && hex.chars().all(is_hex) {
        // 40 hex is an address, 64 or more a key or hash: neither is logged in full
        return if hex.len() == 40 {
            word.replace(core, &short_address(core))
        } else {
            word.replace(core, "[redacted]")
        };
    }
    word.to_owned()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn key_values_are_masked() {
        assert_eq!(scrub("otp=123456 failed"), "otp=[redacted] failed");
        assert_eq!(scrub("bad password:hunter2"), "bad password:[redacted]");
        assert_eq!(scrub("Bearer abc.def.ghi"), "Bearer [redacted]");
        assert_eq!(scrub("order created"), "order created");
    }

    #[test]
    fn addresses_and_keys_are_shortened_or_masked() {
        let addr = format!("0x{}", "ab".repeat(20));
        assert_eq!(scrub(&format!("to {addr}.")), "to 0xabab…abab.");
        let key = "cd".repeat(32);
        assert_eq!(scrub(&format!("key 0x{key}")), "key [redacted]");
        assert_eq!(short_address("0x12"), "0x12");
    }

    #[test]
    fn auth_routes_are_flagged() {
        assert!(is_auth_route("/v1/auth/sign-in"));
        assert!(!is_auth_route("/v1/orders"));
    }
}
