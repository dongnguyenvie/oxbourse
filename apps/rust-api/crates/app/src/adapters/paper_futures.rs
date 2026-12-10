//! `oxb_mod_paper`'s market-maker bot quotes the perps through futures' use cases (PAP-10,
//! PAP-12, ENG-583): type mapping and the choice of module per symbol only, the rules live in the
//! paper module.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_config::Config;
use oxb_kernel_core::{AppError, paging::PageInput};
use oxb_kernel_platform::Deps;
use oxb_mod_futures::app::{CancelAllFuturesOrdersInput, PlaceFuturesOrderInput, UseCases};
use oxb_mod_futures::domain::{MarketStatus, OrderRequest, OrderType, Side, TimeInForce};
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_paper::mm_bot::{Filters, MmFill, MmFillPage, MmMarket, MmOrder, MmOrders, QuoteSide};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::PaperSpotOrders;

/// What every perp symbol ends with (FUT-11: `<BASE><SETTLE>PERP`); the rest names its index.
const PERP_SUFFIX: &str = "PERP";

/// Futures' use cases as the bot's [`MmOrders`], in one-way mode (a member's default, FUT-2).
pub struct PaperFuturesOrders {
    cases: Arc<UseCases>,
    /// The symbols of `ENGINE_SHARDS`: a perp not listed takes no orders.
    shards: Vec<String>,
}

impl PaperFuturesOrders {
    pub fn new(deps: &Deps, cfg: &Config) -> Self {
        let depth = MarketdataModule::new(deps).depth();
        Self::on(
            crate::modules::futures::build(deps, depth).use_cases(),
            cfg.engine.shards.keys().cloned().collect(),
        )
    }

    /// The bot's orders on use cases already built, for the perps of `shards`.
    pub fn on(cases: Arc<UseCases>, shards: Vec<String>) -> Self {
        Self { cases, shards }
    }
}

fn decimal(text: &str, what: &str) -> Result<Decimal, AppError> {
    text.parse()
        .map_err(|e| AppError::internal(format!("futures {what}: {e}")))
}

#[async_trait]
impl MmOrders for PaperFuturesOrders {
    async fn served_markets(&self) -> Result<Vec<MmMarket>, AppError> {
        self.cases
            .list_futures_markets()
            .await?
            .into_iter()
            .filter(|m| m.status == MarketStatus::Trading && self.shards.contains(&m.symbol))
            .filter_map(|m| {
                let index = m.symbol.strip_suffix(PERP_SUFFIX)?.to_owned();
                Some((m, index))
            })
            .map(|(m, index_symbol)| {
                Ok(MmMarket {
                    filters: Filters {
                        tick_size: decimal(&m.tick_size, "tick size")?,
                        step_size: decimal(&m.step_size, "step size")?,
                        min_notional: decimal(&m.min_notional, "minimum notional")?,
                    },
                    symbol: m.symbol,
                    index_symbol,
                })
            })
            .collect()
    }

    async fn place_post_only(&self, o: MmOrder) -> Result<i64, AppError> {
        let side = match o.side {
            QuoteSide::Buy => Side::Buy,
            QuoteSide::Sell => Side::Sell,
        };
        let placed = self
            .cases
            .place_futures_order(PlaceFuturesOrderInput {
                member_id: o.member_id,
                symbol: o.symbol,
                request: OrderRequest {
                    side,
                    order_type: OrderType::Limit,
                    time_in_force: Some(TimeInForce::PostOnly),
                    price: Some(o.price),
                    quantity: Some(o.quantity),
                    reduce_only: false,
                    stop_price: None,
                    working_type: None,
                    close_position: false,
                    take_profit_price: None,
                    stop_loss_price: None,
                },
                client_order_id: None,
                idempotency_key: o.idempotency_key,
            })
            .await?;
        Ok(placed.order.id)
    }

    async fn cancel(&self, member_id: Uuid, _: &str, order_id: i64) -> Result<(), AppError> {
        match self.cases.cancel_futures_order(member_id, order_id).await {
            Ok(_) => Ok(()),
            // filled, cancelled or unknown: nothing left to cancel
            Err(e) if e.code() == oxb_kernel_core::codes::ORDER_NOT_OPEN => Ok(()),
            Err(e) => Err(e),
        }
    }

    async fn cancel_all(&self, member_id: Uuid, symbol: &str) -> Result<(), AppError> {
        self.cases
            .cancel_all_futures_orders(CancelAllFuturesOrdersInput {
                member_id,
                symbol: Some(symbol.to_owned()),
            })
            .await?;
        Ok(())
    }

    async fn has_open_orders(&self, member_id: Uuid, symbol: &str) -> Result<bool, AppError> {
        let input = PageInput {
            first: 1,
            after: None,
        };
        let page = self
            .cases
            .list_futures_open_orders(member_id, Some(symbol), &input)
            .await?;
        Ok(!page.data.is_empty())
    }

    async fn fills(
        &self,
        member_id: Uuid,
        symbol: &str,
        after: Option<String>,
    ) -> Result<MmFillPage, AppError> {
        let input = PageInput { first: 100, after };
        let page = self
            .cases
            .list_futures_my_trades(member_id, Some(symbol), &input)
            .await?;
        let fills = page
            .data
            .iter()
            .map(|t| {
                Ok(MmFill {
                    id: t.id,
                    side: if t.side == Side::Buy.as_str() {
                        QuoteSide::Buy
                    } else {
                        QuoteSide::Sell
                    },
                    quantity: decimal(&t.quantity, "trade quantity")?,
                })
            })
            .collect::<Result<_, AppError>>()?;
        let next = page
            .page_info
            .has_next_page
            .then_some(page.page_info.end_cursor)
            .flatten();
        Ok(MmFillPage { fills, next })
    }
}

/// Every market the bot may quote: spot's, and futures' for a symbol ending in `PERP` (PAP-12).
pub struct PaperOrders {
    spot: PaperSpotOrders,
    futures: PaperFuturesOrders,
}

impl PaperOrders {
    pub fn new(deps: &Deps, cfg: &Config) -> Self {
        Self {
            spot: PaperSpotOrders::new(deps, cfg),
            futures: PaperFuturesOrders::new(deps, cfg),
        }
    }

    fn of(&self, symbol: &str) -> &dyn MmOrders {
        if symbol.ends_with(PERP_SUFFIX) {
            &self.futures
        } else {
            &self.spot
        }
    }
}

#[async_trait]
impl MmOrders for PaperOrders {
    async fn served_markets(&self) -> Result<Vec<MmMarket>, AppError> {
        let mut markets = self.spot.served_markets().await?;
        markets.extend(self.futures.served_markets().await?);
        Ok(markets)
    }

    async fn place_post_only(&self, order: MmOrder) -> Result<i64, AppError> {
        self.of(&order.symbol).place_post_only(order).await
    }

    async fn cancel(&self, member_id: Uuid, symbol: &str, order_id: i64) -> Result<(), AppError> {
        self.of(symbol).cancel(member_id, symbol, order_id).await
    }

    async fn cancel_all(&self, member_id: Uuid, symbol: &str) -> Result<(), AppError> {
        self.of(symbol).cancel_all(member_id, symbol).await
    }

    async fn has_open_orders(&self, member_id: Uuid, symbol: &str) -> Result<bool, AppError> {
        self.of(symbol).has_open_orders(member_id, symbol).await
    }

    async fn fills(
        &self,
        member_id: Uuid,
        symbol: &str,
        after: Option<String>,
    ) -> Result<MmFillPage, AppError> {
        self.of(symbol).fills(member_id, symbol, after).await
    }
}
