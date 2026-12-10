//! What the futures operations return: a market (FUT-11), an order (SPT-12), a fill of the member
//! (FUT-13) and a position at the mark (FUT-14). Decimals are normalized strings.

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::domain::position::entry_price;
use crate::domain::{
    Figures, MarginType, Market, MarketStatus, OrderStatus, PlaceResult, PositionSide,
    PositionState,
};
use crate::infra::{OrderRow, TradeRow};

/// Trims the trailing zeros of a stored decimal (`1.500000000000000000` → `1.5`).
pub(crate) fn trim(d: String) -> String {
    if !d.contains('.') {
        return d;
    }
    let t = d.trim_end_matches('0').trim_end_matches('.');
    t.to_owned()
}

/// A market's last 24 hours of trades (FUT-24), decimals as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats24h {
    /// From the first trade price of the window to the last, percent with 2 decimals.
    pub price_change_pct: String,
    pub high: String,
    pub low: String,
    /// Base quantity.
    pub volume: String,
    /// Quote value.
    pub quote_volume: String,
}

/// A perp market.
#[derive(Debug, Clone, PartialEq)]
pub struct FuturesMarket {
    pub symbol: String,
    pub base_code: String,
    pub settle_asset_id: Uuid,
    pub tick_size: String,
    pub step_size: String,
    pub min_notional: String,
    pub maker_fee_bps: u32,
    pub taker_fee_bps: u32,
    pub max_leverage: u32,
    pub mmr_bps: u32,
    /// The risk-limit tiers, ascending (RSK-50).
    pub brackets: Vec<FuturesBracket>,
    pub status: MarketStatus,
    pub last_price: Option<String>,
    pub mark_price: Option<String>,
    /// The last 24 hours (FUT-24); filled by `listFuturesMarkets`.
    pub stats_24h: Option<Stats24h>,
}

/// One risk-limit tier of a perp market (RSK-6, RSK-50). Amounts are settle-asset decimals.
#[derive(Debug, Clone, PartialEq)]
pub struct FuturesBracket {
    /// 1 for the lowest notional.
    pub bracket: u32,
    /// The cap of the bracket below (exclusive); 0 for the first.
    pub notional_floor: String,
    /// Highest notional of the bracket (inclusive); `None` for the last.
    pub notional_cap: Option<String>,
    pub max_leverage: u32,
    pub mmr_bps: u32,
    /// The deduction that keeps the maintenance margin continuous at the floor (RSK-6).
    pub maintenance_amount: String,
}

impl FuturesMarket {
    pub(crate) fn of(m: &Market, mark: Option<u64>) -> Self {
        Self {
            symbol: m.symbol.clone(),
            base_code: m.base_code.clone(),
            settle_asset_id: m.settle_asset_id,
            tick_size: m.tick_size.normalize().to_string(),
            step_size: m.step_size.normalize().to_string(),
            min_notional: m.min_notional.normalize().to_string(),
            maker_fee_bps: m.maker_fee_bps,
            taker_fee_bps: m.taker_fee_bps,
            max_leverage: m.max_leverage(),
            mmr_bps: m.mmr_bps(),
            brackets: m
                .tiers()
                .iter()
                .map(|t| FuturesBracket {
                    bracket: t.number,
                    notional_floor: m.amount(t.notional_floor).to_string(),
                    notional_cap: t.bracket.notional_cap.map(|c| m.amount(c).to_string()),
                    max_leverage: t.bracket.max_leverage,
                    mmr_bps: t.bracket.mmr_bps,
                    maintenance_amount: m.maintenance_amount(t.maintenance_amount_bps).to_string(),
                })
                .collect(),
            status: m.status,
            last_price: m.last_price.map(|p| p.normalize().to_string()),
            mark_price: mark.map(|t| m.price(t).to_string()),
            stats_24h: None,
        }
    }
}

/// A member's perp order and its state.
#[derive(Debug, Clone, PartialEq)]
pub struct FuturesOrder {
    pub id: i64,
    pub member_id: Uuid,
    pub symbol: String,
    pub client_order_id: Option<String>,
    pub side: String,
    pub order_type: String,
    pub time_in_force: Option<String>,
    pub price: Option<String>,
    pub quantity: String,
    pub reduce_only: bool,
    pub leverage: u32,
    pub executed_quantity: String,
    pub cumulative_quote_quantity: String,
    pub status: OrderStatus,
    pub reject_reason: Option<String>,
    /// The stop price of a conditional order (FUT-18).
    pub stop_price: Option<String>,
    /// `mark` or `last`, a conditional order only.
    pub working_type: Option<String>,
    pub close_position: bool,
    /// The order a TP/SL is attached to (FUT-8).
    pub parent_order_id: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// The position the order trades: `both` (one-way), `long` or `short` (RSK-53).
    pub position_side: PositionSide,
}

impl From<OrderRow> for FuturesOrder {
    fn from(r: OrderRow) -> Self {
        Self {
            id: r.id,
            member_id: r.member_id,
            symbol: r.symbol,
            client_order_id: r.client_order_id,
            side: r.side,
            order_type: r.order_type,
            time_in_force: r.time_in_force,
            price: r.price.map(trim),
            quantity: trim(r.quantity),
            reduce_only: r.reduce_only,
            leverage: u32::try_from(r.leverage).unwrap_or(1),
            executed_quantity: trim(r.executed_quantity),
            cumulative_quote_quantity: trim(r.cumulative_quote_quantity),
            status: OrderStatus::parse(&r.status),
            reject_reason: r.reject_reason,
            stop_price: r.stop_price.map(trim),
            working_type: r.working_type,
            close_position: r.close_position,
            parent_order_id: r.parent_order_id,
            created_at: r.created_at,
            updated_at: r.updated_at,
            position_side: PositionSide::parse(&r.position_side).unwrap_or(PositionSide::Both),
        }
    }
}

impl FuturesOrder {
    /// The order as the engine's answer left it (XAP-5), before the projection catches up.
    pub(crate) fn answered(mut self, market: &Market, r: &PlaceResult, at: DateTime<Utc>) -> Self {
        self.status = r.status;
        if let Some(reason) = r.reject_reason {
            self.reject_reason = Some(reason.to_owned());
        }
        self.executed_quantity = market.quantity(r.filled).to_string();
        self.cumulative_quote_quantity = market
            .amount(i128::try_from(r.quote).unwrap_or(i128::MAX))
            .to_string();
        self.updated_at = at;
        self
    }
}

/// One perp fill of the member, from its side; fee and realized `PnL` in the settle asset.
#[derive(Debug, Clone, PartialEq)]
pub struct FuturesTrade {
    pub id: i64,
    pub symbol: String,
    pub order_id: i64,
    pub side: String,
    pub is_maker: bool,
    pub price: String,
    pub quantity: String,
    pub quote_quantity: String,
    pub fee: String,
    pub realized_pnl: String,
    pub created_at: DateTime<Utc>,
    /// The position side the fill settled on (RSK-53).
    pub position_side: PositionSide,
}

impl FuturesTrade {
    /// The row with its minor-unit fee and `PnL` in `market`'s settle units.
    pub(crate) fn of(r: TradeRow, market: Option<&Market>) -> Self {
        let units = |text: String| match (market, super::gateway::minor(&text, "trade")) {
            (Some(m), Ok(v)) => m.amount(v).to_string(),
            _ => trim(text),
        };
        Self {
            id: r.id,
            symbol: r.symbol,
            order_id: r.order_id,
            side: r.side,
            is_maker: r.is_maker,
            price: trim(r.price),
            quantity: trim(r.quantity),
            quote_quantity: trim(r.quote_quantity),
            fee: units(r.fee),
            realized_pnl: units(r.realized_pnl),
            created_at: r.created_at,
            position_side: PositionSide::parse(&r.position_side).unwrap_or(PositionSide::Both),
        }
    }
}

/// A member's isolated position at the mark (FUT-14).
#[derive(Debug, Clone, PartialEq)]
pub struct FuturesPosition {
    pub symbol: String,
    /// `long`, `short` or `flat`.
    pub direction: &'static str,
    pub quantity: String,
    pub entry_price: Option<String>,
    pub mark_price: Option<String>,
    pub notional: Option<String>,
    pub unrealized_pnl: Option<String>,
    pub margin: String,
    pub leverage: u32,
    pub maintenance_margin: Option<String>,
    /// Maintenance margin / equity, a decimal fraction (1 = liquidatable).
    pub margin_ratio: Option<String>,
    pub liquidation_price: Option<String>,
    pub realized_pnl: String,
    pub updated_at: DateTime<Utc>,
    /// `ISOLATED` or `CROSS` (RSK-51).
    pub margin_type: &'static str,
    /// The position side: `both` (one-way), `long` or `short` (hedge mode, RSK-53).
    pub position_side: PositionSide,
    /// The ADL queue quintile (RSK-52): 5 first in line .. 1 last, 0 outside the queue.
    pub adl_quintile: u8,
}

impl FuturesPosition {
    /// The view of a hedge position (RSK-53); [`FuturesPosition::of`] is the one-way `both`.
    #[must_use]
    pub(crate) fn on_side(mut self, side: PositionSide) -> Self {
        self.position_side = side;
        self
    }

    pub(crate) fn of(
        market: &Market,
        p: &PositionState,
        mark: Option<u64>,
        figures: Option<Figures>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        let qptl = market.spec().map(|s| s.quote_per_tick_lot).unwrap_or(1);
        let amount = |v: i128| market.amount(v).to_string();
        Self {
            symbol: market.symbol.clone(),
            direction: match p.size {
                0 => "flat",
                s if s > 0 => "long",
                _ => "short",
            },
            quantity: market.quantity(p.lots()).to_string(),
            entry_price: entry_price(p, qptl, market.tick_size).map(|d| d.to_string()),
            mark_price: mark.map(|t| market.price(t).to_string()),
            notional: figures.map(|f| amount(f.notional)),
            unrealized_pnl: figures.map(|f| amount(f.unrealized_pnl)),
            margin: amount(p.margin),
            leverage: p.leverage,
            maintenance_margin: figures.map(|f| amount(f.maintenance_margin)),
            margin_ratio: figures.and_then(|f| f.margin_ratio_bps).map(|bps| {
                Decimal::new(i64::try_from(bps).unwrap_or(i64::MAX), 4)
                    .normalize()
                    .to_string()
            }),
            liquidation_price: figures
                .and_then(|f| f.liquidation_ticks)
                .map(|t| market.price(t).to_string()),
            realized_pnl: amount(p.realized_pnl),
            updated_at,
            margin_type: MarginType::Isolated.as_api(),
            position_side: PositionSide::Both,
            adl_quintile: 0,
        }
    }

    /// The position at its ADL queue quintile (RSK-52).
    #[must_use]
    pub(crate) fn with_adl_quintile(mut self, quintile: u8) -> Self {
        self.adl_quintile = quintile;
        self
    }

    /// The position under `margin_type` (RSK-51): a cross position has no liquidation price of
    /// its own, the account's ratio decides (its margin ratio stays the position's own, the order
    /// in which the account's positions are liquidated).
    #[must_use]
    pub(crate) fn with_margin_type(mut self, margin_type: MarginType) -> Self {
        self.margin_type = margin_type.as_api();
        if margin_type == MarginType::Cross {
            self.liquidation_price = None;
        }
        self
    }
}
