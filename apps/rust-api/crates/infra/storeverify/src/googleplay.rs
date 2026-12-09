//! The `googleplay` driver: the Android Publisher API (purchases.subscriptionsv2.get,
//! purchases.products.get, acknowledge) with the service account of GOOGLE_PLAY_SERVICE_ACCOUNT
//! (JWT bearer grant, the access token cached until it expires), and the Pub/Sub push JWT check of
//! Real-time Developer Notifications (GOOGLE_PLAY_PUBSUB_AUDIENCE,
//! GOOGLE_PLAY_PUBSUB_SERVICE_ACCOUNT_EMAIL). Every call goes to a fixed Google endpoint, bounded
//! by [`HTTP_TIMEOUT`] (ENG-568).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use oxb_kernel_core::enums::{StoreEnvironment, StoreOfferType, StoreTransactionStatus};
use oxb_kernel_core::{Clock, SystemClock};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::{GooglePlay, PlayProduct, Result, StoreError, Subscription};

/// The bound of every Google call (ENG-568), the App Store driver's 15 s.
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(15);
/// The Android Publisher scope.
const SCOPE: &str = "https://www.googleapis.com/auth/androidpublisher";
const API_BASE: &str = "https://androidpublisher.googleapis.com/androidpublisher/v3";
const DEFAULT_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
/// Google's signing keys of ID tokens (what `idtoken.Validate` reads).
const GOOGLE_CERTS_URL: &str = "https://www.googleapis.com/oauth2/v3/certs";
/// The issuers Google signs ID tokens with (`idtoken.Validate` accepts both).
const GOOGLE_ISSUERS: [&str; 2] = ["accounts.google.com", "https://accounts.google.com"];
/// The access token is renewed this long before it expires.
const TOKEN_MARGIN: i64 = 60;
/// Google's keys are refetched after this long, or on an unknown `kid` (at most once a minute).
const CERTS_TTL: Duration = Duration::from_secs(60 * 60);
const CERTS_REFETCH: Duration = Duration::from_secs(60);

/// The GOOGLE_PLAY_* settings (read by `oxb_kernel_config::Stores`).
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub package_name: String,
    /// The service account JSON key, raw or base64.
    pub service_account: String,
    /// The push endpoint URL the Pub/Sub JWT is minted for.
    pub pubsub_audience: String,
    /// The service account the push subscription signs as.
    pub pubsub_service_email: String,
}

#[derive(Deserialize)]
struct ServiceAccount {
    client_email: String,
    private_key: String,
    #[serde(default)]
    token_uri: String,
}

/// The parsed key and its cached access token.
struct Credentials {
    email: String,
    key: EncodingKey,
    token_uri: String,
    token: Option<(String, DateTime<Utc>)>,
}

#[derive(Default)]
struct Certs {
    keys: HashMap<String, DecodingKey>,
    fetched_at: Option<std::time::Instant>,
}

/// Implements [`GooglePlay`].
pub struct GooglePlayVerifier {
    cfg: Config,
    http: reqwest::Client,
    clock: Arc<dyn Clock>,
    api_base: String,
    creds: Mutex<Option<Credentials>>,
    certs: Mutex<Certs>,
}

impl GooglePlayVerifier {
    /// The driver; the service account is read on first use.
    pub fn new(cfg: Config) -> Self {
        Self::with_clock(cfg, Arc::new(SystemClock))
    }

    /// [`Self::new`] with a clock (tests fix "now" for the derived status).
    pub fn with_clock(cfg: Config, clock: Arc<dyn Clock>) -> Self {
        Self {
            cfg,
            http: reqwest::Client::builder()
                .timeout(HTTP_TIMEOUT)
                .build()
                .unwrap_or_default(),
            clock,
            api_base: API_BASE.into(),
            creds: Mutex::new(None),
            certs: Mutex::new(Certs::default()),
        }
    }

    /// Points the Android Publisher API at another base (recorded payloads in tests).
    pub fn with_api_base(mut self, base: impl Into<String>) -> Self {
        self.api_base = base.into();
        self
    }

    /// Reads the service account key (raw JSON or base64 of it).
    fn credentials(&self) -> Result<Credentials> {
        if self.cfg.package_name.is_empty() || self.cfg.service_account.is_empty() {
            return Err(StoreError::Unavailable);
        }
        let unusable = |e: String| {
            tracing::warn!(err = %e, "google play: service account unusable");
            StoreError::Unavailable
        };
        let raw = self.cfg.service_account.trim();
        let key = if raw.starts_with('{') {
            raw.as_bytes().to_vec()
        } else {
            STANDARD.decode(raw).map_err(|e| unusable(e.to_string()))?
        };
        let sa: ServiceAccount =
            serde_json::from_slice(&key).map_err(|e| unusable(e.to_string()))?;
        let key = EncodingKey::from_rsa_pem(sa.private_key.as_bytes())
            .map_err(|e| unusable(e.to_string()))?;
        Ok(Credentials {
            email: sa.client_email,
            key,
            token_uri: if sa.token_uri.is_empty() {
                DEFAULT_TOKEN_URI.into()
            } else {
                sa.token_uri
            },
            token: None,
        })
    }

    /// The OAuth access token of the service account, cached until [`TOKEN_MARGIN`] before it
    /// expires.
    async fn access_token(&self) -> Result<String> {
        let mut guard = self.creds.lock().await;
        if guard.is_none() {
            *guard = Some(self.credentials()?);
        }
        let Some(c) = guard.as_mut() else {
            return Err(StoreError::Unavailable);
        };
        let now = self.clock.now();
        if let Some((t, until)) = &c.token
            && *until > now
        {
            return Ok(t.clone());
        }
        let iat = now.timestamp();
        let assertion = jsonwebtoken::encode(
            &Header::new(Algorithm::RS256),
            &json!({ "iss": c.email, "scope": SCOPE, "aud": c.token_uri, "iat": iat, "exp": iat + 3600 }),
            &c.key,
        )
        .map_err(|e| self.fail("token", e.to_string()))?;
        let res = self
            .http
            .post(&c.token_uri)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", assertion.as_str()),
            ])
            .send()
            .await
            .map_err(|e| self.fail("token", e.to_string()))?;
        if !res.status().is_success() {
            return Err(self.fail("token", format!("status {}", res.status().as_u16())));
        }
        #[derive(Deserialize)]
        struct TokenResponse {
            access_token: String,
            #[serde(default)]
            expires_in: i64,
        }
        let t: TokenResponse = res
            .json()
            .await
            .map_err(|e| self.fail("token", e.to_string()))?;
        let until = now + chrono::Duration::seconds((t.expires_in - TOKEN_MARGIN).max(0));
        c.token = Some((t.access_token.clone(), until));
        Ok(t.access_token)
    }

    fn fail(&self, op: &str, err: String) -> StoreError {
        tracing::warn!(op, err = %err, "google play: Android Publisher call failed");
        StoreError::Unavailable
    }

    /// One Android Publisher call: 400 / 404 / 410 (Play does not know the token for this
    /// package) is Invalid, anything else that is not a success Unavailable.
    async fn call(&self, op: &str, req: reqwest::RequestBuilder) -> Result<reqwest::Response> {
        let token = self.access_token().await?;
        let res = req
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| self.fail(op, e.to_string()))?;
        let status = res.status();
        if matches!(status.as_u16(), 400 | 404 | 410) {
            return Err(StoreError::Invalid);
        }
        if !status.is_success() {
            return Err(self.fail(op, format!("status {}", status.as_u16())));
        }
        Ok(res)
    }

    /// `<base>/applications/<package>/purchases/<segments…>`, each segment escaped.
    fn url(&self, segments: &[&str]) -> Result<reqwest::Url> {
        let mut url = reqwest::Url::parse(&self.api_base).map_err(|_| StoreError::Unavailable)?;
        url.path_segments_mut()
            .map_err(|_| StoreError::Unavailable)?
            .pop_if_empty()
            .extend(["applications", &self.cfg.package_name, "purchases"])
            .extend(segments);
        Ok(url)
    }

    /// Google's ID token keys, refetched after [`CERTS_TTL`] or on an unknown `kid`.
    async fn cert(&self, kid: &str) -> Option<DecodingKey> {
        let mut certs = self.certs.lock().await;
        let age = certs.fetched_at.map(|t| t.elapsed());
        let stale = age.is_none_or(|a| a > CERTS_TTL);
        let unknown = !certs.keys.contains_key(kid) && age.is_none_or(|a| a > CERTS_REFETCH);
        if stale || unknown {
            certs.fetched_at = Some(std::time::Instant::now());
            match self.fetch_certs().await {
                Ok(keys) => certs.keys = keys,
                Err(e) => tracing::warn!(err = %e, "google play: Google keys unavailable"),
            }
        }
        certs.keys.get(kid).cloned()
    }

    async fn fetch_certs(&self) -> std::result::Result<HashMap<String, DecodingKey>, String> {
        #[derive(Deserialize)]
        struct Jwk {
            #[serde(default)]
            kid: String,
            #[serde(default)]
            kty: String,
            #[serde(default)]
            n: String,
            #[serde(default)]
            e: String,
        }
        #[derive(Deserialize)]
        struct KeySet {
            #[serde(default)]
            keys: Vec<Jwk>,
        }
        let res = self
            .http
            .get(GOOGLE_CERTS_URL)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !res.status().is_success() {
            return Err(format!("status {}", res.status().as_u16()));
        }
        let set: KeySet = res.json().await.map_err(|e| e.to_string())?;
        Ok(set
            .keys
            .into_iter()
            .filter(|k| k.kty == "RSA")
            .filter_map(|k| {
                DecodingKey::from_rsa_components(&k.n, &k.e)
                    .ok()
                    .map(|d| (k.kid, d))
            })
            .collect())
    }

    fn to_state(&self, token: &str, p: SubscriptionPurchaseV2, raw: Value) -> Result<Subscription> {
        let line = p.line_items.first().ok_or(StoreError::Invalid)?;
        if line.product_id.is_empty() || line.expiry_time.is_empty() {
            return Err(StoreError::Invalid);
        }
        let expires = DateTime::parse_from_rfc3339(&line.expiry_time)
            .map_err(|_| StoreError::Invalid)?
            .with_timezone(&Utc);
        let now = self.clock.now();
        let state = p.subscription_state.as_str();
        let mut status = match state {
            // Cancelled by the member: access runs to the end of the paid period.
            "SUBSCRIPTION_STATE_ACTIVE" | "SUBSCRIPTION_STATE_CANCELED" => {
                StoreTransactionStatus::Active
            }
            "SUBSCRIPTION_STATE_IN_GRACE_PERIOD" => StoreTransactionStatus::Grace,
            // No access until the member pays or resumes.
            "SUBSCRIPTION_STATE_ON_HOLD" | "SUBSCRIPTION_STATE_PAUSED" => {
                StoreTransactionStatus::OnHold
            }
            _ => StoreTransactionStatus::Expired,
        };
        if status == StoreTransactionStatus::Active && expires <= now {
            status = StoreTransactionStatus::Expired;
        }
        let tags: &[String] = line
            .offer_details
            .as_ref()
            .map_or(&[], |o| o.offer_tags.as_slice());
        // SUB-25: offer tags carry the convention `trial` / `promo`.
        let is_trial = tags.iter().any(|t| t == "trial");
        let offer_type = if is_trial {
            Some(StoreOfferType::Introductory)
        } else if tags.iter().any(|t| t == "promo") {
            Some(StoreOfferType::OfferCode)
        } else {
            None
        };
        let auto_renew = matches!(
            state,
            "SUBSCRIPTION_STATE_ACTIVE" | "SUBSCRIPTION_STATE_IN_GRACE_PERIOD"
        ) && line
            .auto_renewing_plan
            .as_ref()
            .is_some_and(|a| a.auto_renew_enabled);
        Ok(Subscription {
            product_id: line.product_id.clone(),
            original_transaction_id: token.to_owned(),
            transaction_id: if line.latest_successful_order_id.is_empty() {
                token.to_owned()
            } else {
                line.latest_successful_order_id.clone()
            },
            environment: if p.test_purchase.is_some() {
                StoreEnvironment::Sandbox
            } else {
                StoreEnvironment::Production
            },
            account_token: p
                .external_account_identifiers
                .map(|e| e.obfuscated_external_account_id)
                .unwrap_or_default(),
            purchased_at: DateTime::parse_from_rfc3339(&p.start_time)
                .map_or(now, |t| t.with_timezone(&Utc)),
            expires_at: expires,
            auto_renew,
            status,
            grace_expires_at: (status == StoreTransactionStatus::Grace).then_some(expires),
            revoked_at: None,
            is_trial,
            offer_type,
            payload: json!({ "purchase": raw }),
            linked_purchase_token: p.linked_purchase_token,
            acknowledged: p.acknowledgement_state == "ACKNOWLEDGEMENT_STATE_ACKNOWLEDGED",
            pending: state == "SUBSCRIPTION_STATE_PENDING",
        })
    }
}

/// The fields of SubscriptionPurchaseV2 read here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SubscriptionPurchaseV2 {
    #[serde(default)]
    line_items: Vec<LineItem>,
    #[serde(default)]
    subscription_state: String,
    #[serde(default)]
    linked_purchase_token: String,
    #[serde(default)]
    acknowledgement_state: String,
    test_purchase: Option<Value>,
    external_account_identifiers: Option<ExternalAccountIdentifiers>,
    #[serde(default)]
    start_time: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LineItem {
    #[serde(default)]
    product_id: String,
    #[serde(default)]
    expiry_time: String,
    #[serde(default)]
    latest_successful_order_id: String,
    auto_renewing_plan: Option<AutoRenewingPlan>,
    offer_details: Option<OfferDetails>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AutoRenewingPlan {
    #[serde(default)]
    auto_renew_enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfferDetails {
    #[serde(default)]
    offer_tags: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExternalAccountIdentifiers {
    #[serde(default)]
    obfuscated_external_account_id: String,
}

/// The fields of ProductPurchase read here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProductPurchase {
    #[serde(default)]
    purchase_state: i64,
    #[serde(default)]
    order_id: String,
    #[serde(default)]
    obfuscated_external_account_id: String,
}

/// The token of a `Bearer <token>` header, the scheme in any case.
fn bearer(authorization: &str) -> Option<&str> {
    let (scheme, rest) = authorization.split_at_checked(6)?;
    if !scheme.eq_ignore_ascii_case("bearer") || !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some(rest.trim_start()).filter(|t| !t.is_empty())
}

#[async_trait]
impl GooglePlay for GooglePlayVerifier {
    fn package_name(&self) -> &str {
        &self.cfg.package_name
    }

    async fn verify_push(&self, authorization: &str) -> bool {
        let Some(token) = bearer(authorization) else {
            return false;
        };
        if self.cfg.pubsub_audience.is_empty() || self.cfg.pubsub_service_email.is_empty() {
            return false;
        }
        let Ok(header) = jsonwebtoken::decode_header(token) else {
            return false;
        };
        if header.alg != Algorithm::RS256 {
            return false;
        }
        let Some(key) = self.cert(header.kid.as_deref().unwrap_or_default()).await else {
            return false;
        };
        let mut v = Validation::new(Algorithm::RS256);
        v.set_audience(&[&self.cfg.pubsub_audience]);
        v.set_issuer(&GOOGLE_ISSUERS);
        v.set_required_spec_claims(&["exp", "aud", "iss"]);
        v.leeway = 0;
        let Ok(data) = jsonwebtoken::decode::<serde_json::Map<String, Value>>(token, &key, &v)
        else {
            return false;
        };
        let verified = data.claims.get("email_verified").and_then(Value::as_bool) == Some(true);
        let email = data
            .claims
            .get("email")
            .and_then(Value::as_str)
            .unwrap_or_default();
        verified && email.eq_ignore_ascii_case(&self.cfg.pubsub_service_email)
    }

    async fn subscription(&self, purchase_token: &str) -> Result<Subscription> {
        let url = self.url(&["subscriptionsv2", "tokens", purchase_token])?;
        let res = self.call("subscriptionsv2.get", self.http.get(url)).await?;
        let raw: Value = res
            .json()
            .await
            .map_err(|e| self.fail("subscriptionsv2.get", e.to_string()))?;
        let p: SubscriptionPurchaseV2 =
            serde_json::from_value(raw.clone()).map_err(|_| StoreError::Invalid)?;
        self.to_state(purchase_token, p, raw)
    }

    async fn product(&self, product_id: &str, purchase_token: &str) -> Result<PlayProduct> {
        let url = self.url(&["products", product_id, "tokens", purchase_token])?;
        let res = self.call("products.get", self.http.get(url)).await?;
        let p: ProductPurchase = res
            .json()
            .await
            .map_err(|e| self.fail("products.get", e.to_string()))?;
        Ok(PlayProduct {
            purchase_state: p.purchase_state,
            order_id: p.order_id,
            account_id: p.obfuscated_external_account_id,
        })
    }

    async fn acknowledge(&self, product_id: &str, purchase_token: &str) -> Result<()> {
        let mut url = self.url(&["subscriptions", product_id, "tokens", purchase_token])?;
        // `…/tokens/{token}:acknowledge`: the custom method is part of the last segment.
        let path = format!("{}:acknowledge", url.path());
        url.set_path(&path);
        self.call(
            "subscriptions.acknowledge",
            self.http.post(url).json(&json!({})),
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::contract;
    use crate::testkit::{GOOGLE_KEY, GOOGLE_PUB, serve};
    use axum::Router;
    use axum::extract::{Path, State};
    use axum::http::StatusCode;
    use axum::response::{IntoResponse, Response};
    use axum::routing::{get, post};
    use chrono::Duration as Days;
    use oxb_kernel_core::FixedClock;
    use std::sync::Mutex as StdMutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const PACKAGE: &str = "com.test.app";
    const AUDIENCE: &str = "https://api.example.test/webhooks/google-play";
    const EMAIL: &str = "push@project.iam.gserviceaccount.com";

    /// What the mocked Google answers.
    struct Google {
        token_calls: AtomicUsize,
        expires_in: i64,
        token_status: u16,
        /// purchase token → (HTTP status, body)
        subs: StdMutex<HashMap<String, (u16, Value)>>,
        acks: StdMutex<Vec<String>>,
    }

    impl Google {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                token_calls: AtomicUsize::new(0),
                expires_in: 3600,
                token_status: 200,
                subs: StdMutex::new(HashMap::new()),
                acks: StdMutex::new(Vec::new()),
            })
        }
    }

    async fn token(State(g): State<Arc<Google>>) -> Response {
        g.token_calls.fetch_add(1, Ordering::SeqCst);
        (
            StatusCode::from_u16(g.token_status).unwrap(),
            axum::Json(json!({ "access_token": "at-1", "expires_in": g.expires_in })),
        )
            .into_response()
    }

    async fn get_sub(
        State(g): State<Arc<Google>>,
        Path((_pkg, tok)): Path<(String, String)>,
    ) -> Response {
        let found = g.subs.lock().unwrap().get(&tok).cloned();
        match found {
            Some((code, body)) => {
                (StatusCode::from_u16(code).unwrap(), axum::Json(body)).into_response()
            }
            None => StatusCode::NOT_FOUND.into_response(),
        }
    }

    /// The mocked token endpoint and Android Publisher API; the verifier on them with `clock`.
    async fn verifier(g: &Arc<Google>, clock: Arc<FixedClock>) -> GooglePlayVerifier {
        let app = Router::new()
            .route("/token", post(token))
            .route(
                "/applications/{pkg}/purchases/subscriptionsv2/tokens/{tok}",
                get(get_sub),
            )
            .route(
                "/applications/{pkg}/purchases/products/{product}/tokens/{tok}",
                get(|Path((_p, _pr, tok)): Path<(String, String, String)>| async move {
                    if tok == "p-ok" {
                        axum::Json(json!({
                            "purchaseState": 0, "orderId": "GPA.1", "obfuscatedExternalAccountId": "member-1",
                        }))
                        .into_response()
                    } else {
                        StatusCode::GONE.into_response()
                    }
                }),
            )
            .route(
                "/applications/{pkg}/purchases/subscriptions/{product}/tokens/{tail}",
                post(
                    |State(g): State<Arc<Google>>, Path((_p, _pr, tail)): Path<(String, String, String)>| async move {
                        // `{token}:acknowledge` is one path segment.
                        match tail.strip_suffix(":acknowledge") {
                            Some(tok) if tok != "unknown" => {
                                g.acks.lock().unwrap().push(tok.to_owned());
                                axum::Json(json!({})).into_response()
                            }
                            _ => StatusCode::NOT_FOUND.into_response(),
                        }
                    },
                ),
            )
            .with_state(g.clone());
        let base = serve(app).await;
        let account = json!({
            "client_email": "sa@project.iam.gserviceaccount.com", "private_key": GOOGLE_KEY,
            "token_uri": format!("{base}/token"),
        });
        GooglePlayVerifier::with_clock(
            Config {
                package_name: PACKAGE.into(),
                service_account: account.to_string(),
                pubsub_audience: AUDIENCE.into(),
                pubsub_service_email: EMAIL.into(),
            },
            clock,
        )
        .with_api_base(base)
    }

    fn sub_body(state: &str, expires: DateTime<Utc>) -> Value {
        json!({
            "subscriptionState": state, "startTime": "2026-01-01T00:00:00Z",
            "acknowledgementState": "ACKNOWLEDGEMENT_STATE_PENDING",
            "externalAccountIdentifiers": { "obfuscatedExternalAccountId": "member-1" },
            "lineItems": [{
                "productId": "bp_premium_1m", "expiryTime": expires.to_rfc3339(),
                "latestSuccessfulOrderId": "GPA.1-1",
                "autoRenewingPlan": { "autoRenewEnabled": true },
            }],
        })
    }

    fn clock() -> Arc<FixedClock> {
        Arc::new(FixedClock::new(Utc::now()))
    }

    #[tokio::test]
    async fn googleplay_contract() {
        let g = Google::new();
        let now = Utc::now();
        g.subs.lock().unwrap().insert(
            "tok-1".into(),
            (
                200,
                sub_body("SUBSCRIPTION_STATE_ACTIVE", now + Days::days(30)),
            ),
        );
        let v = verifier(&g, clock()).await;
        assert_eq!(contract::google_play_rejects_bad_push(&v).await, Ok(()));
        assert_eq!(
            contract::google_play_unknown_token_is_invalid(&v, "unknown").await,
            Ok(())
        );
        assert_eq!(
            contract::google_play_subscription_keeps_token(&v, "tok-1").await,
            Ok(())
        );
        assert_eq!(g.acks.lock().unwrap().as_slice(), ["tok-1"]);
        // A one-time product purchase.
        let p = v.product("coins", "p-ok").await.unwrap();
        assert_eq!(
            (p.purchase_state, p.order_id.as_str(), p.account_id.as_str()),
            (0, "GPA.1", "member-1")
        );
        assert_eq!(v.product("coins", "gone").await, Err(StoreError::Invalid));
        // Unconfigured: Unavailable and no push accepted.
        let off = GooglePlayVerifier::new(Config::default());
        assert_eq!(off.subscription("t").await, Err(StoreError::Unavailable));
        assert_eq!(contract::google_play_rejects_bad_push(&off).await, Ok(()));
    }

    #[tokio::test]
    async fn subscription_states() {
        let g = Google::new();
        let c = clock();
        let now = c.now();
        let future = now + Days::days(10);
        let past = now - Days::days(1);
        let cases = [
            (
                "SUBSCRIPTION_STATE_ACTIVE",
                future,
                StoreTransactionStatus::Active,
            ),
            // Canceled by the member keeps access until the paid period ends.
            (
                "SUBSCRIPTION_STATE_CANCELED",
                future,
                StoreTransactionStatus::Active,
            ),
            (
                "SUBSCRIPTION_STATE_CANCELED",
                past,
                StoreTransactionStatus::Expired,
            ),
            (
                "SUBSCRIPTION_STATE_ACTIVE",
                past,
                StoreTransactionStatus::Expired,
            ),
            (
                "SUBSCRIPTION_STATE_IN_GRACE_PERIOD",
                future,
                StoreTransactionStatus::Grace,
            ),
            (
                "SUBSCRIPTION_STATE_ON_HOLD",
                future,
                StoreTransactionStatus::OnHold,
            ),
            (
                "SUBSCRIPTION_STATE_PAUSED",
                future,
                StoreTransactionStatus::OnHold,
            ),
            (
                "SUBSCRIPTION_STATE_EXPIRED",
                past,
                StoreTransactionStatus::Expired,
            ),
            (
                "SUBSCRIPTION_STATE_PENDING",
                future,
                StoreTransactionStatus::Expired,
            ),
        ];
        for (i, (state, expires, _)) in cases.iter().enumerate() {
            g.subs
                .lock()
                .unwrap()
                .insert(format!("t{i}"), (200, sub_body(state, *expires)));
        }
        let v = verifier(&g, c).await;
        for (i, (state, _, want)) in cases.iter().enumerate() {
            let s = v.subscription(&format!("t{i}")).await.unwrap();
            assert_eq!(s.status, *want, "{state}");
            assert_eq!(s.original_transaction_id, format!("t{i}"));
            assert_eq!(s.product_id, "bp_premium_1m");
            assert_eq!(s.account_token, "member-1");
            assert_eq!(s.transaction_id, "GPA.1-1");
            // Only a live ACTIVE / GRACE state renews.
            assert_eq!(
                s.auto_renew,
                matches!(
                    *state,
                    "SUBSCRIPTION_STATE_ACTIVE" | "SUBSCRIPTION_STATE_IN_GRACE_PERIOD"
                ),
                "{state}"
            );
            assert_eq!(
                s.grace_expires_at.is_some(),
                *want == StoreTransactionStatus::Grace
            );
            // Pending grants nothing: flagged so, and its status is not Active.
            assert_eq!(s.pending, *state == "SUBSCRIPTION_STATE_PENDING");
            assert!(!s.acknowledged);
        }
        // A test purchase is Sandbox, offer tags give the trial and promo types (SUB-25), a
        // linked purchase token and the acknowledged state are carried.
        let mut b = sub_body("SUBSCRIPTION_STATE_ACTIVE", future);
        b["testPurchase"] = json!({});
        b["linkedPurchaseToken"] = json!("old-token");
        b["acknowledgementState"] = json!("ACKNOWLEDGEMENT_STATE_ACKNOWLEDGED");
        b["lineItems"][0]["offerDetails"] = json!({ "offerTags": ["trial"] });
        g.subs
            .lock()
            .unwrap()
            .insert("trial".into(), (200, b.clone()));
        b["lineItems"][0]["offerDetails"] = json!({ "offerTags": ["promo"] });
        g.subs.lock().unwrap().insert("promo".into(), (200, b));
        let t = v.subscription("trial").await.unwrap();
        assert_eq!(t.environment, StoreEnvironment::Sandbox);
        assert!(t.is_trial && t.acknowledged);
        assert_eq!(t.offer_type, Some(StoreOfferType::Introductory));
        assert_eq!(t.linked_purchase_token, "old-token");
        let p = v.subscription("promo").await.unwrap();
        assert!(!p.is_trial);
        assert_eq!(p.offer_type, Some(StoreOfferType::OfferCode));
        // A body without a line item or an expiry is not a purchase.
        g.subs.lock().unwrap().insert(
            "empty".into(),
            (
                200,
                json!({ "subscriptionState": "SUBSCRIPTION_STATE_ACTIVE" }),
            ),
        );
        assert_eq!(v.subscription("empty").await, Err(StoreError::Invalid));
    }

    #[tokio::test]
    async fn error_mapping() {
        let g = Google::new();
        for (tok, code) in [
            ("c400", 400),
            ("c404", 404),
            ("c410", 410),
            ("c500", 500),
            ("c503", 503),
            ("c403", 403),
        ] {
            g.subs.lock().unwrap().insert(tok.into(), (code, json!({})));
        }
        let v = verifier(&g, clock()).await;
        for tok in ["c400", "c404", "c410"] {
            assert_eq!(v.subscription(tok).await, Err(StoreError::Invalid), "{tok}");
        }
        for tok in ["c500", "c503", "c403"] {
            assert_eq!(
                v.subscription(tok).await,
                Err(StoreError::Unavailable),
                "{tok}"
            );
        }
        // A token endpoint that fails makes every call Unavailable.
        let bad = Arc::new(Google {
            token_status: 500,
            ..Arc::try_unwrap(Google::new()).ok().unwrap()
        });
        let v = verifier(&bad, clock()).await;
        assert_eq!(v.subscription("c404").await, Err(StoreError::Unavailable));
        // A service account that does not parse is Unavailable too.
        let v = GooglePlayVerifier::new(Config {
            package_name: PACKAGE.into(),
            service_account: "{not json".into(),
            ..Config::default()
        });
        assert_eq!(v.subscription("t").await, Err(StoreError::Unavailable));
    }

    #[tokio::test]
    async fn token_cached() {
        let g = Arc::new(Google {
            expires_in: 3600,
            ..Arc::try_unwrap(Google::new()).ok().unwrap()
        });
        g.subs.lock().unwrap().insert(
            "t".into(),
            (
                200,
                sub_body("SUBSCRIPTION_STATE_ACTIVE", Utc::now() + Days::days(30)),
            ),
        );
        let c = clock();
        let v = verifier(&g, c.clone()).await;
        for _ in 0..3 {
            v.subscription("t").await.unwrap();
        }
        assert_eq!(g.token_calls.load(Ordering::SeqCst), 1);
        // Still cached 58 minutes on.
        c.advance(Duration::from_secs(58 * 60));
        v.subscription("t").await.unwrap();
        assert_eq!(g.token_calls.load(Ordering::SeqCst), 1);
        // A minute before the hour it is renewed.
        c.advance(Duration::from_secs(2 * 60));
        v.subscription("t").await.unwrap();
        assert_eq!(g.token_calls.load(Ordering::SeqCst), 2);
    }

    #[derive(serde::Serialize)]
    struct PushClaims<'a> {
        iss: &'a str,
        aud: &'a str,
        email: &'a str,
        email_verified: bool,
        exp: i64,
    }

    fn push_token(
        kid: &str,
        aud: &str,
        email: &str,
        verified: bool,
        exp: i64,
        iss: &str,
    ) -> String {
        let mut h = Header::new(Algorithm::RS256);
        h.kid = Some(kid.into());
        jsonwebtoken::encode(
            &h,
            &PushClaims {
                iss,
                aud,
                email,
                email_verified: verified,
                exp,
            },
            &EncodingKey::from_rsa_pem(GOOGLE_KEY.as_bytes()).unwrap(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn verify_push() {
        let g = Google::new();
        let v = verifier(&g, clock()).await;
        // Google's key for kid `k1`, as fetched (the cache is warm, so no network).
        {
            let key = DecodingKey::from_rsa_pem(GOOGLE_PUB.as_bytes()).unwrap();
            let mut certs = v.certs.lock().await;
            certs.keys.insert("k1".into(), key);
            certs.fetched_at = Some(std::time::Instant::now());
        }
        let exp = Utc::now().timestamp() + 600;
        let good = |t: String| format!("Bearer {t}");
        let ok = push_token(
            "k1",
            AUDIENCE,
            EMAIL,
            true,
            exp,
            "https://accounts.google.com",
        );
        assert!(v.verify_push(&good(ok.clone())).await);
        assert!(v.verify_push(&format!("bearer   {ok}")).await);
        assert!(
            v.verify_push(&good(push_token(
                "k1",
                AUDIENCE,
                "PUSH@project.iam.gserviceaccount.com",
                true,
                exp,
                "accounts.google.com"
            )))
            .await,
            "email compares case-insensitively; both issuers accepted"
        );
        // Wrong audience, wrong or unverified email, other issuer, expired, unknown kid.
        for bad in [
            push_token(
                "k1",
                "https://elsewhere.test",
                EMAIL,
                true,
                exp,
                "accounts.google.com",
            ),
            push_token(
                "k1",
                AUDIENCE,
                "other@project.iam.gserviceaccount.com",
                true,
                exp,
                "accounts.google.com",
            ),
            push_token("k1", AUDIENCE, EMAIL, false, exp, "accounts.google.com"),
            push_token("k1", AUDIENCE, EMAIL, true, exp, "https://evil.test"),
            push_token(
                "k1",
                AUDIENCE,
                EMAIL,
                true,
                Utc::now().timestamp() - 10,
                "accounts.google.com",
            ),
            push_token("zz", AUDIENCE, EMAIL, true, exp, "accounts.google.com"),
        ] {
            assert!(!v.verify_push(&good(bad)).await);
        }
        // A token signed by another key does not verify.
        let mut tampered: Vec<String> = ok.split('.').map(str::to_owned).collect();
        tampered[1] = tampered[1].replacen('e', "f", 1);
        assert!(!v.verify_push(&good(tampered.join("."))).await);
        // Headers that are not a bearer token.
        for h in ["", "Bearer", "Bearer ", "Basic abc", &ok] {
            assert!(!v.verify_push(h).await, "{h:?}");
        }
        // No audience or service email configured: nothing verifies.
        let unset = GooglePlayVerifier::new(Config {
            package_name: PACKAGE.into(),
            ..Config::default()
        });
        assert!(!unset.verify_push(&good(ok)).await);
    }
}
