//! The `appstore` driver: signed transactions, renewal info and Server Notifications v2 verified
//! against the Apple roots (APP_STORE_ROOT_CERTS), and the App Store Server API (Get All
//! Subscription Statuses) signed with the In-App Purchase key. Production accepts Sandbox data only
//! with APP_STORE_ACCEPT_SANDBOX=true (App Review and TestFlight purchases are sandbox). Every call
//! goes to a fixed Apple host, bounded by [`HTTP_TIMEOUT`] (ENG-568).

mod jws;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::DateTime;
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use oxb_kernel_core::enums::{StoreEnvironment, StoreOfferType, StoreTransactionStatus};
use oxb_kernel_core::{Clock, SystemClock};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    AppNotification, AppStore, AppTransaction, Result, StoreError, Subscription, from_millis,
};

/// The bound of every App Store Server API call.
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(15);
/// The largest response body read.
const MAX_BODY: usize = 4 << 20;
/// Lifetime of the API bearer token.
const TOKEN_TTL: i64 = 20 * 60;

const PRODUCTION_HOST: &str = "https://api.storekit.itunes.apple.com";
const SANDBOX_HOST: &str = "https://api.storekit-sandbox.itunes.apple.com";
const ENV_PRODUCTION: &str = "Production";
const ENV_SANDBOX: &str = "Sandbox";

/// The APP_STORE_* settings (read by `oxb_kernel_config::Stores`).
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub bundle_id: String,
    pub issuer_id: String,
    pub key_id: String,
    /// The .p8 key: base64 of the PEM file or the PEM itself.
    pub private_key: String,
    /// `Sandbox` or `Production`.
    pub environment: String,
    pub app_apple_id: String,
    /// Root certificates, DER in base64.
    pub root_certs: Vec<String>,
    /// Lets Production also take Sandbox data (App Review, TestFlight): off by default, so a
    /// sandbox transaction grants nothing in production (APP_STORE_ACCEPT_SANDBOX).
    pub accept_sandbox: bool,
}

/// Implements [`AppStore`].
pub struct AppStoreVerifier {
    cfg: Config,
    roots: Vec<jws::Root>,
    key: Option<EncodingKey>,
    http: reqwest::Client,
    clock: Arc<dyn Clock>,
    production_host: String,
    sandbox_host: String,
}

impl AppStoreVerifier {
    /// The driver. Unusable settings are logged: verification then answers
    /// [`StoreError::Unavailable`], and the API lookup falls back to the signed data.
    pub fn new(cfg: Config) -> Self {
        Self::with_clock(cfg, Arc::new(SystemClock))
    }

    /// [`Self::new`] with a clock (tests fix "now" for the chain validity and the derived status).
    pub fn with_clock(cfg: Config, clock: Arc<dyn Clock>) -> Self {
        let roots = jws::parse_roots(&cfg.root_certs).unwrap_or_else(|e| {
            tracing::warn!(err = %e, "app store: root certificates unusable");
            Vec::new()
        });
        let key = if cfg.private_key.is_empty() {
            None
        } else {
            parse_key(&cfg.private_key)
                .map_err(|e| tracing::warn!(err = %e, "app store: private key unusable"))
                .ok()
        };
        Self {
            cfg,
            roots,
            key,
            http: reqwest::Client::builder()
                .timeout(HTTP_TIMEOUT)
                .build()
                .unwrap_or_default(),
            clock,
            production_host: PRODUCTION_HOST.into(),
            sandbox_host: SANDBOX_HOST.into(),
        }
    }

    /// Points the Server API at other hosts (recorded payloads in tests).
    pub fn with_hosts(mut self, production: impl Into<String>, sandbox: impl Into<String>) -> Self {
        self.production_host = production.into();
        self.sandbox_host = sandbox.into();
        self
    }

    /// Environments accepted for signed data: Production takes Sandbox only with
    /// `accept_sandbox`.
    fn accept_environment(&self, env: &str) -> bool {
        if self.cfg.environment == ENV_PRODUCTION {
            env == ENV_PRODUCTION || (self.cfg.accept_sandbox && env == ENV_SANDBOX)
        } else {
            matches!(env, ENV_SANDBOX | "Xcode" | "LocalTesting")
        }
    }

    /// Checks a signed payload; a misconfigured verifier is Unavailable, anything else rejected is
    /// Invalid.
    fn verify(&self, signed: &str) -> Result<Vec<u8>> {
        if self.cfg.bundle_id.is_empty() || self.roots.is_empty() {
            return Err(StoreError::Unavailable);
        }
        jws::verify_jws(signed, &self.roots, self.clock.now()).map_err(|e| {
            tracing::warn!(err = %e, "app store: signed data rejected");
            StoreError::Invalid
        })
    }

    fn has_api(&self) -> bool {
        self.key.is_some()
            && !self.cfg.issuer_id.is_empty()
            && !self.cfg.key_id.is_empty()
            && !self.cfg.bundle_id.is_empty()
    }

    /// Verifies signed renewal info; a rejected one is ignored (`None`).
    fn decode_renewal(&self, signed: &str) -> Result<Option<(RenewalPayload, Value)>> {
        if signed.is_empty() {
            return Ok(None);
        }
        let raw = match self.verify(signed) {
            Ok(raw) => raw,
            Err(StoreError::Invalid) => return Ok(None),
            Err(e) => return Err(e),
        };
        let (Ok(r), Ok(v)) = (
            serde_json::from_slice::<RenewalPayload>(&raw),
            serde_json::from_slice::<Value>(&raw),
        ) else {
            return Ok(None);
        };
        Ok(Some((r, v)))
    }

    /// The App Store Server API bearer token (ES256, 20 minutes).
    fn api_token(&self) -> std::result::Result<String, String> {
        let key = self.key.as_ref().ok_or("no key")?;
        let now = self.clock.now().timestamp();
        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(self.cfg.key_id.clone());
        let claims = json!({
            "iss": self.cfg.issuer_id, "iat": now, "exp": now + TOKEN_TTL,
            "aud": "appstoreconnect-v1", "bid": self.cfg.bundle_id,
        });
        jsonwebtoken::encode(&header, &claims, key).map_err(|e| e.to_string())
    }

    /// The state of `t`; `status` is the API's when known, else derived from the dates.
    fn state_from_signed_data(
        &self,
        t: &AppTransaction,
        renewal: Option<(RenewalPayload, Value)>,
        status: Option<StoreTransactionStatus>,
    ) -> Subscription {
        let now = self.clock.now();
        let expires = t.expires_date.unwrap_or(DateTime::UNIX_EPOCH);
        let grace = renewal
            .as_ref()
            .and_then(|(r, _)| r.grace_period_expires_date)
            .map(from_millis);
        let status = status.unwrap_or_else(|| {
            if t.revocation_date.is_some() {
                StoreTransactionStatus::Revoked
            } else if expires > now {
                StoreTransactionStatus::Active
            } else if grace.is_some_and(|g| g > now) {
                StoreTransactionStatus::Grace
            } else {
                StoreTransactionStatus::Expired
            }
        });
        let original = if t.original_transaction_id.is_empty() {
            t.transaction_id.clone()
        } else {
            t.original_transaction_id.clone()
        };
        // 1 = will renew; without renewal info an active subscription is assumed to renew.
        let auto_renew = renewal
            .as_ref()
            .and_then(|(r, _)| r.auto_renew_status)
            .map_or(status == StoreTransactionStatus::Active, |s| s == 1);
        let revoked_at = t
            .revocation_date
            .or(if status == StoreTransactionStatus::Revoked {
                Some(now)
            } else {
                None
            });
        let payload = json!({
            "transaction": t.raw,
            "renewal": renewal.map_or(Value::Null, |(_, v)| v),
        });
        Subscription {
            product_id: t.product_id.clone(),
            original_transaction_id: original,
            transaction_id: t.transaction_id.clone(),
            environment: t.environment,
            account_token: t.app_account_token.clone(),
            purchased_at: t.purchase_date.unwrap_or(now),
            expires_at: expires,
            auto_renew,
            status,
            grace_expires_at: grace.filter(|_| status == StoreTransactionStatus::Grace),
            revoked_at,
            is_trial: t.offer_type == 1 && t.offer_discount_type == "FREE_TRIAL",
            offer_type: apple_offer_type(t.offer_type),
            payload,
            linked_purchase_token: String::new(),
            acknowledged: false,
            pending: false,
        }
    }
}

/// Reads the .p8 key, base64 of the PEM file or the PEM itself (PKCS#8 EC).
fn parse_key(v: &str) -> std::result::Result<EncodingKey, String> {
    let pem = if v.contains("BEGIN") {
        v.as_bytes().to_vec()
    } else {
        STANDARD.decode(v.trim()).map_err(|e| e.to_string())?
    };
    EncodingKey::from_ec_pem(&pem).map_err(|e| e.to_string())
}

/// The fields of JWSTransactionDecodedPayload read here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransactionPayload {
    #[serde(default)]
    transaction_id: String,
    #[serde(default)]
    original_transaction_id: String,
    #[serde(default)]
    bundle_id: String,
    #[serde(default)]
    product_id: String,
    purchase_date: Option<i64>,
    expires_date: Option<i64>,
    revocation_date: Option<i64>,
    #[serde(default)]
    app_account_token: String,
    #[serde(default)]
    environment: String,
    #[serde(default)]
    offer_type: i64,
    #[serde(default)]
    offer_discount_type: String,
}

/// The fields of JWSRenewalInfoDecodedPayload read here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenewalPayload {
    auto_renew_status: Option<i64>,
    grace_period_expires_date: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotificationPayload {
    #[serde(default)]
    notification_type: String,
    #[serde(default)]
    subtype: String,
    #[serde(default, rename = "notificationUUID")]
    notification_uuid: String,
    data: Option<NotificationData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotificationData {
    /// A number in Apple's payload.
    app_apple_id: Option<Value>,
    #[serde(default)]
    bundle_id: String,
    #[serde(default)]
    environment: String,
    #[serde(default)]
    signed_transaction_info: String,
    #[serde(default)]
    signed_renewal_info: String,
}

#[derive(Deserialize)]
struct StatusesResponse {
    #[serde(default)]
    data: Vec<StatusGroup>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatusGroup {
    #[serde(default)]
    last_transactions: Vec<LastTransaction>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LastTransaction {
    #[serde(default)]
    original_transaction_id: String,
    #[serde(default)]
    status: i64,
    #[serde(default)]
    signed_transaction_info: String,
    #[serde(default)]
    signed_renewal_info: String,
}

fn environment_of(env: &str) -> StoreEnvironment {
    if env == ENV_PRODUCTION || env.is_empty() {
        StoreEnvironment::Production
    } else {
        StoreEnvironment::Sandbox
    }
}

/// The App Store Server API status (1 active, 2 expired, 3 billing retry, 4 grace, 5 revoked).
fn status_of(status: i64) -> Option<StoreTransactionStatus> {
    match status {
        1 => Some(StoreTransactionStatus::Active),
        2 => Some(StoreTransactionStatus::Expired),
        3 => Some(StoreTransactionStatus::OnHold),
        4 => Some(StoreTransactionStatus::Grace),
        5 => Some(StoreTransactionStatus::Revoked),
        _ => None,
    }
}

/// SUB-25: Apple's offerType 1, 2, 3.
fn apple_offer_type(t: i64) -> Option<StoreOfferType> {
    match t {
        1 => Some(StoreOfferType::Introductory),
        2 => Some(StoreOfferType::Promotional),
        3 => Some(StoreOfferType::OfferCode),
        _ => None,
    }
}

/// `appAppleId` as the number's literal text.
fn number_string(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

#[async_trait]
impl AppStore for AppStoreVerifier {
    async fn verify_transaction(&self, signed: &str) -> Result<AppTransaction> {
        let raw = self.verify(signed)?;
        let (Ok(p), Ok(raw)) = (
            serde_json::from_slice::<TransactionPayload>(&raw),
            serde_json::from_slice::<Value>(&raw),
        ) else {
            return Err(StoreError::Invalid);
        };
        if p.bundle_id != self.cfg.bundle_id || !self.accept_environment(&p.environment) {
            return Err(StoreError::Invalid);
        }
        Ok(AppTransaction {
            transaction_id: p.transaction_id,
            original_transaction_id: p.original_transaction_id,
            product_id: p.product_id,
            app_account_token: p.app_account_token,
            environment: environment_of(&p.environment),
            purchase_date: p.purchase_date.map(from_millis),
            expires_date: p.expires_date.map(from_millis),
            revocation_date: p.revocation_date.map(from_millis),
            offer_type: p.offer_type,
            offer_discount_type: p.offer_discount_type,
            raw,
        })
    }

    async fn verify_notification(&self, signed_payload: &str) -> Result<AppNotification> {
        let raw = self.verify(signed_payload)?;
        let (Ok(p), Ok(raw)) = (
            serde_json::from_slice::<NotificationPayload>(&raw),
            serde_json::from_slice::<Value>(&raw),
        ) else {
            return Err(StoreError::Invalid);
        };
        let mut n = AppNotification {
            notification_uuid: p.notification_uuid,
            r#type: p.notification_type,
            subtype: p.subtype,
            signed_transaction_info: String::new(),
            signed_renewal_info: String::new(),
            raw,
        };
        if let Some(d) = p.data {
            if d.bundle_id != self.cfg.bundle_id || !self.accept_environment(&d.environment) {
                return Err(StoreError::Invalid);
            }
            if d.environment == ENV_PRODUCTION
                && !self.cfg.app_apple_id.is_empty()
                && number_string(d.app_apple_id.as_ref()) != self.cfg.app_apple_id
            {
                return Err(StoreError::Invalid);
            }
            n.signed_transaction_info = d.signed_transaction_info;
            n.signed_renewal_info = d.signed_renewal_info;
        }
        Ok(n)
    }

    async fn current_state(
        &self,
        t: &AppTransaction,
        signed_renewal: &str,
    ) -> Result<Subscription> {
        let original = if t.original_transaction_id.is_empty() {
            &t.transaction_id
        } else {
            &t.original_transaction_id
        };
        if original.is_empty() {
            return Err(StoreError::Invalid);
        }
        if !self.has_api() {
            let renewal = self.decode_renewal(signed_renewal)?;
            return Ok(self.state_from_signed_data(t, renewal, None));
        }
        self.lookup(original, t.environment).await
    }

    async fn lookup(
        &self,
        original_transaction_id: &str,
        env: StoreEnvironment,
    ) -> Result<Subscription> {
        if !self.has_api() {
            return Err(StoreError::Unavailable);
        }
        let host = match env {
            StoreEnvironment::Sandbox => &self.sandbox_host,
            StoreEnvironment::Production => &self.production_host,
        };
        let token = self.api_token().map_err(|e| {
            tracing::warn!(err = %e, "app store: API token");
            StoreError::Unavailable
        })?;
        let mut url = reqwest::Url::parse(host).map_err(|_| StoreError::Unavailable)?;
        url.path_segments_mut()
            .map_err(|_| StoreError::Unavailable)?
            .extend(["inApps", "v1", "subscriptions", original_transaction_id]);
        let res = self
            .http
            .get(url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| {
                tracing::warn!(err = %e, "app store: status lookup failed");
                StoreError::Unavailable
            })?;
        let status = res.status();
        if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::BAD_REQUEST {
            return Err(StoreError::Invalid);
        }
        if status != reqwest::StatusCode::OK {
            tracing::warn!(status = status.as_u16(), "app store: status lookup failed");
            return Err(StoreError::Unavailable);
        }
        let body = res.bytes().await.map_err(|_| StoreError::Unavailable)?;
        if body.len() > MAX_BODY {
            return Err(StoreError::Unavailable);
        }
        let r: StatusesResponse =
            serde_json::from_slice(&body).map_err(|_| StoreError::Unavailable)?;
        let item = r
            .data
            .iter()
            .flat_map(|g| &g.last_transactions)
            .find(|i| {
                i.original_transaction_id == original_transaction_id
                    && !i.signed_transaction_info.is_empty()
            })
            .ok_or(StoreError::Invalid)?;
        let latest = self
            .verify_transaction(&item.signed_transaction_info)
            .await?;
        let renewal = self.decode_renewal(&item.signed_renewal_info)?;
        Ok(self.state_from_signed_data(&latest, renewal, status_of(item.status)))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::contract;
    use crate::testkit::{API_KEY, ROOT, serve, sign_apple_valid};
    use axum::Router;
    use axum::extract::Path;
    use axum::http::StatusCode;
    use axum::routing::get;
    use chrono::{Duration as Days, Utc};
    use oxb_kernel_core::FixedClock;

    const BUNDLE: &str = "com.test.app";

    fn config(environment: &str) -> Config {
        Config {
            bundle_id: BUNDLE.into(),
            issuer_id: "issuer".into(),
            key_id: "KEY1234567".into(),
            private_key: API_KEY.into(),
            environment: environment.into(),
            app_apple_id: "1234567890".into(),
            root_certs: vec![ROOT.trim().into()],
            accept_sandbox: false,
        }
    }

    /// The same without API credentials: states come from the signed data.
    fn offline(environment: &str) -> Config {
        Config {
            private_key: String::new(),
            ..config(environment)
        }
    }

    fn ms(d: chrono::DateTime<Utc>) -> i64 {
        d.timestamp_millis()
    }

    fn transaction(env: &str, expires: chrono::DateTime<Utc>) -> Value {
        json!({
            "transactionId": "2000000000000002", "originalTransactionId": "2000000000000001",
            "bundleId": BUNDLE, "productId": "bp_premium_1m",
            "purchaseDate": ms(Utc::now() - Days::days(1)), "expiresDate": ms(expires),
            "appAccountToken": "member-1", "environment": env,
        })
    }

    fn verifier(cfg: Config) -> AppStoreVerifier {
        AppStoreVerifier::new(cfg)
    }

    #[tokio::test]
    async fn appstore_contract() {
        // The Server API: one known subscription, everything else 404.
        let signed = sign_apple_valid(&transaction("Sandbox", Utc::now() + Days::days(30)));
        let body = json!({ "data": [{ "lastTransactions": [{
            "originalTransactionId": "2000000000000001", "status": 1,
            "signedTransactionInfo": signed.clone(),
        }]}]});
        let app = Router::new().route(
            "/inApps/v1/subscriptions/{id}",
            get(move |Path(id): Path<String>| {
                let body = body.clone();
                async move {
                    if id == "2000000000000001" {
                        (StatusCode::OK, axum::Json(body)).into_response_pair()
                    } else {
                        (StatusCode::NOT_FOUND, axum::Json(json!({}))).into_response_pair()
                    }
                }
            }),
        );
        let base = serve(app).await;
        let v = verifier(config("Sandbox")).with_hosts(base.clone(), base);
        assert_eq!(contract::app_store_rejects_garbage(&v).await, Ok(()));
        assert_eq!(
            contract::app_store_unknown_lookup_is_invalid(&v, "unknown").await,
            Ok(())
        );
        assert_eq!(
            contract::app_store_verified_then_looked_up(&v, &signed).await,
            Ok(())
        );
        // Unconfigured, garbage is never accepted either.
        assert_eq!(
            contract::app_store_rejects_garbage(&verifier(Config::default())).await,
            Ok(())
        );
    }

    /// `(StatusCode, Json)` as the handler's response type.
    trait Pair {
        fn into_response_pair(self) -> axum::response::Response;
    }
    impl Pair for (StatusCode, axum::Json<Value>) {
        fn into_response_pair(self) -> axum::response::Response {
            axum::response::IntoResponse::into_response(self)
        }
    }

    #[tokio::test]
    async fn environments() {
        let sandbox = sign_apple_valid(&transaction("Sandbox", Utc::now() + Days::days(5)));
        let production = sign_apple_valid(&transaction("Production", Utc::now() + Days::days(5)));
        let xcode = sign_apple_valid(&transaction("Xcode", Utc::now() + Days::days(5)));
        let local = sign_apple_valid(&transaction("LocalTesting", Utc::now() + Days::days(5)));

        // Production refuses Sandbox data unless accept_sandbox.
        let v = verifier(offline("Production"));
        assert!(v.verify_transaction(&production).await.is_ok());
        assert_eq!(
            v.verify_transaction(&sandbox).await,
            Err(StoreError::Invalid)
        );
        assert_eq!(v.verify_transaction(&xcode).await, Err(StoreError::Invalid));
        let v = verifier(Config {
            accept_sandbox: true,
            ..offline("Production")
        });
        assert_eq!(
            v.verify_transaction(&sandbox).await.unwrap().environment,
            StoreEnvironment::Sandbox
        );
        assert_eq!(v.verify_transaction(&xcode).await, Err(StoreError::Invalid));

        // Sandbox takes Sandbox, Xcode and LocalTesting, never Production.
        let v = verifier(offline("Sandbox"));
        for ok in [&sandbox, &xcode, &local] {
            assert!(v.verify_transaction(ok).await.is_ok());
        }
        assert_eq!(
            v.verify_transaction(&production).await,
            Err(StoreError::Invalid)
        );

        // Another bundle id is Invalid.
        let mut other = transaction("Sandbox", Utc::now() + Days::days(5));
        other["bundleId"] = json!("com.other.app");
        assert_eq!(
            v.verify_transaction(&sign_apple_valid(&other)).await,
            Err(StoreError::Invalid)
        );
        // No root configured: Unavailable, not accepted.
        let v = verifier(Config {
            root_certs: vec![],
            ..offline("Sandbox")
        });
        assert_eq!(
            v.verify_transaction(&sandbox).await,
            Err(StoreError::Unavailable)
        );
    }

    #[tokio::test]
    async fn derived_state() {
        let now = Utc::now();
        let clock = Arc::new(FixedClock::new(now));
        let v = AppStoreVerifier::with_clock(offline("Sandbox"), clock);
        let state = |expires: chrono::DateTime<Utc>, revoked: bool, renewal: &str| {
            let mut t = transaction("Sandbox", expires);
            if revoked {
                t["revocationDate"] = json!(ms(now));
            }
            let signed = sign_apple_valid(&t);
            let renewal = renewal.to_owned();
            let v = &v;
            async move {
                let tx = v.verify_transaction(&signed).await.unwrap();
                v.current_state(&tx, &renewal).await.unwrap()
            }
        };

        let s = state(now + Days::days(3), false, "").await;
        assert_eq!(s.status, StoreTransactionStatus::Active);
        assert!(
            s.auto_renew,
            "no renewal info: an active subscription renews"
        );
        assert_eq!(s.original_transaction_id, "2000000000000001");
        assert_eq!(s.account_token, "member-1");

        let renewal = sign_apple_valid(&json!({ "autoRenewStatus": 0 }));
        let s = state(now + Days::days(3), false, &renewal).await;
        assert_eq!(
            (s.status, s.auto_renew),
            (StoreTransactionStatus::Active, false)
        );

        let s = state(now - Days::days(1), false, "").await;
        assert_eq!(s.status, StoreTransactionStatus::Expired);
        assert!(!s.auto_renew);

        let grace = sign_apple_valid(
            &json!({ "autoRenewStatus": 1, "gracePeriodExpiresDate": ms(now + Days::days(2)) }),
        );
        let s = state(now - Days::days(1), false, &grace).await;
        assert_eq!(s.status, StoreTransactionStatus::Grace);
        assert!(s.grace_expires_at.is_some());

        let s = state(now + Days::days(3), true, "").await;
        assert_eq!(s.status, StoreTransactionStatus::Revoked);
        assert!(s.revoked_at.is_some());

        // A renewal info that does not verify is ignored, not an error.
        let s = state(now + Days::days(3), false, "forged.renewal.info").await;
        assert_eq!(s.status, StoreTransactionStatus::Active);

        // Without credentials the lookup alone has nothing to ask.
        assert_eq!(
            v.lookup("2000000000000001", StoreEnvironment::Sandbox)
                .await,
            Err(StoreError::Unavailable)
        );
    }

    #[tokio::test]
    async fn lookup_statuses() {
        use std::sync::Mutex;
        let signed = sign_apple_valid(&transaction("Sandbox", Utc::now() + Days::days(30)));
        let reply: Arc<Mutex<(u16, i64)>> = Arc::new(Mutex::new((200, 1)));
        let r = reply.clone();
        let app = Router::new().route(
            "/inApps/v1/subscriptions/{id}",
            get(
                move |Path(id): Path<String>, headers: axum::http::HeaderMap| {
                    let (code, status) = *r.lock().unwrap();
                    let signed = signed.clone();
                    async move {
                        // The bearer token is an ES256 JWT for the app.
                        let auth = headers.get("authorization").unwrap().to_str().unwrap();
                        let token = auth.strip_prefix("Bearer ").unwrap();
                        let header = jsonwebtoken::decode_header(token).unwrap();
                        assert_eq!(header.alg, Algorithm::ES256);
                        assert_eq!(header.kid.as_deref(), Some("KEY1234567"));
                        let body = json!({ "data": [{ "lastTransactions": [{
                            "originalTransactionId": id, "status": status,
                            "signedTransactionInfo": signed,
                        }]}]});
                        (StatusCode::from_u16(code).unwrap(), axum::Json(body)).into_response_pair()
                    }
                },
            ),
        );
        let base = serve(app).await;
        let v = verifier(config("Sandbox")).with_hosts(base.clone(), base);
        let lookup = || v.lookup("2000000000000001", StoreEnvironment::Sandbox);

        for (code, want) in [
            (404, StoreError::Invalid),
            (400, StoreError::Invalid),
            (500, StoreError::Unavailable),
            (503, StoreError::Unavailable),
            (401, StoreError::Unavailable),
        ] {
            *reply.lock().unwrap() = (code, 1);
            assert_eq!(lookup().await.unwrap_err(), want, "HTTP {code}");
        }
        for (api, want) in [
            (1, StoreTransactionStatus::Active),
            (2, StoreTransactionStatus::Expired),
            (3, StoreTransactionStatus::OnHold),
            (4, StoreTransactionStatus::Grace),
            (5, StoreTransactionStatus::Revoked),
        ] {
            *reply.lock().unwrap() = (200, api);
            assert_eq!(lookup().await.unwrap().status, want, "API status {api}");
        }
        // An unknown API status falls back to the dates (the transaction expires in 30 days).
        *reply.lock().unwrap() = (200, 9);
        assert_eq!(
            lookup().await.unwrap().status,
            StoreTransactionStatus::Active
        );

        // A host that is down is Unavailable.
        let v = verifier(config("Sandbox")).with_hosts("http://127.0.0.1:1", "http://127.0.0.1:1");
        assert_eq!(
            v.lookup("x", StoreEnvironment::Sandbox).await,
            Err(StoreError::Unavailable)
        );
    }

    #[tokio::test]
    async fn notification_other_app() {
        let v = verifier(offline("Production"));
        let notification = |bundle: &str, app_id: Value, env: &str| {
            sign_apple_valid(&json!({
                "notificationType": "DID_RENEW", "notificationUUID": "n-1",
                "data": { "bundleId": bundle, "appAppleId": app_id, "environment": env,
                          "signedTransactionInfo": "t", "signedRenewalInfo": "r" },
            }))
        };
        let n = v
            .verify_notification(&notification(BUNDLE, json!(1234567890), "Production"))
            .await
            .unwrap();
        assert_eq!(
            (n.r#type.as_str(), n.notification_uuid.as_str()),
            ("DID_RENEW", "n-1")
        );
        assert_eq!(n.signed_transaction_info, "t");
        // appAppleId may be a string too.
        assert!(
            v.verify_notification(&notification(BUNDLE, json!("1234567890"), "Production"))
                .await
                .is_ok()
        );
        // Another bundle, another appAppleId (Production), another environment: Invalid.
        for bad in [
            notification("com.other.app", json!(1234567890), "Production"),
            notification(BUNDLE, json!(999), "Production"),
            notification(BUNDLE, json!(1234567890), "Sandbox"),
        ] {
            assert_eq!(v.verify_notification(&bad).await, Err(StoreError::Invalid));
        }
        // The appAppleId is checked in Production only.
        let sandbox = verifier(offline("Sandbox"));
        assert!(
            sandbox
                .verify_notification(&notification(BUNDLE, json!(999), "Sandbox"))
                .await
                .is_ok()
        );
    }
}
