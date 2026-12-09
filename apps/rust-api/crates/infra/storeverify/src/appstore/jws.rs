//! Apple compact JWS check: ES256, an x5c chain of leaf, intermediate and root where the root is
//! one of the configured roots, the Apple marker extensions, the chain signatures and validity at
//! `now`, then the payload signature.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use jsonwebtoken::{Algorithm, DecodingKey};
use serde::Deserialize;
use x509_parser::certificate::X509Certificate;
use x509_parser::prelude::FromDer;

/// Apple's marker extension of the leaf of a signed payload.
const OID_LEAF: &str = "1.2.840.113635.100.6.11.1";
/// Apple's marker extension of the WWDR intermediate.
const OID_INTERMEDIATE: &str = "1.2.840.113635.100.6.2.1";

#[derive(Deserialize)]
struct Header {
    #[serde(default)]
    alg: String,
    #[serde(default)]
    x5c: Vec<String>,
}

/// A root certificate as DER bytes (APP_STORE_ROOT_CERTS).
pub(super) type Root = Vec<u8>;

/// Checks `signed` and returns the payload bytes; the error says why it was rejected (logged).
pub(super) fn verify_jws(
    signed: &str,
    roots: &[Root],
    now: DateTime<Utc>,
) -> Result<Vec<u8>, String> {
    let parts: Vec<&str> = signed.split('.').collect();
    let [head, body, sig] = parts.as_slice() else {
        return Err("not a compact JWS".into());
    };
    let raw_header = URL_SAFE_NO_PAD
        .decode(head)
        .map_err(|e| format!("header: {e}"))?;
    let h: Header = serde_json::from_slice(&raw_header).map_err(|e| format!("header: {e}"))?;
    if h.alg != "ES256" || h.x5c.len() != 3 {
        return Err(format!(
            "unexpected alg {:?} or chain of {}",
            h.alg,
            h.x5c.len()
        ));
    }
    let ders = h
        .x5c
        .iter()
        .enumerate()
        .map(|(i, c)| STANDARD.decode(c).map_err(|e| format!("x5c[{i}]: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let chain = ders
        .iter()
        .enumerate()
        .map(|(i, der)| parse(der).map_err(|e| format!("x5c[{i}]: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let [leaf, intermediate, root] = chain.as_slice() else {
        return Err("chain of 3 expected".into());
    };
    if !roots.iter().any(|r| r.as_slice() == ders[2].as_slice()) {
        return Err("root certificate is not an Apple root".into());
    }
    if !has_extension(leaf, OID_LEAF) || !has_extension(intermediate, OID_INTERMEDIATE) {
        return Err("missing Apple certificate markers".into());
    }
    verify_chain(leaf, intermediate, root, now).map_err(|e| format!("chain: {e}"))?;
    let point = leaf.public_key().subject_public_key.data.as_ref();
    let message = format!("{head}.{body}");
    let ok = jsonwebtoken::crypto::verify(
        sig,
        message.as_bytes(),
        &DecodingKey::from_ec_der(point),
        Algorithm::ES256,
    )
    .map_err(|e| format!("signature: {e}"))?;
    if !ok {
        return Err("signature: does not match the leaf key".into());
    }
    URL_SAFE_NO_PAD
        .decode(body)
        .map_err(|e| format!("payload: {e}"))
}

fn parse(der: &[u8]) -> Result<X509Certificate<'_>, String> {
    match X509Certificate::from_der(der) {
        Ok(([], c)) => Ok(c),
        Ok(_) => Err("trailing data".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn has_extension(c: &X509Certificate<'_>, oid: &str) -> bool {
    c.extensions().iter().any(|e| e.oid.to_id_string() == oid)
}

/// Verifies the leaf with the root pool and the intermediate: names chain, issuers are CAs, every
/// certificate is valid at `now`, each one is signed by the next (the root by itself). Key usages
/// are not restricted.
fn verify_chain(
    leaf: &X509Certificate<'_>,
    intermediate: &X509Certificate<'_>,
    root: &X509Certificate<'_>,
    now: DateTime<Utc>,
) -> Result<(), String> {
    let at = now.timestamp();
    for (name, c) in [
        ("leaf", leaf),
        ("intermediate", intermediate),
        ("root", root),
    ] {
        let v = c.validity();
        if at < v.not_before.timestamp() || at > v.not_after.timestamp() {
            return Err(format!("{name} certificate expired or not yet valid"));
        }
    }
    if !intermediate.is_ca() || !root.is_ca() {
        return Err("issuer is not a CA".into());
    }
    if leaf.issuer() != intermediate.subject() || intermediate.issuer() != root.subject() {
        return Err("issuer names do not chain".into());
    }
    leaf.verify_signature(Some(intermediate.public_key()))
        .map_err(|e| format!("leaf: {e}"))?;
    intermediate
        .verify_signature(Some(root.public_key()))
        .map_err(|e| format!("intermediate: {e}"))?;
    Ok(())
}

/// Decodes the APP_STORE_ROOT_CERTS values (DER, base64).
pub(super) fn parse_roots(values: &[String]) -> Result<Vec<Root>, String> {
    let mut roots = Vec::new();
    for v in values.iter().map(|v| v.trim()).filter(|v| !v.is_empty()) {
        let der = STANDARD
            .decode(v)
            .map_err(|e| format!("APP_STORE_ROOT_CERTS: {e}"))?;
        parse(&der).map_err(|e| format!("APP_STORE_ROOT_CERTS: {e}"))?;
        roots.push(der);
    }
    Ok(roots)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::testkit::{INTER, LEAF, LEAF_NO_MARKER, OTHER_ROOT, ROOT, sign_apple};
    use serde_json::json;

    fn roots() -> Vec<Root> {
        parse_roots(&[ROOT.to_owned()]).unwrap()
    }

    fn sample() -> serde_json::Value {
        json!({ "transactionId": "1000000000000001", "productId": "bp_premium_1m" })
    }

    #[test]
    fn recorded_jws_verifies() {
        let signed = sign_apple(&sample(), &[LEAF, INTER, ROOT]);
        let raw = verify_jws(&signed, &roots(), Utc::now()).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&raw).unwrap(),
            sample()
        );
    }

    #[test]
    fn tampered_jws_rejected() {
        let now = Utc::now();
        // A root that is not configured.
        let signed = sign_apple(&sample(), &[LEAF, INTER, OTHER_ROOT]);
        assert!(
            verify_jws(&signed, &roots(), now)
                .unwrap_err()
                .contains("not an Apple root")
        );
        // Configured roots do not include the chain's root.
        let signed = sign_apple(&sample(), &[LEAF, INTER, ROOT]);
        let other = parse_roots(&[OTHER_ROOT.to_owned()]).unwrap();
        assert!(verify_jws(&signed, &other, now).is_err());
        // A leaf without Apple's marker extension.
        let signed = sign_apple(&sample(), &[LEAF_NO_MARKER, INTER, ROOT]);
        assert!(
            verify_jws(&signed, &roots(), now)
                .unwrap_err()
                .contains("markers")
        );
        // A chain of two.
        let signed = sign_apple(&sample(), &[LEAF, INTER]);
        assert!(verify_jws(&signed, &roots(), now).is_err());
        // A wrong alg.
        let good = sign_apple(&sample(), &[LEAF, INTER, ROOT]);
        let mut parts: Vec<String> = good.split('.').map(str::to_owned).collect();
        let mut header: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(&parts[0]).unwrap()).unwrap();
        header["alg"] = json!("HS256");
        parts[0] = URL_SAFE_NO_PAD.encode(header.to_string());
        assert!(
            verify_jws(&parts.join("."), &roots(), now)
                .unwrap_err()
                .contains("alg")
        );
        // A tampered payload keeps the header and signature but no longer verifies.
        let good = sign_apple(&sample(), &[LEAF, INTER, ROOT]);
        let mut parts: Vec<String> = good.split('.').map(str::to_owned).collect();
        parts[1] = URL_SAFE_NO_PAD.encode(json!({ "transactionId": "forged" }).to_string());
        assert!(
            verify_jws(&parts.join("."), &roots(), now)
                .unwrap_err()
                .contains("signature")
        );
        // Not a compact JWS.
        for bad in ["", "a.b", "a.b.c.d", "a.b.c"] {
            assert!(verify_jws(bad, &roots(), now).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn expired_chain_rejected() {
        let signed = sign_apple(&sample(), &[LEAF, INTER, ROOT]);
        // The fixture leaf is valid for 10 years.
        let later = Utc::now() + chrono::Duration::days(365 * 11);
        assert!(
            verify_jws(&signed, &roots(), later)
                .unwrap_err()
                .contains("expired")
        );
        // Before the certificates exist.
        let earlier = Utc::now() - chrono::Duration::days(365);
        assert!(
            verify_jws(&signed, &roots(), earlier)
                .unwrap_err()
                .contains("expired")
        );
    }

    #[test]
    fn roots_must_be_certificates() {
        assert!(parse_roots(&["not base64!".into()]).is_err());
        assert!(parse_roots(&["AAAA".into()]).is_err());
        assert!(parse_roots(&["  ".into()]).unwrap().is_empty());
    }
}
