//! The compat futures API (trading-api.md XAP-30, XAP-31, XAP-36, exchange.md EXC-100): the
//! USDT-M surface in the widespread `/fapi/v1` layout over the same use cases as the native API,
//! and the user data stream on `/fapi/ws/<listenKey>`. It is served outside `/v1` and outside the
//! OpenAPI contract (`Module::extra_router`); errors are `{ code, msg }` ([`error`]).
//!
//! - [`error`]: the error body and the code table.
//! - [`params`]: query and form parameters.
//! - `public`: ping, time, exchangeInfo, depth, klines, premiumIndex, fundingRate.
//! - `trade`: signed order, openOrders, allOrders, userTrades, positionRisk, leverage, marginType,
//!   positionSide/dual and leverageBracket.
//! - `stream`: the listen key and the WebSocket.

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

use crate::app::{Signer, UseCases};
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
    /// Reads a request authenticated by the API key header alone (XAP-35, XAP-37: the listen key
    /// calls, which the layout's clients send unsigned): the key must be live, allow the IP and
    /// hold `scope`; the rate limits of `class` apply. Any `timestamp` or `signature` sent is
    /// ignored.
    pub(crate) async fn keyed(
        &self,
        ctx: &RequestContext,
        req: Request,
        class: RateClass,
        scope: ApiKeyScope,
    ) -> Result<Call, Fail> {
        let api_key = req
            .headers()
            .get(HEADER_API_KEY)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Fail::new(401, -2014, "API-key format invalid."))?
            .to_owned();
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
        let api_key = parts
            .headers
            .get(HEADER_API_KEY)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Fail::new(401, -2014, "API-key format invalid."))?
            .to_owned();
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
}

/// The compat routes, the state applied.
pub fn router(compat: Arc<Compat>) -> Router {
    Router::new()
        .route("/fapi/v1/ping", get(public::ping))
        .route("/fapi/v1/time", get(public::time))
        .route("/fapi/v1/exchangeInfo", get(public::exchange_info))
        .route("/fapi/v1/depth", get(public::depth))
        .route("/fapi/v1/klines", get(public::klines))
        .route("/fapi/v1/premiumIndex", get(public::premium_index))
        .route("/fapi/v1/fundingRate", get(public::funding_rate))
        .route(
            "/fapi/v1/order",
            post(trade::new_order)
                .get(trade::query_order)
                .delete(trade::cancel_order),
        )
        .route("/fapi/v1/openOrders", get(trade::open_orders))
        .route("/fapi/v1/allOrders", get(trade::all_orders))
        .route("/fapi/v1/userTrades", get(trade::user_trades))
        .route("/fapi/v1/positionRisk", get(trade::position_risk))
        .route("/fapi/v1/leverage", post(trade::set_leverage))
        .route("/fapi/v1/marginType", post(trade::margin_type))
        .route(
            "/fapi/v1/positionSide/dual",
            get(trade::position_mode).post(trade::set_position_mode),
        )
        .route("/fapi/v1/leverageBracket", get(trade::leverage_bracket))
        .route("/fapi/v1/listenKey", any(stream::listen_key))
        .route("/fapi/ws/{listen_key}", get(stream::socket))
        .with_state(compat)
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`the_futures_compat_signed_endpoints_and_user_stream`, OXB-15.37, XAP-30, XAP-31).
