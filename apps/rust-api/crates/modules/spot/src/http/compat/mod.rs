//! The compat API (trading-api.md XAP-30, XAP-31, exchange.md EXC-100): the spot surface in the
//! widespread `/api/v3` layout over the same use cases as the native API, and the user data
//! stream on `/ws/<listenKey>`. It is served outside `/v1` and outside the OpenAPI contract
//! (`Module::extra_router`); errors are `{ code, msg }` ([`error`]).
//!
//! - [`error`]: the error body and the code table.
//! - [`params`]: query and form parameters.
//! - `public`: ping, time, exchangeInfo, depth, trades, klines, ticker/24hr.
//! - `trade`: signed order, openOrders, allOrders, myTrades and account.
//! - `stream`: the listen key and the WebSocket.
//!
//! Contract: `packages/compat-contract` runs a ccxt client against it (XAP-32).

pub mod error;
pub mod params;
mod public;
mod shape;
mod stream;
mod trade;

use std::sync::Arc;

use axum::Router;
use axum::body::to_bytes;
use axum::extract::Request;
use axum::routing::{any, get, post};
use oxb_kernel_core::signing::compat_payload;
use oxb_kernel_http::RequestContext;
use oxb_mod_apikeys_port::{
    ApiKeyScope, ApiPrincipal, HEADER_API_KEY, KeyRequest, RateClass, SignedRequest,
};
use serde_json::Value;

use crate::app::{Signer, UseCases, Wallet};
use error::Fail;
use params::Params;

/// The largest compat request body.
const BODY_MAX: usize = 64 * 1024;

/// What a compat handler returns.
pub type Reply = Result<axum::Json<Value>, Fail>;

/// The state of the compat routes.
pub struct Compat {
    pub(crate) cases: Arc<UseCases>,
    pub(crate) signer: Arc<dyn Signer>,
    pub(crate) wallet: Arc<dyn Wallet>,
}

/// A request read once: its parameters and, for a signed one, who it acts for.
pub(crate) struct Call {
    pub params: Params,
    pub principal: Option<ApiPrincipal>,
}

impl Call {
    /// The member of a signed call.
    pub fn member(&self) -> Result<uuid::Uuid, Fail> {
        self.principal
            .as_ref()
            .map(|p| p.member_id)
            .ok_or_else(|| Fail::new(401, -2014, "API-key format invalid."))
    }
}

impl Compat {
    /// Reads the parameters of an unsigned request.
    pub(crate) async fn open(req: Request) -> Result<Call, Fail> {
        let (parts, body) = req.into_parts();
        let body = to_bytes(body, BODY_MAX)
            .await
            .map_err(|_| Fail::new(400, -1100, "The request body is too large."))?;
        let query = parts.uri.query().unwrap_or("");
        let body = String::from_utf8_lossy(&body);
        Ok(Call {
            params: Params::parse(query, &body),
            principal: None,
        })
    }

    /// Reads and verifies a signed request (XAP-7): the API key header, `timestamp`,
    /// `recvWindow` and `signature` parameters over the query string and the body.
    pub(crate) async fn signed(
        &self,
        ctx: &RequestContext,
        req: Request,
        class: RateClass,
        scope: ApiKeyScope,
    ) -> Result<Call, Fail> {
        let (parts, body) = req.into_parts();
        let body = to_bytes(body, BODY_MAX)
            .await
            .map_err(|_| Fail::new(400, -1100, "The request body is too large."))?;
        let body = String::from_utf8_lossy(&body).into_owned();
        let query = parts.uri.query().unwrap_or("").to_owned();
        let api_key = api_key(&parts.headers)?;
        // parameters in the query, or all of them in a form body (XAP-7: the signed payload is
        // the query without `signature` followed by the body)
        let (payload, signature) = if query.is_empty() {
            compat_payload(&body, "")
        } else {
            compat_payload(&query, &body)
        };
        let params = Params::parse(&query, &body);
        let signature = signature
            .map(|s| s.to_owned())
            .or_else(|| params.get("signature").map(str::to_owned))
            .ok_or_else(|| Fail::missing("signature"))?;
        let timestamp = params
            .int("timestamp")?
            .ok_or_else(|| Fail::missing("timestamp"))?;
        let principal = self
            .signer
            .verify(&SignedRequest {
                api_key,
                timestamp,
                recv_window: params.int("recvWindow")?,
                signature,
                payload,
                client_ip: ctx.client.ip.clone(),
                class,
                scope,
            })
            .await?;
        Ok(Call {
            params,
            principal: Some(principal),
        })
    }

    /// Reads a request authenticated by the API key header alone (XAP-35: the listen key calls,
    /// which the layout's clients send unsigned): the key must be live, allow the IP and hold
    /// `scope`; the rate limits of `class` apply. Any `timestamp` or `signature` sent is ignored.
    pub(crate) async fn keyed(
        &self,
        ctx: &RequestContext,
        req: Request,
        class: RateClass,
        scope: ApiKeyScope,
    ) -> Result<Call, Fail> {
        let api_key = api_key(req.headers())?;
        let mut call = Self::open(req).await?;
        let principal = self
            .signer
            .verify_key(&KeyRequest {
                api_key,
                client_ip: ctx.client.ip.clone(),
                class,
                scope,
            })
            .await?;
        call.principal = Some(principal);
        Ok(call)
    }
}

/// The API key header, trimmed; 401 `-2014` when absent or empty.
fn api_key(headers: &axum::http::HeaderMap) -> Result<String, Fail> {
    headers
        .get(HEADER_API_KEY)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| Fail::new(401, -2014, "API-key format invalid."))
}

/// The compat routes, the state applied.
pub fn router(compat: Arc<Compat>) -> Router {
    Router::new()
        .route("/api/v3/ping", get(public::ping))
        .route("/api/v3/time", get(public::time))
        .route("/api/v3/exchangeInfo", get(public::exchange_info))
        .route("/api/v3/depth", get(public::depth))
        .route("/api/v3/trades", get(public::trades))
        .route("/api/v3/klines", get(public::klines))
        .route("/api/v3/ticker/24hr", get(public::ticker_24hr))
        .route(
            "/api/v3/order",
            post(trade::new_order)
                .get(trade::query_order)
                .delete(trade::cancel_order),
        )
        .route("/api/v3/openOrders", get(trade::open_orders))
        .route("/api/v3/allOrders", get(trade::all_orders))
        .route("/api/v3/myTrades", get(trade::my_trades))
        .route("/api/v3/account", get(trade::account))
        .route("/api/v3/userDataStream", any(stream::user_data_stream))
        .route("/ws/{listen_key}", get(stream::socket))
        .with_state(compat)
}
