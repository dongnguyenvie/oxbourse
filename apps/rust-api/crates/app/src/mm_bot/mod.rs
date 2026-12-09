//! The market-maker bot service `mm-bot` (EXC-20, PAP-10, PAP-11, XAD-22): it quotes a ladder of
//! post-only limit orders around the index on each configured spot market, as the `system:mm`
//! member, through the spot module's use cases, so its orders take the same gateway, holds and
//! engine as a member's.
//!
//! Paper / demo only: it does nothing unless `MM_ENABLED=true`, and refuses production unless
//! `MM_ALLOW_PRODUCTION=true` as well ([`MmConfig`]). Hard limits (PAP-11): inventory per asset,
//! order rate, the kill switch file, and no quoting on a missing, stale or degraded index
//! (MKD-2). The ladder never crosses itself: bids round down, asks round up, every order is
//! post-only, and the old ladder is cancelled before a new one is placed (SPT-5).

mod config;
mod quote;

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use oxb_infra_index::{IndexLog, IndexTick, eventlog::EventLogIndex};
use oxb_kernel_core::paging::PageInput;
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_spot::app::{CancelAllSpotOrdersInput, Engine, PlaceSpotOrderInput, UseCases};
use oxb_mod_spot::domain::{Market, OrderRequest, OrderType, Side, TimeInForce};
use rust_decimal::Decimal;

use crate::adapters::{SpotAssets, SpotAudit, SpotDepth, SpotLedger, SpotMatching, SpotNotify};
use crate::{AppRunError, Runtime};

pub use config::{ConfigError, DEFAULT_KILL_FILE, MmConfig};
pub use quote::{Filters, Params, Quote, QuoteSide, ladder, moved};

const COMPONENT: &str = "mm-bot";
/// How often the net position is re-read from the member's fills.
const INVENTORY_EVERY: Duration = Duration::from_secs(10);

/// What the bot remembers of one market between two cycles.
#[derive(Default)]
struct Book {
    /// The index the live ladder was quoted at; `None` when no ladder is resting.
    quoted_at: Option<(Decimal, Instant)>,
    /// Net position in base units and when it was read.
    inventory: Option<(Decimal, Instant)>,
    /// Ladder number, in the idempotency keys.
    round: u64,
}

/// A sliding one-second window of order commands (PAP-11 order rate).
struct RateLimit {
    max: usize,
    sent: VecDeque<Instant>,
}

impl RateLimit {
    fn new(max: u32) -> Self {
        Self {
            max: usize::try_from(max).unwrap_or(usize::MAX).max(1),
            sent: VecDeque::new(),
        }
    }

    /// Takes one slot; `false` when the last second is full.
    fn take(&mut self) -> bool {
        let now = Instant::now();
        while self
            .sent
            .front()
            .is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(1))
        {
            self.sent.pop_front();
        }
        if self.sent.len() >= self.max {
            return false;
        }
        self.sent.push_back(now);
        true
    }
}

/// The bot until `stop` resolves. Disabled: it only waits, like the other skeleton services.
pub async fn run(
    cfg: &oxb_kernel_config::Config,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    let mm = MmConfig::from_config(cfg).map_err(|e| AppRunError::component(COMPONENT, e))?;
    if !mm.enabled {
        tracing::info!("mm-bot disabled (MM_ENABLED is not true)");
        stop.await;
        return Ok(());
    }
    let rt = Runtime::build(cfg.clone()).await?;
    let deps = &rt.deps;
    let cases = UseCases::new(
        deps.db.clone(),
        deps.clock.clone(),
        deps.jobs.clone(),
        deps.events.clone(),
        Arc::new(SpotLedger::new(deps)),
        Arc::new(SpotNotify::new(deps)),
        Engine {
            matching: Arc::new(SpotMatching::new(deps)),
            shards: cfg.engine.shards.clone(),
            max_inflight: cfg.engine.max_inflight,
            place_ttl: cfg.engine.spot_place_ttl,
            depth: Arc::new(SpotDepth::new(MarketdataModule::new(deps).depth())),
        },
        deps.guards.clone(),
        Arc::new(SpotAssets::new(deps)),
        Arc::new(SpotAudit::new(deps)),
    );
    let index = EventLogIndex::new(deps.eventlog.clone());
    let mut bot = Bot {
        mm,
        cases,
        index,
        books: Default::default(),
        rate: RateLimit::new(0),
    };
    bot.rate = RateLimit::new(bot.mm.max_orders_per_sec);
    tracing::info!(symbols = ?bot.mm.symbols, levels = bot.mm.params.levels, "mm-bot running");
    tokio::pin!(stop);
    let mut tick = tokio::time::interval(bot.mm.refresh);
    loop {
        tokio::select! {
            () = &mut stop => break,
            _ = tick.tick() => bot.cycle().await,
        }
    }
    bot.withdraw_all().await;
    Ok(())
}

struct Bot {
    mm: MmConfig,
    cases: UseCases,
    index: EventLogIndex,
    books: std::collections::BTreeMap<String, Book>,
    rate: RateLimit,
}

impl Bot {
    fn killed(&self) -> bool {
        self.mm.kill_file.exists()
    }

    async fn cycle(&mut self) {
        let killed = self.killed();
        let markets = match self.cases.list_spot_markets().await {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(error = %e, "mm-bot: markets");
                return;
            }
        };
        for symbol in self.mm.symbols.clone() {
            let market = markets
                .iter()
                .find(|(m, served)| m.symbol == symbol && *served)
                .map(|(m, _)| m.clone());
            let Some(market) = market else {
                tracing::debug!(%symbol, "mm-bot: no served market");
                continue;
            };
            if let Err(e) = self.quote(&market, killed).await {
                tracing::warn!(%symbol, error = %e, "mm-bot: cycle");
            }
        }
    }

    /// The fresh, non-degraded index price of `symbol` (MKD-2, PAP-11).
    async fn index_price(&self, symbol: &str) -> Option<Decimal> {
        let tick: IndexTick = self.index.latest(symbol).await.ok().flatten()?;
        let age = chrono::Utc::now().timestamp_millis() - tick.at_ms;
        (!tick.degraded && age <= self.mm.index_stale_ms).then_some(tick.price)
    }

    async fn quote(
        &mut self,
        market: &Market,
        killed: bool,
    ) -> Result<(), oxb_kernel_core::AppError> {
        let symbol = market.symbol.clone();
        let price = if killed {
            None
        } else {
            self.index_price(&symbol).await
        };
        let Some(index) = price else {
            // kill switch, or no usable index: nothing may rest
            if self
                .books
                .get(&symbol)
                .is_some_and(|b| b.quoted_at.is_some())
            {
                tracing::info!(%symbol, killed, "mm-bot: withdrawing the ladder");
                self.withdraw(&symbol).await?;
            }
            return Ok(());
        };
        let book = self.books.entry(symbol.clone()).or_default();
        let age_ok = book
            .quoted_at
            .is_some_and(|(_, at)| at.elapsed() < self.mm.max_age);
        if let Some((last, _)) = book.quoted_at
            && age_ok
            && !moved(last, index, self.mm.requote_bps)
        {
            return Ok(());
        }
        let inventory = self.inventory(&symbol).await?;
        let filters = Filters {
            tick_size: market.tick_size,
            step_size: market.step_size,
            min_notional: market.min_notional,
        };
        let quotes = ladder(index, inventory, &self.mm.params, &filters);
        if !self.rate.take() {
            return Ok(());
        }
        self.cases
            .cancel_all_spot_orders(CancelAllSpotOrdersInput {
                member_id: self.mm.member_id,
                symbol: Some(symbol.clone()),
            })
            .await?;
        let book = self.books.entry(symbol.clone()).or_default();
        book.round += 1;
        let round = book.round;
        let mut placed = 0usize;
        for q in &quotes {
            if !self.rate.take() {
                tracing::warn!(%symbol, "mm-bot: order rate limit reached, ladder cut short");
                break;
            }
            let side = match q.side {
                QuoteSide::Buy => Side::Buy,
                QuoteSide::Sell => Side::Sell,
            };
            let res = self
                .cases
                .place_spot_order(PlaceSpotOrderInput {
                    member_id: self.mm.member_id,
                    symbol: symbol.clone(),
                    request: OrderRequest {
                        side,
                        order_type: OrderType::Limit,
                        time_in_force: Some(TimeInForce::PostOnly),
                        price: Some(q.price),
                        quantity: Some(q.quantity),
                        quote_quantity: None,
                    },
                    client_order_id: None,
                    idempotency_key: format!("mm:{symbol}:{round}:{}:{}", side.as_str(), q.level),
                })
                .await;
            match res {
                Ok(_) => placed += 1,
                // funds or filters: the next cycle tries again, the bot goes on
                Err(e) => tracing::warn!(%symbol, level = q.level, error = %e, "mm-bot: place"),
            }
        }
        self.books.entry(symbol.clone()).or_default().quoted_at = Some((index, Instant::now()));
        tracing::debug!(%symbol, %index, %inventory, placed, "mm-bot: ladder");
        Ok(())
    }

    /// The net base position of the member on `symbol`: bought minus sold, from its fills,
    /// refreshed every [`INVENTORY_EVERY`].
    async fn inventory(&mut self, symbol: &str) -> Result<Decimal, oxb_kernel_core::AppError> {
        if let Some((v, at)) = self.books.get(symbol).and_then(|b| b.inventory)
            && at.elapsed() < INVENTORY_EVERY
        {
            return Ok(v);
        }
        let mut net = Decimal::ZERO;
        let mut input = PageInput {
            first: 100,
            after: None,
        };
        loop {
            let page = self
                .cases
                .list_spot_my_trades(self.mm.member_id, Some(symbol), &input)
                .await?;
            for t in &page.data {
                let q: Decimal = t.quantity.parse().unwrap_or_default();
                if t.side == Side::Buy.as_str() {
                    net += q;
                } else {
                    net -= q;
                }
            }
            if !page.page_info.has_next_page {
                break;
            }
            input.after = page.page_info.end_cursor;
        }
        self.books.entry(symbol.to_owned()).or_default().inventory = Some((net, Instant::now()));
        Ok(net)
    }

    async fn withdraw(&mut self, symbol: &str) -> Result<(), oxb_kernel_core::AppError> {
        self.cases
            .cancel_all_spot_orders(CancelAllSpotOrdersInput {
                member_id: self.mm.member_id,
                symbol: Some(symbol.to_owned()),
            })
            .await?;
        if let Some(b) = self.books.get_mut(symbol) {
            b.quoted_at = None;
        }
        Ok(())
    }

    /// Cancels every resting order on shutdown.
    async fn withdraw_all(&mut self) {
        for symbol in self.mm.symbols.clone() {
            if let Err(e) = self.withdraw(&symbol).await {
                tracing::warn!(%symbol, error = %e, "mm-bot: withdraw on stop");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: mm-bot cycle (kill switch, degraded index, rate limit; PAP-10, PAP-11)"]
    fn cycle_rules() {}
}
