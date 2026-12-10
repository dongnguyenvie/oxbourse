//! SES events through SNS, verification (MKT-20, ENG-568): the SNS signature is checked against the
//! AWS signing certificate, the topic must be in `SES_SNS_TOPIC_ARNS`, and the certificate URL must
//! be an SNS host over https. The certificate fetch is bounded (timeout, no redirect, 64 KiB) and
//! cached by URL.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use aws_lc_rs::signature::{
    RSA_PKCS1_2048_8192_SHA1_FOR_LEGACY_USE_ONLY, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey,
    VerificationAlgorithm,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use oxb_kernel_core::AppError;

use super::UseCases;
use super::sns_events::SnsEnvelope;

/// The certificate fetch deadline.
const FETCH_TIMEOUT: Duration = Duration::from_secs(8);
/// The largest signing certificate read.
const CERT_MAX: usize = 64 << 10;
/// The most certificates kept (SNS rotates a few per region).
const CACHE_MAX: usize = 32;

/// The signed keys of each envelope type, in signing order.
fn signed_keys(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "Notification" => Some(&[
            "Message",
            "MessageId",
            "Subject",
            "Timestamp",
            "TopicArn",
            "Type",
        ]),
        "SubscriptionConfirmation" | "UnsubscribeConfirmation" => Some(&[
            "Message",
            "MessageId",
            "SubscribeURL",
            "Timestamp",
            "Token",
            "TopicArn",
            "Type",
        ]),
        _ => None,
    }
}

impl SnsEnvelope {
    fn field(&self, key: &str) -> &str {
        match key {
            "Message" => &self.message,
            "MessageId" => &self.message_id,
            "Subject" => &self.subject,
            "Timestamp" => &self.timestamp,
            "TopicArn" => &self.topic_arn,
            "Type" => &self.r#type,
            "SubscribeURL" => &self.subscribe_url,
            "Token" => &self.token,
            _ => "",
        }
    }
}

/// `sns.<region>.amazonaws.com[.cn]`.
fn is_sns_host(host: &str) -> bool {
    let rest = host.strip_prefix("sns.").unwrap_or("");
    let region = rest
        .strip_suffix(".amazonaws.com.cn")
        .or_else(|| rest.strip_suffix(".amazonaws.com"));
    region.is_some_and(|r| {
        !r.is_empty()
            && r.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

/// An https URL on an SNS host whose path ends with `suffix`.
fn is_sns_url(raw: &str, suffix: &str) -> bool {
    reqwest::Url::parse(raw).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.host_str().is_some_and(is_sns_host)
            && u.path().ends_with(suffix)
    })
}

/// Verifies SNS envelopes. One instance serves the webhook, so the certificates it fetched stay
/// cached.
pub struct VerifySns {
    topics: HashSet<String>,
    client: reqwest::Client,
    /// The RSA public key (PKCS#1 DER) of each signing certificate, by URL.
    keys: Mutex<HashMap<String, Vec<u8>>>,
}

impl VerifySns {
    /// A verifier for the topics of `SES_SNS_TOPIC_ARNS`.
    pub fn new(topics: &[String]) -> Self {
        Self {
            topics: topics
                .iter()
                .map(|t| t.trim().to_owned())
                .filter(|t| !t.is_empty())
                .collect(),
            client: reqwest::Client::builder()
                .timeout(FETCH_TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap_or_default(),
            keys: Mutex::new(HashMap::new()),
        }
    }

    /// False when no topic is configured: the endpoint then refuses every call.
    pub fn enabled(&self) -> bool {
        !self.topics.is_empty()
    }

    /// Reports an envelope from an allowed topic with a valid signature.
    pub async fn verify(&self, e: &SnsEnvelope) -> bool {
        let Some(keys) = signed_keys(&e.r#type) else {
            return false;
        };
        if !self.topics.contains(&e.topic_arn) || !is_sns_url(&e.signing_cert_url, ".pem") {
            return false;
        }
        let alg: &'static dyn VerificationAlgorithm = match e.signature_version.as_str() {
            "1" => &RSA_PKCS1_2048_8192_SHA1_FOR_LEGACY_USE_ONLY,
            "2" => &RSA_PKCS1_2048_8192_SHA256,
            _ => return false,
        };
        let mut payload = String::new();
        for k in keys {
            let v = e.field(k);
            // Subject is signed only when present.
            if !v.is_empty() || *k != "Subject" {
                payload.push_str(k);
                payload.push('\n');
                payload.push_str(v);
                payload.push('\n');
            }
        }
        let Ok(sig) = STANDARD.decode(&e.signature) else {
            return false;
        };
        let key = match self.public_key(&e.signing_cert_url).await {
            Ok(k) => k,
            Err(err) => {
                tracing::warn!(error = %err, "notifications: sns verify failed");
                return false;
            }
        };
        UnparsedPublicKey::new(alg, key)
            .verify(payload.as_bytes(), &sig)
            .is_ok()
    }

    /// Answers a SubscriptionConfirmation: SNS waits for a GET on `SubscribeURL`.
    pub async fn confirm(&self, e: &SnsEnvelope) -> Result<(), AppError> {
        if !is_sns_url(&e.subscribe_url, "") {
            return Ok(());
        }
        let res = self
            .client
            .get(&e.subscribe_url)
            .send()
            .await
            .map_err(|err| AppError::internal(format!("confirming sns subscription: {err}")))?;
        tracing::info!(topic = %e.topic_arn, status = res.status().as_u16(), "notifications: sns subscription confirmed");
        Ok(())
    }

    async fn public_key(&self, url: &str) -> Result<Vec<u8>, String> {
        if let Some(k) = self.cached(url) {
            return Ok(k);
        }
        let mut res = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !res.status().is_success() {
            return Err(format!("signing cert {}", res.status().as_u16()));
        }
        let mut raw = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|e| e.to_string())? {
            if raw.len() + chunk.len() > CERT_MAX {
                return Err("signing cert too large".to_owned());
            }
            raw.extend_from_slice(&chunk);
        }
        let (_, pem) = x509_parser::pem::parse_x509_pem(&raw)
            .map_err(|_| "signing cert: not PEM".to_owned())?;
        let cert = pem.parse_x509().map_err(|e| e.to_string())?;
        let key = cert.public_key().subject_public_key.data.to_vec();
        if let Ok(mut m) = self.keys.lock() {
            if m.len() >= CACHE_MAX {
                m.clear();
            }
            m.insert(url.to_owned(), key.clone());
        }
        Ok(key)
    }

    fn cached(&self, url: &str) -> Option<Vec<u8>> {
        self.keys.lock().ok()?.get(url).cloned()
    }
}

impl UseCases {
    /// False when `SES_SNS_TOPIC_ARNS` is empty: the SES endpoint refuses every call.
    pub fn sns_enabled(&self) -> bool {
        self.sns.enabled()
    }

    /// Reports an envelope from an allowed topic with a valid signature.
    pub async fn verify_sns(&self, e: &SnsEnvelope) -> bool {
        self.sns.verify(e).await
    }

    /// Answers a SubscriptionConfirmation.
    pub async fn confirm_sns(&self, e: &SnsEnvelope) -> Result<(), AppError> {
        self.sns.confirm(e).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use aws_lc_rs::rand::SystemRandom;
    use aws_lc_rs::rsa::{KeyPair, KeySize};
    use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    // A throwaway certificate, used only to check how the verifier fetches and parses one.
    const CERT_PEM: &str = r#"-----BEGIN CERTIFICATE-----
MIIC6DCCAdCgAwIBAgIUebJQZLpAuPC05I84PpeqzWHBaO8wDQYJKoZIhvcNAQEL
BQAwEzERMA8GA1UEAwwIc25zLXRlc3QwIBcNMjYxMTA4MDk0MTU3WhgPMjEyNjEw
MTUwOTQxNTdaMBMxETAPBgNVBAMMCHNucy10ZXN0MIIBIjANBgkqhkiG9w0BAQEF
AAOCAQ8AMIIBCgKCAQEAuOskW0wJiJCiDlOEr3/h26+6K35sF17s6ne4vHA69RWf
2A285aWHXU187zxbbrhJIz6pezxGA0ZJBpHKMXdBZ4JYpTemRaxo7x9XBxVYH6kc
huP5L64CfBAFVsG+wRvweLjBCsmr3lcPh41/DXmCc1GTv7NXETwF+NG+jzDhkT7W
wICDyWYY6Cpb07o7VmiFJs6VbfvRi2FjNCc+K8nrOGBxqxTuSPDSBNjaeNB4vJTK
6vadqrZ5rakZw9BcDDh/SuRMWBhe1gUc+c6/DqkGKt0XGoGCQcDvKywPDBIkubUG
jtBJ6NiGDeV9xZx3U86KpDW2WGmOtJL/Jxdngjhk4QIDAQABozIwMDAdBgNVHQ4E
FgQUxSqk+KsP6R3/hYvZUtrWNXVXGoQwDwYDVR0TAQH/BAUwAwEB/zANBgkqhkiG
9w0BAQsFAAOCAQEASF2MR1kCOubCP8RWmm3onakni805MaUtH8eQL4OiQYeIcQHS
9TSzyjbZVh4FzTzZPxTUES5Y236l5eVns2f1y3D/S2hQlPh6cgJ1z23zTy86LiD0
z6s4nhbg1iC1k3K0mX0vsRu13C1EJMsR8GDuvM/Gn62egpu2IUdJM9EO9g7XEFyl
beLsq/tofvbDYCeS3oVQRqe5J6O7Jb+8UuhKbLKuYAvoXAaVa7YjUYwMN/WrIxX5
5pnufGRoql6g0gOIQ5jlTvvAndER1U2a9eT3PqZcVsu71mcLZnJwTLxwuZQkCvu3
50k8zjKkvcP1ZuOGY+BpefsbO6fRLUgPZ7ow8A==
-----END CERTIFICATE-----
"#;

    const SIG_V1: &str = "b12SQyuuOCA5eKh2JLVr1Xcq+s1GBk3mWj4yKmfeCsz7wrhzIoCXtQRbfVh1sIDx1RzmHP6dOxh8igSN8Oglo31Vd8dx3dZHoGTWhdwlCcx6Eepiuko5FPxYZL5/wTanZfMx0ZW2MbiJTQjEIrp5z833uKYNNJUQ1u3sTvU33eFNxP6QEVEhiyg1YCy2CjKuGVUiM610ByGjY72ZDaGEGR6q5chtDyv3SwGbKsnFH3LpsWwGye+PdjeywPUaZkpyqwlesBiRQSOD7YTbE/Q1m4RR5TNod7twAsBoxgTrwUw7xk/fxKKI2e5n2WcEDiiFqetrQoVbRM28xH9Vak+Xnw==";
    const TOPIC: &str = "arn:aws:sns:us-east-1:1:topic";
    const CERT_URL: &str = "https://sns.us-east-1.amazonaws.com/SimpleNotificationService-test.pem";

    /// An envelope of `kind` signed (SHA-256, whatever the version it claims) with `pair` as SNS does: the signed keys in order, each as
    /// `Key\nvalue\n`, Subject only when present.
    fn signed(pair: &KeyPair, kind: &str, version: &str, subject: &str) -> SnsEnvelope {
        let confirm = kind == "SubscriptionConfirmation";
        let mut e = SnsEnvelope {
            r#type: kind.into(),
            message_id: "m-1".into(),
            topic_arn: TOPIC.into(),
            message: "hello".into(),
            timestamp: "2026-11-08T12:00:00.000Z".into(),
            signature_version: version.into(),
            signing_cert_url: CERT_URL.into(),
            subject: subject.into(),
            ..SnsEnvelope::default()
        };
        if confirm {
            e.subscribe_url = "https://sns.us-east-1.amazonaws.com/confirm?x=1".into();
            e.token = "tok-1".into();
        }
        let mut payload = String::new();
        for k in signed_keys(kind).unwrap() {
            let v = e.field(k);
            if !v.is_empty() || *k != "Subject" {
                payload.push_str(&format!("{k}\n{v}\n"));
            }
        }
        let mut sig = vec![0u8; pair.public_modulus_len()];
        pair.sign(
            &RSA_PKCS1_SHA256,
            &SystemRandom::new(),
            payload.as_bytes(),
            &mut sig,
        )
        .unwrap();
        e.signature = STANDARD.encode(sig);
        e
    }

    /// The public key (PKCS#1 DER) of the test certificate.
    fn cert_key() -> Vec<u8> {
        let (_, pem) = x509_parser::pem::parse_x509_pem(CERT_PEM.as_bytes()).unwrap();
        pem.parse_x509()
            .unwrap()
            .public_key()
            .subject_public_key
            .data
            .to_vec()
    }

    /// A verifier that already holds the signer's key under `CERT_URL`, so no network is needed.
    fn verifier(pair: &KeyPair) -> VerifySns {
        let v = VerifySns::new(&[TOPIC.to_owned()]);
        v.keys
            .lock()
            .unwrap()
            .insert(CERT_URL.to_owned(), pair.public_key().as_ref().to_vec());
        v
    }

    #[tokio::test]
    async fn verify_sns_signature() {
        let pair = KeyPair::generate(KeySize::Rsa2048).unwrap();
        let v = verifier(&pair);
        assert!(v.enabled());
        assert!(!VerifySns::new(&[]).enabled());

        // accepted: both types and both signature versions; Subject signed only when present
        for (kind, ver, subject) in [
            ("Notification", "2", "Subj"),
            ("Notification", "2", ""),
            ("SubscriptionConfirmation", "2", ""),
            ("UnsubscribeConfirmation", "2", ""),
        ] {
            assert!(
                v.verify(&signed(&pair, kind, ver, subject)).await,
                "{kind} v{ver} {subject:?}"
            );
        }

        // version 1 (SHA-1, signed with openssl over the payload of `signed(.., "", "Subj")`)
        let mut e = signed(&pair, "Notification", "1", "Subj");
        e.signature = SIG_V1.into();
        let v1 = VerifySns::new(&[TOPIC.to_owned()]);
        v1.keys
            .lock()
            .unwrap()
            .insert(CERT_URL.to_owned(), cert_key());
        assert!(v1.verify(&e).await);
        e.subject = "Other".into();
        assert!(!v1.verify(&e).await);

        // a Subject added or removed after signing, a changed field, a bad signature
        let mut e = signed(&pair, "Notification", "2", "");
        e.subject = "Subj".into();
        assert!(!v.verify(&e).await);
        let mut e = signed(&pair, "Notification", "2", "Subj");
        e.subject = String::new();
        assert!(!v.verify(&e).await);
        let mut e = signed(&pair, "Notification", "2", "");
        e.message = "tampered".into();
        assert!(!v.verify(&e).await);
        let mut e = signed(&pair, "Notification", "2", "");
        e.signature = String::new();
        assert!(!v.verify(&e).await);
        e.signature = "!!not base64!!".into();
        assert!(!v.verify(&e).await);
        // a version-1 signature does not pass as version 2, nor the reverse
        let mut e = signed(&pair, "Notification", "1", "Subj");
        e.signature = SIG_V1.into();
        e.signature_version = "2".into();
        assert!(!v1.verify(&e).await);
        let mut e = signed(&pair, "Notification", "2", "");
        e.signature_version = "1".into();
        assert!(!v.verify(&e).await);
        // another signer
        let other = KeyPair::generate(KeySize::Rsa2048).unwrap();
        assert!(!v.verify(&signed(&other, "Notification", "2", "")).await);

        // a topic outside the allow-list
        let mut e = signed(&pair, "Notification", "2", "");
        e.topic_arn = "arn:aws:sns:us-east-1:1:other".into();
        assert!(!v.verify(&e).await);

        // a certificate URL off the SNS host, over http, with a port or not a .pem
        for url in [
            "https://evil.example.com/SimpleNotificationService-test.pem",
            "http://sns.us-east-1.amazonaws.com/SimpleNotificationService-test.pem",
            "https://sns.us-east-1.amazonaws.com:8443/SimpleNotificationService-test.pem",
            "https://sns.us-east-1.amazonaws.com/SimpleNotificationService-test.crt",
            "not a url",
            "",
        ] {
            let mut e = signed(&pair, "Notification", "2", "");
            e.signing_cert_url = url.into();
            assert!(!v.verify(&e).await, "{url}");
        }

        // an unknown type or version
        let mut e = signed(&pair, "Notification", "2", "");
        e.r#type = "Other".into();
        assert!(!v.verify(&e).await);
        for ver in ["3", ""] {
            let mut e = signed(&pair, "Notification", "2", "");
            e.signature_version = ver.into();
            assert!(!v.verify(&e).await, "{ver:?}");
        }
    }

    /// A local server: `/ok` the certificate, `/redirect` a 302 to it, `/big` 70000 bytes,
    /// `/junk` text that is not PEM, anything else a 404. Counts the requests of `/ok`.
    async fn serve() -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let ok_hits = Arc::new(AtomicUsize::new(0));
        let hits = ok_hits.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    return;
                };
                let hits = hits.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let path = req.split_whitespace().nth(1).unwrap_or("").to_owned();
                    let (status, extra, body): (&str, &str, Vec<u8>) = match path.as_str() {
                        "/ok" => {
                            hits.fetch_add(1, Ordering::SeqCst);
                            ("200 OK", "", CERT_PEM.as_bytes().to_vec())
                        }
                        "/redirect" => ("302 Found", "Location: /ok\r\n", Vec::new()),
                        "/big" => ("200 OK", "", vec![b'a'; 70_000]),
                        "/junk" => ("200 OK", "", b"not a certificate".to_vec()),
                        _ => ("404 Not Found", "", Vec::new()),
                    };
                    let head = format!(
                        "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(head.as_bytes()).await;
                    let _ = sock.write_all(&body).await;
                    let _ = sock.shutdown().await;
                });
            }
        });
        (base, ok_hits)
    }

    #[tokio::test]
    async fn sns_cert_fetch_bounds() {
        let (base, ok_hits) = serve().await;
        let v = VerifySns::new(&[TOPIC.to_owned()]);

        // the certificate is fetched once and then cached by URL
        let key = v.public_key(&format!("{base}/ok")).await.unwrap();
        assert_eq!(key, cert_key());
        assert_eq!(v.public_key(&format!("{base}/ok")).await.unwrap(), key);
        assert_eq!(ok_hits.load(Ordering::SeqCst), 1);

        // a redirect is not followed (its target would have served a good certificate)
        assert!(v.public_key(&format!("{base}/redirect")).await.is_err());
        assert_eq!(ok_hits.load(Ordering::SeqCst), 1);

        // a non-200, a body over 64 KiB and a body that is not PEM are refused, and not cached
        for path in ["/missing", "/big", "/junk"] {
            let url = format!("{base}{path}");
            assert!(v.public_key(&url).await.is_err(), "{path}");
            assert!(v.cached(&url).is_none(), "{path}");
        }
    }

    #[test]
    fn sns_host_allow_list() {
        assert!(is_sns_host("sns.us-east-1.amazonaws.com"));
        assert!(is_sns_host("sns.cn-north-1.amazonaws.com.cn"));
        for bad in [
            "sns.evil.com",
            "sns.x.amazonaws.com.evil.com",
            "sns.US-EAST-1.amazonaws.com",
            "sns..amazonaws.com",
            "xsns.us-east-1.amazonaws.com",
            "us-east-1.amazonaws.com",
            "",
        ] {
            assert!(!is_sns_host(bad), "{bad}");
        }
    }
}
