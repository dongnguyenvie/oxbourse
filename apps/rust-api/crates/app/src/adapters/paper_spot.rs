//! `oxb_mod_paper`'s market-maker bot places and reads orders through spot's use cases and reads
//! the index log (PAP-10, ENG-583): type mapping only, the rules live in the paper module.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_index::{IndexLog, eventlog::EventLogIndex};
use oxb_kernel_config::Config;
use oxb_kernel_core::{AppError, paging::PageInput};
use oxb_kernel_platform::Deps;
use oxb_mod_paper::mm_bot::{
    ConfigError, Filters, MmConfig, MmFill, MmFillPage, MmIndex, MmMarket, MmOrder, MmOrders,
    MmTick, QuoteSide,
};
use oxb_mod_spot::app::{CancelAllSpotOrdersInput, Engine, PlaceSpotOrderInput, UseCases};
use oxb_mod_spot::domain::{OrderRequest, OrderType, Side, TimeInForce};
use uuid::Uuid;

use super::{SpotAssets, SpotAudit, SpotDepth, SpotLedger, SpotMatching, SpotNotify};

/// The bot's settings from the typed config, whose `MM_*` values come from `.env` under the
/// process environment (ENG-591); the app environment is the config's `APP_ENV`.
pub fn mm_config(cfg: &Config) -> Result<MmConfig, ConfigError> {
    MmConfig::from_lookup(|k| cfg.mm_bot.get(k), &cfg.app.app_env)
}

/// Spot's use cases as the bot's [`MmOrders`].
pub struct PaperSpotOrders {
    cases: Arc<UseCases>,
}

impl PaperSpotOrders {
    pub fn new(deps: &Deps, cfg: &Config) -> Self {
        Self::on(Arc::new(UseCases::new(
            deps.db.clone(),
            deps.clock.clone(),
            Arc::new(SpotLedger::new(deps)),
            Arc::new(SpotNotify::new(deps)),
            Engine {
                matching: Arc::new(SpotMatching::new(deps)),
                shards: cfg.engine.shards.clone(),
                max_inflight: cfg.engine.max_inflight,
                place_ttl: cfg.engine.spot_place_ttl,
                depth: Arc::new(SpotDepth::new(
                    oxb_mod_marketdata::MarketdataModule::new(deps).depth(),
                )),
            },
            deps.guards.clone(),
            Arc::new(SpotAssets::new(deps)),
            Arc::new(SpotAudit::new(deps)),
        )))
    }

    /// The bot's orders on use cases already built.
    pub fn on(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }
}

#[async_trait]
impl MmOrders for PaperSpotOrders {
    async fn served_markets(&self) -> Result<Vec<MmMarket>, AppError> {
        Ok(self
            .cases
            .list_spot_markets()
            .await?
            .into_iter()
            .filter(|(_, served)| *served)
            .map(|(m, _)| MmMarket {
                index_symbol: m.symbol.clone(),
                symbol: m.symbol,
                filters: Filters {
                    tick_size: m.tick_size,
                    step_size: m.step_size,
                    min_notional: m.min_notional,
                },
            })
            .collect())
    }

    async fn place_post_only(&self, o: MmOrder) -> Result<i64, AppError> {
        let side = match o.side {
            QuoteSide::Buy => Side::Buy,
            QuoteSide::Sell => Side::Sell,
        };
        let placed = self
            .cases
            .place_spot_order(PlaceSpotOrderInput {
                member_id: o.member_id,
                symbol: o.symbol,
                request: OrderRequest {
                    side,
                    order_type: OrderType::Limit,
                    time_in_force: Some(TimeInForce::PostOnly),
                    price: Some(o.price),
                    quantity: Some(o.quantity),
                    quote_quantity: None,
                },
                client_order_id: None,
                idempotency_key: o.idempotency_key,
            })
            .await?;
        Ok(placed.order.id)
    }

    async fn cancel(&self, member_id: Uuid, _: &str, order_id: i64) -> Result<(), AppError> {
        match self.cases.cancel_spot_order(member_id, order_id).await {
            Ok(_) => Ok(()),
            // filled, cancelled or unknown: nothing left to cancel
            Err(e) if e.code() == oxb_kernel_core::codes::ORDER_NOT_OPEN => Ok(()),
            Err(e) => Err(e),
        }
    }

    async fn cancel_all(&self, member_id: Uuid, symbol: &str) -> Result<(), AppError> {
        self.cases
            .cancel_all_spot_orders(CancelAllSpotOrdersInput {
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
            .list_spot_open_orders(member_id, Some(symbol), &input)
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
            .list_spot_my_trades(member_id, Some(symbol), &input)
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
                    quantity: t.quantity.parse().map_err(|e| {
                        AppError::internal(format!("spot trade {}: quantity: {e}", t.id))
                    })?,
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

/// The index log as the bot's [`MmIndex`].
pub struct PaperIndex {
    index: EventLogIndex,
}

impl PaperIndex {
    pub fn new(deps: &Deps) -> Self {
        Self {
            index: EventLogIndex::new(deps.eventlog.clone()),
        }
    }
}

#[async_trait]
impl MmIndex for PaperIndex {
    async fn latest(&self, symbol: &str) -> Result<Option<MmTick>, AppError> {
        Ok(self
            .index
            .latest(symbol)
            .await
            .map_err(AppError::internal)?
            .map(|t| MmTick {
                price: t.price,
                at_ms: t.at_ms,
                degraded: t.degraded,
            }))
    }
}
