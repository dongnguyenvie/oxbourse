//! The market-maker bot service `mm-bot` (EXC-20, PAP-10, PAP-11, XAD-22): it quotes a ladder of
//! post-only limit orders around the index on each configured spot and perp market, as the
//! `system:mm` member, through the spot and futures modules' use cases, so its orders take the
//! same gateway, holds and engine as a member's.
//!
//! Paper / demo only: it does nothing unless `MM_ENABLED=true`, and refuses production unless
//! `MM_ALLOW_PRODUCTION=true` as well ([`MmConfig`]). Hard limits (PAP-11): inventory per asset,
//! order rate, the kill switch file, and no quoting on a missing, stale or degraded index
//! (MKD-2). The ladder never crosses itself: bids round down, asks round up, every order is
//! post-only, and the old ladder is cancelled before a new one is placed (SPT-5). The position the
//! limit is checked against is read after that cancel, and order keys never repeat across restarts
//! (PAP-13).

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use oxb_kernel_core::AppError;
use rust_decimal::Decimal;
use uuid::Uuid;

pub use super::mm_bot_config::{ConfigError, DEFAULT_KILL_FILE, MmConfig};
pub use super::mm_bot_ports::{MmFill, MmFillPage, MmIndex, MmMarket, MmOrder, MmOrders, MmTick};
pub use super::mm_bot_quote::{Filters, Params, Quote, QuoteSide, ladder, moved};

/// How often, and how long apart, the bot looks for its cancelled orders to be closed.
const SETTLE_CHECKS: u32 = 20;
const SETTLE_PAUSE: Duration = Duration::from_millis(50);

/// What the bot remembers of one market between two cycles.
#[derive(Default)]
struct Book {
    /// The index the live ladder was quoted at; `None` when no ladder is resting.
    quoted_at: Option<(Decimal, Instant)>,
    /// The running net position.
    position: Position,
    /// Ladder number, in the idempotency keys.
    round: u64,
}

/// The net base position (bought minus sold) up to the newest fill counted.
#[derive(Default, Clone, Copy)]
struct Position {
    net: Decimal,
    newest_fill: Option<i64>,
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

/// The bot until `stop` resolves: quotes through `orders` on the ticks of `index`. The caller has
/// checked that `mm.enabled`.
pub async fn run(
    mm: MmConfig,
    orders: Arc<dyn MmOrders>,
    index: Arc<dyn MmIndex>,
    stop: impl std::future::Future<Output = ()>,
) {
    let mut bot = Bot::new(mm, orders, index);
    tracing::info!(symbols = ?bot.mm.symbols, levels = bot.mm.params.levels, "mm-bot: running");
    tokio::pin!(stop);
    let mut tick = tokio::time::interval(bot.mm.refresh);
    loop {
        tokio::select! {
            () = &mut stop => break,
            _ = tick.tick() => bot.cycle().await,
        }
    }
    bot.withdraw_all().await;
}

struct Bot {
    mm: MmConfig,
    orders: Arc<dyn MmOrders>,
    index: Arc<dyn MmIndex>,
    books: std::collections::BTreeMap<String, Book>,
    rate: RateLimit,
    /// This process run, in the idempotency keys: the ladder numbers start over on a restart.
    run: Uuid,
}

impl Bot {
    fn new(mm: MmConfig, orders: Arc<dyn MmOrders>, index: Arc<dyn MmIndex>) -> Self {
        let rate = RateLimit::new(mm.max_orders_per_sec);
        Self {
            mm,
            orders,
            index,
            books: Default::default(),
            rate,
            run: Uuid::new_v4(),
        }
    }

    fn killed(&self) -> bool {
        self.mm.kill_file.exists()
    }

    async fn cycle(&mut self) {
        let killed = self.killed();
        let markets = match self.orders.served_markets().await {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(error = %e, "mm-bot: markets");
                return;
            }
        };
        for symbol in self.mm.symbols.clone() {
            let market = markets.iter().find(|m| m.symbol == symbol).cloned();
            let Some(market) = market else {
                tracing::debug!(%symbol, "mm-bot: no served market");
                continue;
            };
            if let Err(e) = self.quote(&market, killed).await {
                tracing::warn!(%symbol, error = %e, "mm-bot: cycle");
            }
        }
    }

    /// The fresh, non-degraded price of the index `symbol` (MKD-2, PAP-11).
    async fn index_price(&self, symbol: &str) -> Option<Decimal> {
        let tick = self.index.latest(symbol).await.ok().flatten()?;
        let age = chrono::Utc::now().timestamp_millis() - tick.at_ms;
        (!tick.degraded && age <= self.mm.index_stale_ms).then_some(tick.price)
    }

    async fn quote(&mut self, market: &MmMarket, killed: bool) -> Result<(), AppError> {
        let symbol = market.symbol.clone();
        let price = if killed {
            None
        } else {
            self.index_price(&market.index_symbol).await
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
        if !self.rate.take() {
            return Ok(());
        }
        self.withdraw(&symbol).await?;
        if !self.closed(&symbol).await? {
            tracing::debug!(%symbol, "mm-bot: orders still open, no new ladder yet");
            return Ok(());
        }
        let inventory = self.position(&symbol).await?;
        let quotes = ladder(index, inventory, &self.mm.params, &market.filters);
        let run = self.run.simple();
        let book = self.books.entry(symbol.clone()).or_default();
        book.round += 1;
        let round = book.round;
        let mut placed = 0usize;
        for q in &quotes {
            if !self.rate.take() {
                tracing::warn!(%symbol, "mm-bot: order rate limit reached, ladder cut short");
                break;
            }
            let side_name = match q.side {
                QuoteSide::Buy => "buy",
                QuoteSide::Sell => "sell",
            };
            let res = self
                .orders
                .place_post_only(MmOrder {
                    member_id: self.mm.member_id,
                    symbol: symbol.clone(),
                    side: q.side,
                    price: q.price,
                    quantity: q.quantity,
                    idempotency_key: format!("mm:{run}:{symbol}:{round}:{side_name}:{}", q.level),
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

    /// Whether the cancelled orders on `symbol` are closed, so that all their fills are counted by
    /// the next [`Self::position`] (PAP-13). Waits a moment for the record to catch up.
    async fn closed(&self, symbol: &str) -> Result<bool, AppError> {
        for check in 0..SETTLE_CHECKS {
            if check > 0 {
                tokio::time::sleep(SETTLE_PAUSE).await;
            }
            if !self
                .orders
                .has_open_orders(self.mm.member_id, symbol)
                .await?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The net base position of the member on `symbol`: bought minus sold. The first call reads
    /// every fill, each later one only those newer than the last counted (PAP-13).
    async fn position(&mut self, symbol: &str) -> Result<Decimal, AppError> {
        let known = self
            .books
            .get(symbol)
            .map(|b| b.position)
            .unwrap_or_default();
        let mut position = known;
        let mut after = None;
        'pages: loop {
            let page = self.orders.fills(self.mm.member_id, symbol, after).await?;
            for f in &page.fills {
                if known.newest_fill.is_some_and(|seen| f.id <= seen) {
                    break 'pages;
                }
                position.newest_fill = position.newest_fill.max(Some(f.id));
                match f.side {
                    QuoteSide::Buy => position.net += f.quantity,
                    QuoteSide::Sell => position.net -= f.quantity,
                }
            }
            match page.next {
                Some(next) => after = Some(next),
                None => break,
            }
        }
        self.books.entry(symbol.to_owned()).or_default().position = position;
        Ok(position.net)
    }

    async fn withdraw(&mut self, symbol: &str) -> Result<(), AppError> {
        self.orders.cancel_all(self.mm.member_id, symbol).await?;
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
    use std::sync::Mutex;

    use async_trait::async_trait;
    use uuid::Uuid;

    use super::*;

    /// Records the keys of the orders placed; serves `fills` (newest first) two to a page.
    #[derive(Default)]
    struct FakeSpot {
        keys: Mutex<Vec<String>>,
        fills: Mutex<Vec<MmFill>>,
        pages_read: Mutex<usize>,
        stuck: Mutex<bool>,
        cancels: Mutex<usize>,
    }

    impl FakeSpot {
        fn bought(&self, id: i64, quantity: i64) {
            let fill = MmFill {
                id,
                side: QuoteSide::Buy,
                quantity: Decimal::from(quantity),
            };
            self.fills.lock().unwrap().insert(0, fill);
        }
    }

    #[async_trait]
    impl MmOrders for FakeSpot {
        async fn served_markets(&self) -> Result<Vec<MmMarket>, AppError> {
            Ok(vec![MmMarket {
                symbol: "BTCUSDT".into(),
                index_symbol: "BTCUSDT".into(),
                filters: Filters {
                    tick_size: Decimal::new(1, 2),
                    step_size: Decimal::new(1, 4),
                    min_notional: Decimal::ONE,
                },
            }])
        }

        async fn place_post_only(&self, o: MmOrder) -> Result<(), AppError> {
            self.keys.lock().unwrap().push(o.idempotency_key);
            Ok(())
        }

        async fn cancel_all(&self, _: Uuid, _: &str) -> Result<(), AppError> {
            *self.cancels.lock().unwrap() += 1;
            Ok(())
        }

        async fn has_open_orders(&self, _: Uuid, _: &str) -> Result<bool, AppError> {
            Ok(*self.stuck.lock().unwrap())
        }

        async fn fills(
            &self,
            _: Uuid,
            _: &str,
            after: Option<String>,
        ) -> Result<MmFillPage, AppError> {
            *self.pages_read.lock().unwrap() += 1;
            let all = self.fills.lock().unwrap();
            let from: usize = after.map_or(0, |a| a.parse().unwrap());
            let to = (from + 2).min(all.len());
            Ok(MmFillPage {
                fills: all[from..to].to_vec(),
                next: (to < all.len()).then(|| to.to_string()),
            })
        }
    }

    struct FakeIndex;

    #[async_trait]
    impl MmIndex for FakeIndex {
        async fn latest(&self, _: &str) -> Result<Option<MmTick>, AppError> {
            Ok(Some(MmTick {
                price: Decimal::from(100),
                at_ms: chrono::Utc::now().timestamp_millis(),
                degraded: false,
            }))
        }
    }

    fn bot(orders: Arc<FakeSpot>) -> Bot {
        Bot::new(config("1000"), orders, Arc::new(FakeIndex))
    }

    fn config(orders_per_sec: &str) -> MmConfig {
        MmConfig::from_lookup(
            |k| match k {
                "MM_ENABLED" => Some("true".into()),
                "MM_MEMBER_ID" => Some(Uuid::from_u128(1).to_string()),
                "MM_SYMBOLS" => Some("BTCUSDT".into()),
                "MM_KILL_FILE" => Some("/nonexistent/mm.kill".into()),
                "MM_MAX_ORDERS_PER_SEC" => Some(orders_per_sec.into()),
                _ => None,
            },
            "test",
        )
        .unwrap()
    }

    /// An index the test sets: (degraded, age in ms), `None` for no tick.
    struct ScriptedIndex(Mutex<Option<(bool, i64)>>);

    #[async_trait]
    impl MmIndex for ScriptedIndex {
        async fn latest(&self, _: &str) -> Result<Option<MmTick>, AppError> {
            Ok(self.0.lock().unwrap().map(|(degraded, age)| MmTick {
                price: Decimal::from(100),
                at_ms: chrono::Utc::now().timestamp_millis() - age,
                degraded,
            }))
        }
    }

    #[tokio::test]
    async fn a_restarted_bot_never_reuses_an_order_key() {
        let spot = Arc::new(FakeSpot::default());
        bot(spot.clone()).cycle().await;
        let first = spot.keys.lock().unwrap().clone();
        bot(spot.clone()).cycle().await;
        let second = spot.keys.lock().unwrap()[first.len()..].to_vec();
        assert!(!first.is_empty() && !second.is_empty());
        assert!(
            second.iter().all(|k| !first.contains(k)),
            "keys of the first run came back: {second:?}"
        );
    }

    /// PAP-13: the history is read once, then only what is newer.
    #[tokio::test]
    async fn the_position_runs_on_without_rereading_the_history() {
        let spot = Arc::new(FakeSpot::default());
        for id in 1..=7 {
            spot.bought(id, 1);
        }
        let mut bot = bot(spot.clone());
        assert_eq!(bot.position("BTCUSDT").await.unwrap(), Decimal::from(7));
        assert_eq!(*spot.pages_read.lock().unwrap(), 4);
        assert_eq!(bot.position("BTCUSDT").await.unwrap(), Decimal::from(7));
        assert_eq!(*spot.pages_read.lock().unwrap(), 5);
        for id in 8..=10 {
            spot.bought(id, 2);
        }
        assert_eq!(bot.position("BTCUSDT").await.unwrap(), Decimal::from(13));
        assert_eq!(*spot.pages_read.lock().unwrap(), 7);
    }

    /// PAP-13: while an old order may still fill, no new one is placed beside it.
    #[tokio::test]
    async fn no_new_ladder_while_an_old_order_is_open() {
        let spot = Arc::new(FakeSpot::default());
        *spot.stuck.lock().unwrap() = true;
        let mut bot = bot(spot.clone());
        bot.cycle().await;
        assert!(spot.keys.lock().unwrap().is_empty());
        *spot.stuck.lock().unwrap() = false;
        bot.cycle().await;
        assert!(!spot.keys.lock().unwrap().is_empty());
    }

    /// PAP-11, MKD-2: a degraded, stale or missing index withdraws the ladder and places none.
    #[tokio::test]
    async fn no_ladder_on_a_degraded_stale_or_missing_index() {
        for unusable in [Some((true, 0)), Some((false, 60_000)), None] {
            let spot = Arc::new(FakeSpot::default());
            let index = Arc::new(ScriptedIndex(Mutex::new(Some((false, 0)))));
            let mut bot = Bot::new(config("1000"), spot.clone(), index.clone());
            bot.cycle().await;
            let (placed, cancels) = (
                spot.keys.lock().unwrap().len(),
                *spot.cancels.lock().unwrap(),
            );
            assert!(placed > 0);
            *index.0.lock().unwrap() = unusable;
            bot.cycle().await;
            bot.cycle().await;
            assert_eq!(spot.keys.lock().unwrap().len(), placed, "{unusable:?}");
            assert_eq!(
                *spot.cancels.lock().unwrap(),
                cancels + 1,
                "withdrawn once: {unusable:?}"
            );
        }
    }

    /// PAP-11, PAP-12: while the kill file exists the ladder is withdrawn and nothing is placed.
    #[tokio::test]
    async fn the_kill_file_withdraws_the_ladder() {
        let spot = Arc::new(FakeSpot::default());
        let mut mm = config("1000");
        mm.kill_file = std::env::temp_dir().join(format!("mm-kill-{}", Uuid::new_v4()));
        let kill = mm.kill_file.clone();
        let mut bot = Bot::new(mm, spot.clone(), Arc::new(FakeIndex));
        bot.cycle().await;
        let placed = spot.keys.lock().unwrap().len();
        std::fs::write(&kill, "").unwrap();
        bot.cycle().await;
        assert_eq!(spot.keys.lock().unwrap().len(), placed);
        assert_eq!(*spot.cancels.lock().unwrap(), 2);
        std::fs::remove_file(&kill).unwrap();
        bot.cycle().await;
        assert!(spot.keys.lock().unwrap().len() > placed, "back after it");
    }

    /// PAP-11: the order rate cuts a ladder short; a resting ladder is left alone while the
    /// index holds.
    #[tokio::test]
    async fn the_order_rate_cuts_the_ladder_short() {
        let spot = Arc::new(FakeSpot::default());
        let mut bot = Bot::new(config("3"), spot.clone(), Arc::new(FakeIndex));
        bot.cycle().await;
        // one slot for the replacement, two for orders
        assert_eq!(spot.keys.lock().unwrap().len(), 2);
        bot.cycle().await;
        assert_eq!(spot.keys.lock().unwrap().len(), 2);
        assert_eq!(*spot.cancels.lock().unwrap(), 1);
    }
}
