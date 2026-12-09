//! The bodies the staff operations share.

use chrono::{DateTime, Utc};
use oxb_kernel_http::RequestContext;
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::{AdminMeta, AdminRound, AdminSymbol};

/// A symbol with its limits, money in minor units of the quote asset as digits.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminBinarySymbol)]
pub struct AdminSymbolBody {
    #[schema(format = Uuid)]
    id: String,
    /// e.g. `BTC-USDT-1M`
    code: String,
    /// The index the rounds are priced on, e.g. `BTC-USDT`
    index_symbol: String,
    /// 60 or 300
    #[schema(format = Int64)]
    round_seconds: i64,
    /// e.g. `0.8500`
    payout_rate: String,
    min_stake: String,
    max_stake: String,
    /// The most a round may owe to one side
    max_exposure: String,
    enabled: bool,
    updated_at: DateTime<Utc>,
}

impl From<AdminSymbol> for AdminSymbolBody {
    fn from(s: AdminSymbol) -> Self {
        Self {
            id: s.id.to_string(),
            code: s.code,
            index_symbol: s.index_symbol,
            round_seconds: s.round_seconds,
            payout_rate: s.payout_rate,
            min_stake: s.min_stake,
            max_stake: s.max_stake,
            max_exposure: s.max_exposure,
            enabled: s.enabled,
            updated_at: s.updated_at,
        }
    }
}

/// A round with its prices, totals and settlement status.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminBinaryRound)]
pub struct AdminRoundBody {
    #[schema(format = Uuid)]
    id: String,
    symbol: String,
    /// `scheduled`, `open`, `locked`, `settling`, `settled` or `void`
    status: String,
    opens_at: DateTime<Utc>,
    locks_at: DateTime<Utc>,
    settles_at: DateTime<Utc>,
    payout_rate: String,
    #[schema(required = true)]
    open_price: Option<String>,
    #[schema(required = true)]
    close_price: Option<String>,
    up_stake: String,
    down_stake: String,
    up_potential: String,
    down_potential: String,
}

impl From<AdminRound> for AdminRoundBody {
    fn from(r: AdminRound) -> Self {
        Self {
            id: r.id.to_string(),
            symbol: r.symbol,
            status: r.status,
            opens_at: r.opens_at,
            locks_at: r.locks_at,
            settles_at: r.settles_at,
            payout_rate: r.payout_rate,
            open_price: r.open_price,
            close_price: r.close_price,
            up_stake: r.up_stake,
            down_stake: r.down_stake,
            up_potential: r.up_potential,
            down_potential: r.down_potential,
        }
    }
}

/// The client of the request, for the audit log.
pub(super) fn meta(ctx: RequestContext) -> AdminMeta {
    AdminMeta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    }
}
