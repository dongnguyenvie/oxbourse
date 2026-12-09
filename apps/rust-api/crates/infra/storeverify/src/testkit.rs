//! Test support of the drivers: a local HTTP server standing in for a store API, and the
//! throwaway PKI of `tests/fixtures` (see `gen.sh`) that stands in for the Apple chain.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::Router;
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use tokio::net::TcpListener;

pub const ROOT: &str = include_str!("../tests/fixtures/root.der.b64");
pub const OTHER_ROOT: &str = include_str!("../tests/fixtures/other_root.der.b64");
pub const INTER: &str = include_str!("../tests/fixtures/inter.der.b64");
pub const LEAF: &str = include_str!("../tests/fixtures/leaf.der.b64");
pub const LEAF_NO_MARKER: &str = include_str!("../tests/fixtures/leaf_nomarker.der.b64");
pub const LEAF_KEY: &str = include_str!("../tests/fixtures/leaf.p8");
pub const API_KEY: &str = include_str!("../tests/fixtures/api.p8");
pub const GOOGLE_PUB: &str = include_str!("../tests/fixtures/google_sa.pub.pem");
pub const GOOGLE_KEY: &str = include_str!("../tests/fixtures/google_sa.pem");

/// Serves `app` on a free local port; the base URL (`http://127.0.0.1:port`).
pub async fn serve(app: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

/// A compact ES256 JWS of `payload` signed with the fixture leaf key, `x5c` set to `chain`
/// (standard base64 DER, leaf first), like Apple's signed transactions and notifications.
pub fn sign_apple(payload: &serde_json::Value, chain: &[&str]) -> String {
    let mut header = Header::new(Algorithm::ES256);
    header.x5c = Some(chain.iter().map(|c| c.trim().to_owned()).collect());
    jsonwebtoken::encode(
        &header,
        payload,
        &EncodingKey::from_ec_pem(LEAF_KEY.as_bytes()).unwrap(),
    )
    .unwrap()
}

/// [`sign_apple`] with the valid chain leaf, intermediate, root.
pub fn sign_apple_valid(payload: &serde_json::Value) -> String {
    sign_apple(payload, &[LEAF, INTER, ROOT])
}
