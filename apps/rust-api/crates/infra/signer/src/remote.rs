//! The `remote` driver of `oxb_infra_signer`: HTTP to an external signer or KMS that holds the keys
//! (WAL-30, SEC-5). Requests are signed: `x-signer-timestamp` (unix seconds) and
//! `x-signer-signature` = hex HMAC-SHA256 of `<timestamp>.<body>` with `SIGNER_REMOTE_SECRET`, a
//! request credential, not key material. mTLS, when wanted, sits in front (a proxy or the KMS
//! endpoint itself).
//!
//! - `POST <url>/v1/address` `{ "key": "hot" | "deposit/<i>" }` → `{ "address": "0x…" }`
//! - `POST <url>/v1/sign` `{ "key", "chainId", "nonce", "maxPriorityFeePerGas", "maxFeePerGas",
//!   "gasLimit", "to", "value", "data", "signingHash", "audit": { "purpose", "reference", "amount",
//!   "destination", "approvedBy" } }` (integers as decimal strings, bytes as `0x` hex) →
//!   `{ "yParity": 0 | 1, "r": "0x…", "s": "0x…" }`
//!
//! The driver assembles the raw transaction itself and checks the signature recovers to the key's
//! address over the transaction it sent, so a faulty or hostile answer never becomes a signed
//! transaction for something else.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use aws_lc_rs::hmac;
use serde::{Deserialize, Serialize};

use crate::tx::{signed_raw, signing_hash};
use crate::types::{from_hex, to_hex};
use crate::{
    Address, KeyRef, Result, SignRequest, SignedTx, Signer, SignerError, audit, ensure_chain_id,
};

/// Where the external signer is and how requests are signed.
#[derive(Clone)]
pub struct RemoteOptions {
    /// Base URL, e.g. `https://signer.internal:8443`.
    pub url: String,
    /// HMAC key of the request signature.
    pub secret: Vec<u8>,
    /// Per-request timeout.
    pub timeout: Duration,
}

impl std::fmt::Debug for RemoteOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteOptions")
            .field("url", &self.url)
            .field("secret", &"<redacted>")
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// Client of an external signer.
#[derive(Debug, Clone)]
pub struct RemoteSigner {
    base: String,
    key: hmac::Key,
    http: reqwest::Client,
}

impl RemoteSigner {
    /// Builds the client; fails when the URL or secret is unusable.
    pub fn new(opts: RemoteOptions) -> Result<Self> {
        if opts.secret.is_empty() {
            return Err(SignerError::Backend(
                "remote signer needs a request secret".into(),
            ));
        }
        let http = reqwest::Client::builder()
            .timeout(opts.timeout)
            .build()
            .map_err(|e| SignerError::Backend(format!("http client: {e}")))?;
        Ok(Self {
            base: opts.url.trim_end_matches('/').to_string(),
            key: hmac::Key::new(hmac::HMAC_SHA256, &opts.secret),
            http,
        })
    }

    async fn post<B: Serialize, R: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<R> {
        let body = serde_json::to_vec(body)
            .map_err(|e| SignerError::Backend(format!("encode request: {e}")))?;
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
            .to_string();
        let mut signed = Vec::with_capacity(ts.len() + 1 + body.len());
        signed.extend_from_slice(ts.as_bytes());
        signed.push(b'.');
        signed.extend_from_slice(&body);
        let sig = to_hex(hmac::sign(&self.key, &signed).as_ref());
        let resp = self
            .http
            .post(format!("{}{path}", self.base))
            .header("content-type", "application/json")
            .header("x-signer-timestamp", ts)
            .header("x-signer-signature", sig)
            .body(body)
            .send()
            .await
            .map_err(|e| SignerError::Backend(format!("{path}: {e}")))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(SignerError::Backend(format!("{path}: status {status}")));
        }
        resp.json::<R>()
            .await
            .map_err(|e| SignerError::Backend(format!("{path}: decode answer: {e}")))
    }
}

#[derive(Serialize)]
struct AddressBody {
    key: String,
}

#[derive(Deserialize)]
struct AddressAnswer {
    address: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuditBody<'a> {
    purpose: &'static str,
    reference: &'a str,
    amount: &'a str,
    destination: String,
    approved_by: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SignBody<'a> {
    key: String,
    chain_id: String,
    nonce: String,
    max_priority_fee_per_gas: String,
    max_fee_per_gas: String,
    gas_limit: String,
    to: String,
    value: String,
    data: String,
    signing_hash: String,
    audit: AuditBody<'a>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignAnswer {
    y_parity: u8,
    r: String,
    s: String,
}

fn word(name: &str, hex: &str) -> Result<[u8; 32]> {
    let b = from_hex(hex).map_err(|e| SignerError::Backend(format!("{name}: {e}")))?;
    if b.len() > 32 {
        return Err(SignerError::Backend(format!(
            "{name}: longer than 32 bytes"
        )));
    }
    let mut out = [0u8; 32];
    out[32 - b.len()..].copy_from_slice(&b);
    Ok(out)
}

#[async_trait]
impl Signer for RemoteSigner {
    fn driver(&self) -> &'static str {
        "remote"
    }

    async fn address(&self, key: KeyRef) -> Result<Address> {
        let a: AddressAnswer = self
            .post(
                "/v1/address",
                &AddressBody {
                    key: key.to_string(),
                },
            )
            .await?;
        a.address
            .parse()
            .map_err(|e| SignerError::Backend(format!("address: {e}")))
    }

    async fn sign(&self, req: &SignRequest) -> Result<SignedTx> {
        ensure_chain_id(req.tx.chain_id)?;
        audit(self.driver(), req);
        let from = self.address(req.key).await?;
        let tx = &req.tx;
        let body = SignBody {
            key: req.key.to_string(),
            chain_id: tx.chain_id.to_string(),
            nonce: tx.nonce.to_string(),
            max_priority_fee_per_gas: tx.max_priority_fee_per_gas.to_string(),
            max_fee_per_gas: tx.max_fee_per_gas.to_string(),
            gas_limit: tx.gas_limit.to_string(),
            to: tx.to.to_string(),
            value: tx.value.to_string(),
            data: to_hex(&tx.data),
            signing_hash: to_hex(&signing_hash(tx)),
            audit: AuditBody {
                purpose: req.audit.purpose.as_str(),
                reference: &req.audit.reference,
                amount: &req.audit.amount,
                destination: req.audit.destination.to_string(),
                approved_by: req.audit.approved_by.as_deref(),
            },
        };
        let ans: SignAnswer = self.post("/v1/sign", &body).await?;
        let y_parity = match ans.y_parity {
            0 => false,
            1 => true,
            v => return Err(SignerError::Backend(format!("yParity {v} is not 0 or 1"))),
        };
        signed_raw(tx, y_parity, &word("r", &ans.r)?, &word("s", &ans.s)?, from)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};

    use k256::ecdsa::SigningKey;
    use serde_json::{Value, json};

    use super::*;
    use crate::tx::address_of;

    const SECRET: &[u8] = b"stub-request-secret-stub-request";

    /// A stub of the external signer on a key made at run time: it checks the request signature
    /// and answers `/v1/address` and `/v1/sign` as the module doc describes.
    fn stub() -> (String, Address) {
        let mut bytes = [0u8; 32];
        aws_lc_rs::rand::fill(&mut bytes).unwrap();
        let key = SigningKey::from_slice(&bytes).unwrap();
        let address = address_of(key.verifying_key());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let Ok(conn) = conn else { continue };
                serve(conn, &key, address);
            }
        });
        (url, address)
    }

    fn serve(mut conn: TcpStream, key: &SigningKey, address: Address) {
        let mut reader = BufReader::new(conn.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let path = line.split(' ').nth(1).unwrap_or("").to_owned();
        let (mut len, mut ts, mut sig) = (0usize, String::new(), String::new());
        loop {
            let mut h = String::new();
            reader.read_line(&mut h).unwrap();
            let h = h.trim_end();
            if h.is_empty() {
                break;
            }
            let (name, value) = h.split_once(':').unwrap();
            let value = value.trim().to_owned();
            match name.to_ascii_lowercase().as_str() {
                "content-length" => len = value.parse().unwrap(),
                "x-signer-timestamp" => ts = value,
                "x-signer-signature" => sig = value,
                _ => {}
            }
        }
        let mut body = vec![0u8; len];
        reader.read_exact(&mut body).unwrap();
        let mut signed = format!("{ts}.").into_bytes();
        signed.extend_from_slice(&body);
        let expected =
            to_hex(hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, SECRET), &signed).as_ref());
        let (status, answer) = if sig != expected {
            ("401 Unauthorized", json!({}))
        } else {
            let req: Value = serde_json::from_slice(&body).unwrap();
            match path.as_str() {
                "/v1/address" => ("200 OK", json!({"address": address.to_string()})),
                "/v1/sign" => {
                    let hash = from_hex(req["signingHash"].as_str().unwrap()).unwrap();
                    let (mut sig, mut recid) = key.sign_prehash_recoverable(&hash).unwrap();
                    if let Some(low) = sig.normalize_s() {
                        sig = low;
                        recid =
                            k256::ecdsa::RecoveryId::new(!recid.is_y_odd(), recid.is_x_reduced());
                    }
                    let r: [u8; 32] = sig.r().to_bytes().into();
                    let s: [u8; 32] = sig.s().to_bytes().into();
                    (
                        "200 OK",
                        json!({"yParity": u8::from(recid.is_y_odd()), "r": to_hex(&r), "s": to_hex(&s)}),
                    )
                }
                _ => ("404 Not Found", json!({})),
            }
        };
        let body = answer.to_string();
        write!(
            conn,
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    }

    fn remote(url: String, secret: &[u8]) -> RemoteSigner {
        RemoteSigner::new(RemoteOptions {
            url,
            secret: secret.to_vec(),
            timeout: Duration::from_secs(5),
        })
        .unwrap()
    }

    #[tokio::test]
    async fn remote_contract() {
        let (url, address) = stub();
        let signer = remote(url, SECRET);
        assert_eq!(signer.address(KeyRef::Hot).await.unwrap(), address);
        crate::contract::suite(&signer).await;
    }

    #[tokio::test]
    async fn remote_refuses_an_unsigned_answer_and_an_empty_secret() {
        let (url, _) = stub();
        let wrong = remote(url, b"another-secret-another-secret-12");
        assert!(matches!(
            wrong.address(KeyRef::Hot).await,
            Err(SignerError::Backend(_))
        ));
        assert!(
            RemoteSigner::new(RemoteOptions {
                url: "http://127.0.0.1:1".into(),
                secret: Vec::new(),
                timeout: Duration::from_secs(1),
            })
            .is_err()
        );
    }
}
