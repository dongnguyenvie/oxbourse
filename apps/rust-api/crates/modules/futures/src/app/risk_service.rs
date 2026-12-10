//! The `risk` service loop (EXC-20, RSK-28): for every perp market on a shard of `ENGINE_SHARDS`
//! it runs
//!
//! - the mark feed ([`super::mark_feed::run_mark`]) on the index (MKD-5) and the perp books, which it
//!   rebuilds from `evt.perp.<shard>` ([`oxb_mod_marketdata::app::follow_board`]) (RSK-1, RSK-8);
//! - funding ([`super::funding_feed::run_funding`]) over the futures positions, each event's payments
//!   applied once with their ledger entries ([`DeskPositions`], RSK-30..34);
//! - liquidation: each new mark tick of `evt.mark_<symbol>.0` goes to the symbol's
//!   [`Liquidator`] with the open positions as stored, whose `CancelAll` and close commands are
//!   appended to `cmd.perp.<shard>` under their message ids (RSK-20, RSK-24, EXC-21); the end of a
//!   liquidation order on `evt.perp.<shard>` (filled, IOC remainder expired, rejected) frees the
//!   member for the next stage ([`Liquidator::on_order_ended`]), and so does the record of any
//!   later command, the engine having ended the IOC or market close by then. A stage whose
//!   commands were not appended is undone ([`Liquidator::revert`]), and one whose close append
//!   failed is appended again under its message ids on the next tick (RSK-28). The state lock is
//!   held around the state mutation only, never across a database or log call. Liquidation fills
//!   settle in the futures projector (RSK-25, FUT-13); a liquidation expires the member's
//!   conditional orders.
//! - triggers (FUT-6, FUT-7, FUT-19): on each new mark tick and on each record of
//!   `evt.perp.<shard>` with a trade (its last price), the symbol's [`TriggerBook`] is rebuilt from
//!   the stored untriggered orders, evaluated on the tick against the open positions, and its
//!   decisions applied by the futures module (fired orders appended under
//!   `trigger:<symbol>:<mark|last>:<seq>:<orderId>`, EXC-21); a fired order whose append was lost
//!   is sent again on the next mark tick.
//!
//! - cross margin (RSK-51): a member's cross positions are weighed as one account on each mark
//!   tick ([`cross`]); the account's worst position is liquidated first, until it is safe.
//! - ADL (RSK-52, [`adl`]): a market-close stage whose deficit at mark the insurance fund does not
//!   hold is replaced by reducing the opposite positions in profit at the bankruptcy price,
//!   applied by the futures module ([`UseCases::apply_adl`]).
//! - the decision log (RSK-54): each liquidation and ADL is appended to `evt.risk_<symbol>.0`
//!   with the mark tick and the marks of the other symbols its cross verdicts used, before its
//!   commands, so a replay decides from the recorded marks.
//!
//! The liquidator holds no snapshot in v1: a restart starts each symbol with no episode, its
//! order ids from a sequence that starts at the start time in ms × 2¹⁶ (unique across restarts,
//! below `LIQUIDATION_ORDER_BIT`), and reads the mark and event logs from their ends.
//!
//! The module hands the service to the `risk` role ([`crate::FuturesModule::run_risk`]); `oxb_app`
//! only starts it (ENG-580).

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use oxb_engine_matching::codec;
use oxb_engine_matching::{
    Command, Event, Lots, MarketAmount, MemberId, OrderId, OrderKind, Outcome, ShardCommand,
    Symbol, Ticks, TimeInForce as EngineTif,
};
use oxb_engine_risk::{
    Conditional, ContractUnits, Episode, Execution, FundingConfig, Isolated, Liquidation,
    LiquidationConfig, LiquidationStage, Liquidator, MarginTiers, MarkConfig, OrderSize,
    PositionBook, PriceTick, ShortfallPolicy, TriggerAction, TriggerCancel, TriggerKind,
    WorkingType, is_liquidation_order,
};
use oxb_infra_eventlog::{EventLog, Subject};
use oxb_infra_index::IndexLog;
use oxb_infra_index::eventlog::EventLogIndex;
use oxb_infra_realtime::StreamSender;
use oxb_kernel_core::AppError;
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use super::funding_feed::{
    FundingEvent, FundingFeed, FundingFeedError, FundingPositions, FundingSymbol, run_funding,
};
use super::mark_feed::{
    MARK_INDEX_MAX_AGE_MS, MarkFeed, MarkLog, MarkSymbol, MarkTick, PerpBoard, run_mark,
};
use super::risk_service_adl as adl;
use super::risk_service_cross as cross;
use super::risk_service_hedge as hedge;
use super::{RiskMarket, UseCases};
use crate::domain::{
    FundingApplication, FundingPayment, OrderType, PositionSide, Side as FutSide, TimeInForce,
    TriggerDecision, TriggerExpiry, TriggerOrder, TriggerTick, WorkingType as FutWorking,
};

/// The engine name of the perp matching shards: `cmd.perp.<shard>`, `evt.perp.<shard>` (EXC-21).
pub const PERP_ENGINE: &str = "perp";

/// Wait before a stopped follower starts again, and between reads of the markets at start.
const RETRY: Duration = Duration::from_secs(5);

/// The liquidation fee and partial step of the deployment (`LIQ_FEE_BPS`, `LIQ_PARTIAL_BPS`,
/// RSK-21, RSK-24).
#[derive(Debug, Clone, Copy)]
pub struct RiskSettings {
    /// The liquidation fee, bps of the closed notional.
    pub liq_fee_bps: u32,
    /// The share of a position a partial stage closes, bps.
    pub liq_partial_bps: u32,
}

/// The liquidation state of one symbol.
pub(super) struct LiqSymbol {
    pub(super) shard: u32,
    pub(super) symbol: Symbol,
    pub(super) tiers: MarginTiers,
    pub(super) units: ContractUnits,
    pub(super) liquidator: Liquidator,
    /// The newest mark tick the service has run and its sequence, for the cross accounts of the
    /// other symbols (RSK-51, RSK-54).
    pub(super) last_mark: Option<cross::RecordedMark>,
    /// The liquidators of the hedge positions (RSK-53).
    pub(super) hedge: hedge::HedgeLiquidators,
    /// The liquidation orders in flight, until their end (RSK-28).
    pub(super) sent: BTreeMap<OrderId, Sent>,
}

/// A liquidation order in flight (RSK-28): its side, the stage as decided, and the sequence of
/// its close in `cmd.perp.<shard>` once an append stored it (`None`: not yet, or an append that
/// failed, sent again on the next tick under the same message ids).
#[derive(Debug, Clone)]
pub(super) struct Sent {
    pub(super) side: PositionSide,
    pub(super) liquidation: Liquidation,
    pub(super) close_seq: Option<u64>,
}

impl LiqSymbol {
    fn liquidator(&self, side: PositionSide) -> Option<&Liquidator> {
        match side {
            PositionSide::Both => Some(&self.liquidator),
            _ => self.hedge.side(side),
        }
    }

    fn liquidator_mut(&mut self, side: PositionSide) -> Option<&mut Liquidator> {
        match side {
            PositionSide::Both => Some(&mut self.liquidator),
            _ => self.hedge.side_mut(side),
        }
    }

    /// The episodes as they are, by side and member: what a stage that never went out goes back
    /// to (RSK-28).
    pub(super) fn episodes(&self) -> BTreeMap<(PositionSide, MemberId), Episode> {
        let mut out = BTreeMap::new();
        for side in [PositionSide::Both, PositionSide::Long, PositionSide::Short] {
            if let Some(l) = self.liquidator(side) {
                out.extend(l.episodes().map(|(m, e)| ((side, m), e)));
            }
        }
        out
    }

    /// Liquidation `l` of `side` was decided: in flight until its end.
    pub(super) fn started(&mut self, side: PositionSide, l: &Liquidation) {
        self.sent.insert(
            l.order_id,
            Sent {
                side,
                liquidation: l.clone(),
                close_seq: None,
            },
        );
    }

    /// Liquidation `l` of `side` never went out: its member's episode goes back to the one in
    /// `before`, the episodes ahead of its tick (RSK-28).
    pub(super) fn revert(
        &mut self,
        side: PositionSide,
        l: &Liquidation,
        before: &BTreeMap<(PositionSide, MemberId), Episode>,
    ) {
        self.sent.remove(&l.order_id);
        let previous = before.get(&(side, l.member)).copied();
        if let Some(liquidator) = self.liquidator_mut(side) {
            liquidator.revert(l.member, l.order_id, previous);
        }
    }

    /// Liquidation order `id` ended, or was replaced by an ADL (RSK-24, RSK-52).
    pub(super) fn end_order(&mut self, id: OrderId) {
        self.sent.remove(&id);
        if !self.liquidator.on_order_ended(id) {
            self.hedge.on_order_ended(id);
        }
    }

    /// The close of order `id` is stored at `close_seq`; `read` is how far the shard's event log
    /// has been read: an order whose record was read already has ended (RSK-28).
    pub(super) fn appended(&mut self, id: OrderId, close_seq: u64, read: Option<u64>) {
        if let Some(sent) = self.sent.get_mut(&id) {
            sent.close_seq = Some(close_seq);
        }
        if read.is_some_and(|r| r >= close_seq) {
            self.end_order(id);
        }
    }

    /// The shard's event log is read through `seq`: the engine has run every command up to it, and
    /// an IOC or market close ends within its command, so each order whose close is at or below it
    /// ended, its end event seen or not (RSK-28).
    pub(super) fn read_through(&mut self, seq: u64) {
        let done: Vec<OrderId> = self
            .sent
            .iter()
            .filter(|(_, s)| s.close_seq.is_some_and(|c| c <= seq))
            .map(|(id, _)| *id)
            .collect();
        for id in done {
            self.end_order(id);
        }
    }

    /// The orders in flight whose close no append stored yet, to append again (RSK-28).
    pub(super) fn unsent(&self) -> Vec<Sent> {
        self.sent
            .values()
            .filter(|s| s.close_seq.is_none())
            .cloned()
            .collect()
    }
}

/// The liquidation state of the service (RSK-28): each symbol's, and per shard how far
/// [`follow_ends`] has read `evt.perp.<shard>` (its cursor: a restarted follower goes on from it,
/// so no order end is skipped).
#[derive(Default)]
pub(super) struct Liq {
    pub(super) symbols: BTreeMap<String, LiqSymbol>,
    pub(super) ends: BTreeMap<u32, u64>,
}

impl Liq {
    /// `evt.perp.<shard>` is read through `seq` ([`LiqSymbol::read_through`]).
    pub(super) fn read_through(&mut self, shard: u32, seq: u64) {
        self.ends.insert(shard, seq);
        for s in self.symbols.values_mut().filter(|s| s.shard == shard) {
            s.read_through(seq);
        }
    }
}

pub(super) type LiqState = Arc<Mutex<Liq>>;

/// Wall clock, ms since the Unix epoch.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

/// Resolves once `rx` reads `true`.
async fn stopped(mut rx: watch::Receiver<bool>) {
    let _ = rx.wait_for(|stop| *stop).await;
}

/// The risk service until `stop` resolves (RSK-28), on `cases` and the engines' event log `log`;
/// the mark ticks go out on `hub` and the perp books come from `board`.
///
/// # Errors
/// A perp market whose symbol or risk spec the engines refuse.
pub async fn run_risk(
    cases: Arc<UseCases>,
    log: Arc<dyn EventLog>,
    hub: Arc<dyn StreamSender>,
    board: Arc<dyn PerpBoard>,
    settings: RiskSettings,
    stop: impl Future<Output = ()>,
) -> Result<(), AppError> {
    tokio::pin!(stop);
    let markets = loop {
        match cases.risk_markets().await {
            Ok(m) => break m,
            Err(e) => tracing::warn!(error = %e, "risk: markets not readable; retrying"),
        }
        tokio::select! {
            () = &mut stop => return Ok(()),
            () = tokio::time::sleep(RETRY) => {}
        }
    };
    if markets.is_empty() {
        tracing::info!("risk: no perp market on a shard of ENGINE_SHARDS; idle");
        stop.await;
        return Ok(());
    }
    let (stop_tx, stop_rx) = watch::channel(false);
    let mut tasks = tokio::task::JoinSet::new();

    // the perp books, the mark's reference (RSK-8)
    let shards: BTreeSet<u32> = markets.iter().map(|m| m.shard).collect();
    for &shard in &shards {
        let (board, stop_rx) = (Arc::clone(&board), stop_rx.clone());
        tasks.spawn(async move {
            while !*stop_rx.borrow() {
                let ended = board
                    .follow(shard, Box::pin(stopped(stop_rx.clone())))
                    .await;
                if let Err(e) = ended {
                    tracing::warn!(shard, error = %e, "risk: perp book follower stopped; restarting");
                }
                tokio::time::sleep(RETRY).await;
            }
        });
    }

    // mark (RSK-1, RSK-8)
    let mark_feed = MarkFeed::new(
        MarkConfig::default(),
        MARK_INDEX_MAX_AGE_MS,
        markets
            .iter()
            .map(|m| {
                Ok(MarkSymbol {
                    symbol: Symbol::new(&m.market.symbol).map_err(AppError::internal)?,
                    index_symbol: format!("{}{}", m.market.base_code, m.market.settle_code),
                    tick_size: m.market.tick_size,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?,
    );
    let index: Arc<dyn IndexLog> = Arc::new(EventLogIndex::new(Arc::clone(&log)));
    {
        let board = Arc::clone(&board);
        let log = Arc::clone(&log);
        let stop_rx = stop_rx.clone();
        tasks.spawn(async move {
            while !*stop_rx.borrow() {
                let ended = run_mark(
                    mark_feed.clone(),
                    Arc::clone(&index),
                    Arc::clone(&board),
                    MarkLog::new(Arc::clone(&log)),
                    Arc::clone(&hub),
                    stopped(stop_rx.clone()),
                )
                .await;
                if let Err(e) = ended {
                    tracing::error!(error = %e, "risk: mark feed stopped; restarting");
                }
                tokio::time::sleep(RETRY).await;
            }
        });
    }

    // funding (RSK-30..34)
    let funding_feed = FundingFeed::new(
        FundingConfig::default(),
        markets
            .iter()
            .map(|m| {
                Ok(FundingSymbol {
                    symbol: Symbol::new(&m.market.symbol).map_err(AppError::internal)?,
                    units: ContractUnits::new(m.spec.quote_per_tick_lot)
                        .map_err(AppError::internal)?,
                    asset: m.market.settle_code.clone(),
                    asset_id: m.market.settle_asset_id,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?,
    );
    {
        let (log, positions) = (
            Arc::clone(&log),
            Arc::new(DeskPositions {
                cases: Arc::clone(&cases),
            }) as Arc<dyn FundingPositions>,
        );
        let stop_rx = stop_rx.clone();
        tasks.spawn(async move {
            if let Err(e) = run_funding(funding_feed, log, positions, stopped(stop_rx)).await {
                tracing::error!(error = %e, "risk: funding feed stopped");
            }
        });
    }

    // liquidation (RSK-20..27)
    let config = LiquidationConfig {
        fee_bps: settings.liq_fee_bps,
        partial_bps: settings.liq_partial_bps,
        shortfall: ShortfallPolicy::Adl,
    };
    let first_seq = now_ms().checked_shl(16).unwrap_or(0) & !oxb_engine_risk::LIQUIDATION_ORDER_BIT;
    let mut state = Liq::default();
    for m in &markets {
        state
            .symbols
            .insert(m.market.symbol.clone(), liq_symbol(m, config, first_seq)?);
    }
    let state: LiqState = Arc::new(Mutex::new(state));
    for m in &markets {
        let symbol = m.market.symbol.clone();
        let (log, cases, state, stop_rx) = (
            Arc::clone(&log),
            Arc::clone(&cases),
            Arc::clone(&state),
            stop_rx.clone(),
        );
        tasks.spawn(async move {
            while !*stop_rx.borrow() {
                let ended = tokio::select! {
                    r = follow_marks(&log, &cases, &state, &symbol) => r,
                    () = stopped(stop_rx.clone()) => Ok(()),
                };
                if let Err(e) = ended {
                    tracing::warn!(%symbol, error = %e, "risk: liquidation follower stopped; restarting");
                }
                tokio::time::sleep(RETRY).await;
            }
        });
    }
    for &shard in &shards {
        let (log, cases, state, stop_rx) = (
            Arc::clone(&log),
            Arc::clone(&cases),
            Arc::clone(&state),
            stop_rx.clone(),
        );
        tasks.spawn(async move {
            while !*stop_rx.borrow() {
                let ended = tokio::select! {
                    r = follow_ends(&log, &cases, &state, shard) => r,
                    () = stopped(stop_rx.clone()) => Ok(()),
                };
                if let Err(e) = ended {
                    tracing::warn!(shard, error = %e, "risk: order-end follower stopped; restarting");
                }
                tokio::time::sleep(RETRY).await;
            }
        });
    }
    tracing::info!(
        markets = markets.len(),
        "risk: mark, funding, liquidation and triggers running"
    );
    stop.await;
    let _ = stop_tx.send(true);
    // the followers end on the stop signal; the run_* tasks too
    while tasks.join_next().await.is_some() {}
    Ok(())
}

fn liq_symbol(
    m: &RiskMarket,
    config: LiquidationConfig,
    first_seq: u64,
) -> Result<LiqSymbol, AppError> {
    Ok(LiqSymbol {
        shard: m.shard,
        symbol: Symbol::new(&m.market.symbol).map_err(AppError::internal)?,
        tiers: super::risk_engine::tiers(&m.spec)?,
        units: super::risk_engine::units(&m.spec)?,
        liquidator: Liquidator::restore(config, first_seq, []),
        last_mark: None,
        hedge: hedge::HedgeLiquidators::new(config, first_seq),
        sent: BTreeMap::new(),
    })
}

/// Follows `symbol`'s mark log from its end: each tick runs the liquidator over the open
/// positions and appends its commands (RSK-20, RSK-24). The state lock is taken around each state
/// mutation only, never across a database or log call (RSK-28).
async fn follow_marks(
    log: &Arc<dyn EventLog>,
    cases: &UseCases,
    state: &LiqState,
    symbol: &str,
) -> Result<(), AppError> {
    let subject = MarkLog::subject(symbol).map_err(AppError::internal)?;
    let from = log.last_seq(&subject).await.map_err(AppError::internal)? + 1;
    let mut reader = log.read(&subject, from).await.map_err(AppError::internal)?;
    while let Some(record) = reader.next().await {
        let record = record.map_err(AppError::internal)?;
        let tick: MarkTick = serde_json::from_slice(&record.payload).map_err(AppError::internal)?;
        let positions = positions_of(cases, symbol).await?;
        let hedged = hedge::hedge_positions(cases, symbol).await?;
        // the closes an append left unknown, appended again first under their message ids
        let applied = applied_unsent(cases, state, symbol).await?;
        resend_unsent(log.as_ref(), state, symbol, (&positions, &hedged), &applied).await?;
        let holders = cases.cross_accounts(symbol).await?;
        let mut triggers = trigger_books(&cases.trigger_orders(symbol).await?);
        let price_tick = PriceTick {
            source: WorkingType::Mark,
            price: Ticks(tick.mark_price),
            seq: record.seq,
        };
        let Some(decided) = decide_tick(
            state,
            symbol,
            price_tick,
            (&positions, &hedged, &holders),
            &mut triggers,
        )
        .await?
        else {
            return Ok(());
        };
        let t = TickRun {
            log: log.as_ref(),
            cases,
            state,
            symbol,
            decided: &decided,
            positions: &positions,
            hedged: &hedged,
        };
        let mut fund: Option<i128> = None;
        let mut queue = decided.liquidations.iter();
        while let Some((side, l)) = queue.next() {
            if let Err(failed) = t.liquidate(*side, l, &mut fund).await {
                // the stages of the tick not sent go back to the episodes before it
                let mut liq = state.lock().await;
                if let Some(s) = liq.symbols.get_mut(symbol) {
                    if failed.undo {
                        s.revert(*side, l, &decided.before);
                    }
                    for (side, l) in queue {
                        s.revert(*side, l, &decided.before);
                    }
                }
                return Err(failed.error);
            }
        }
        run_triggers(
            cases,
            symbol,
            decided.units,
            (&positions, &hedged),
            triggers,
            price_tick,
        )
        .await?;
        if let Err(e) = cases.resend_triggered(symbol).await {
            tracing::warn!(%symbol, error = %e, "risk: fired orders not sent again");
        }
    }
    Ok(())
}

/// What one mark tick decided, under the state lock (RSK-24, RSK-51, RSK-54).
struct Decided {
    shard: u32,
    engine_symbol: Symbol,
    units: ContractUnits,
    marks: cross::MarkSet,
    cross: cross::CrossVerdicts,
    liquidations: Vec<(PositionSide, Liquidation)>,
    /// The episodes ahead of the tick, for a stage that never goes out (RSK-28).
    before: BTreeMap<(PositionSide, MemberId), Episode>,
}

/// Runs the tick through the symbol's liquidators under the state lock, with nothing awaited but
/// the lock: each liquidation is in flight from here ([`LiqSymbol::started`]). `None` for a
/// symbol the service does not hold.
async fn decide_tick(
    state: &LiqState,
    symbol: &str,
    price_tick: PriceTick,
    (positions, hedged, holders): (
        &BTreeMap<MemberId, Isolated>,
        &hedge::HedgePositions,
        &[super::CrossHolder],
    ),
    triggers: &mut hedge::SideBooks,
) -> Result<Option<Decided>, AppError> {
    let mut liq = state.lock().await;
    let Some(s) = liq.symbols.get_mut(symbol) else {
        return Ok(None);
    };
    s.last_mark = Some(cross::RecordedMark {
        mark: price_tick.price.0,
        seq: price_tick.seq,
    });
    // the cross accounts weighed as a whole (RSK-51), at the marks recorded with every decision
    // of the tick (RSK-54)
    let marks = cross::mark_set(&liq.symbols);
    let cross = cross::verdicts(&liq.symbols, symbol, holders, &marks)?;
    let Some(s) = liq.symbols.get_mut(symbol) else {
        return Ok(None);
    };
    let before = s.episodes();
    let mut liquidations: Vec<(PositionSide, Liquidation)> = s
        .liquidator
        .on_mark_with(
            price_tick,
            &s.tiers,
            s.units,
            positions,
            &cross.both,
            &mut triggers.both,
        )
        .map_err(AppError::internal)?
        .into_iter()
        .map(|l| (PositionSide::Both, l))
        .collect();
    match s
        .hedge
        .on_mark(price_tick, &s.tiers, s.units, hedged, &cross, triggers)
    {
        Ok(more) => liquidations.extend(more),
        Err(e) => {
            for (side, l) in &liquidations {
                s.revert(*side, l, &before);
            }
            return Err(e);
        }
    }
    for (side, l) in &liquidations {
        s.started(*side, l);
    }
    Ok(Some(Decided {
        shard: s.shard,
        engine_symbol: s.symbol.clone(),
        units: s.units,
        marks,
        cross,
        liquidations,
        before,
    }))
}

/// A liquidation that failed: `undo` when none of its commands can have reached the book.
struct Failed {
    error: AppError,
    undo: bool,
}

impl Failed {
    fn undo(error: AppError) -> Self {
        Self { error, undo: true }
    }
}

/// The calls of one mark tick's liquidations.
struct TickRun<'a> {
    log: &'a dyn EventLog,
    cases: &'a UseCases,
    state: &'a LiqState,
    symbol: &'a str,
    decided: &'a Decided,
    positions: &'a BTreeMap<MemberId, Isolated>,
    hedged: &'a hedge::HedgePositions,
}

impl TickRun<'_> {
    /// Expires the member's conditional orders, weighs a market close against the fund (RSK-52),
    /// records the decision (RSK-54) and appends the commands (RSK-24). `fund` is the fund as the
    /// tick's market closes draw on it, read once if needed.
    async fn liquidate(
        &self,
        side: PositionSide,
        l: &Liquidation,
        fund: &mut Option<i128>,
    ) -> Result<(), Failed> {
        let (cases, symbol, d) = (self.cases, self.symbol, self.decided);
        if !l.cancelled_triggers.is_empty() {
            cases
                .expire_member_triggers(symbol, Uuid::from_u128(l.member.0), side)
                .await
                .map_err(Failed::undo)?;
        }
        let mut weighed = None;
        if l.stage == LiquidationStage::FullMarket {
            let held = match *fund {
                Some(f) => f,
                None => cases
                    .insurance_balance(symbol)
                    .await
                    .map_err(Failed::undo)?,
            };
            let w = {
                let liq = self.state.lock().await;
                let Some(s) = liq.symbols.get(symbol) else {
                    return Ok(());
                };
                adl::decide(
                    s,
                    &d.marks,
                    side,
                    l,
                    self.positions,
                    self.hedged,
                    &d.cross,
                    held,
                )
                .map_err(Failed::undo)?
            };
            // a market close draws its deficit from the fund; an ADL nothing
            *fund = Some(if w.adl.is_some() {
                held
            } else {
                held - w.deficit
            });
            weighed = Some(w);
        }
        let is_cross = match side {
            PositionSide::Both => d.cross.both.contains_key(&l.member),
            PositionSide::Long => d.cross.long.contains_key(&l.member),
            PositionSide::Short => d.cross.short.contains_key(&l.member),
        };
        let decisions = adl::DecisionLog { log: self.log };
        let commands = (d.shard, &d.engine_symbol);
        if let Some((execution, record)) = weighed.and_then(|w| w.adl) {
            decisions.append(&record).await.map_err(Failed::undo)?;
            append_command(self.log, commands, &l.cancel_msg_id(symbol), l.cancel)
                .await
                .map_err(Failed::undo)?;
            // no order goes to the book: the episode goes on at the next tick
            if let Some(s) = self.state.lock().await.symbols.get_mut(symbol) {
                s.end_order(l.order_id);
            }
            match cases.apply_adl(&execution).await {
                Ok(applied) => {
                    tracing::warn!(%symbol, member_id = l.member.0, side = side.as_str(),
                    lots = applied.map_or(0, |a| a.lots), "risk: auto-deleveraged")
                }
                // decided again on the next tick from the positions as they are then
                Err(e) => tracing::error!(%symbol, id = %execution.id, error = %e,
                    "risk: ADL not applied"),
            }
            return Ok(());
        }
        decisions
            .append(&adl::RiskDecision::liquidation(
                symbol, &d.marks, side, l, is_cross,
            ))
            .await
            .map_err(Failed::undo)?;
        tracing::warn!(%symbol, member_id = l.member.0, stage = ?l.stage, ratio_bps = ?l.ratio_bps,
            order = l.order_id.0, "risk: liquidation");
        // a CancelAll alone changes no position: a stage whose cancel failed is decided again
        append_command(self.log, commands, &l.cancel_msg_id(symbol), l.cancel)
            .await
            .map_err(Failed::undo)?;
        // a failed close append has an unknown outcome: in flight, appended again next tick
        let close_seq = append_command(self.log, commands, &l.close_msg_id(symbol), l.close)
            .await
            .map_err(|error| Failed { error, undo: false })?;
        let mut liq = self.state.lock().await;
        let read = liq.ends.get(&d.shard).copied();
        if let Some(s) = liq.symbols.get_mut(symbol) {
            s.appended(l.order_id, close_seq, read);
        }
        Ok(())
    }
}

/// The orders in flight on `symbol` whose close no append stored that the projector recorded as
/// applied (RSK-28): their first copy was stored after all.
async fn applied_unsent(
    cases: &UseCases,
    state: &LiqState,
    symbol: &str,
) -> Result<BTreeSet<u64>, AppError> {
    let ids: Vec<u64> = {
        let liq = state.lock().await;
        let Some(s) = liq.symbols.get(symbol) else {
            return Ok(BTreeSet::new());
        };
        s.unsent()
            .iter()
            .map(|u| u.liquidation.order_id.0)
            .collect()
    };
    if ids.is_empty() {
        return Ok(BTreeSet::new());
    }
    cases.applied_liquidation_orders(symbol, &ids).await
}

/// Appends again, under its message id, the close of every order in flight on `symbol` whose
/// close no append stored (RSK-28); the log keeps each id once (EXC-21). Its `CancelAll` is never
/// appended again: it was stored before the close, and a copy stored past the log's duplicate
/// window would cancel the orders the member placed since. An order
/// the projector recorded as applied (`applied`, `futures_liquidation_orders`), or whose position
/// side is flat as stored (`positions`, `hedged`), is not appended again but ended: its first
/// close was stored, and a second copy past the log's duplicate window would settle nothing
/// (RSK-28).
pub(super) async fn resend_unsent(
    log: &dyn EventLog,
    state: &LiqState,
    symbol: &str,
    (positions, hedged): (&BTreeMap<MemberId, Isolated>, &hedge::HedgePositions),
    applied: &BTreeSet<u64>,
) -> Result<(), AppError> {
    let (unsent, shard, engine_symbol) = {
        let liq = state.lock().await;
        let Some(s) = liq.symbols.get(symbol) else {
            return Ok(());
        };
        (s.unsent(), s.shard, s.symbol.clone())
    };
    for sent in unsent {
        let l = &sent.liquidation;
        let open = match sent.side {
            PositionSide::Both => positions.get(&l.member),
            PositionSide::Long => hedged.long.get(&l.member),
            PositionSide::Short => hedged.short.get(&l.member),
        }
        .is_some_and(|p| p.position.direction().is_some());
        if !open || applied.contains(&l.order_id.0) {
            tracing::warn!(%symbol, order = l.order_id.0, side = sent.side.as_str(), open,
                "risk: liquidation close not appended again: stored before, or the position is closed");
            let mut liq = state.lock().await;
            if let Some(s) = liq.symbols.get_mut(symbol) {
                s.end_order(l.order_id);
            }
            continue;
        }
        // the stage's `CancelAll` was stored before its close was appended (a failed cancel
        // append reverts the stage): appended again past the log's duplicate window it would
        // cancel the member's newer orders, so only the close goes again (RSK-28)
        let commands = (shard, &engine_symbol);
        let close_seq = append_command(log, commands, &l.close_msg_id(symbol), l.close).await?;
        tracing::warn!(%symbol, order = l.order_id.0, side = sent.side.as_str(),
            "risk: liquidation close appended again");
        let mut liq = state.lock().await;
        let read = liq.ends.get(&shard).copied();
        if let Some(s) = liq.symbols.get_mut(symbol) {
            s.appended(l.order_id, close_seq, read);
        }
    }
    Ok(())
}

/// The open positions of `symbol` as stored, by member (RSK-23).
async fn positions_of(
    cases: &UseCases,
    symbol: &str,
) -> Result<BTreeMap<MemberId, Isolated>, AppError> {
    cases
        .open_positions(symbol)
        .await?
        .iter()
        .map(|(member, p)| Ok((MemberId(member.as_u128()), super::risk_engine::isolated(p)?)))
        .collect()
}

fn engine_side(s: FutSide) -> oxb_engine_matching::Side {
    match s {
        FutSide::Buy => oxb_engine_matching::Side::Buy,
        FutSide::Sell => oxb_engine_matching::Side::Sell,
    }
}

fn engine_tif(t: TimeInForce) -> EngineTif {
    match t {
        TimeInForce::Gtc => EngineTif::Gtc,
        TimeInForce::Ioc => EngineTif::Ioc,
        TimeInForce::Fok => EngineTif::Fok,
        TimeInForce::PostOnly => EngineTif::PostOnly,
    }
}

/// The trigger books of the stored untriggered orders of a symbol, one per position side (FUT-7,
/// RSK-53); an order a book refuses (a second TP or SL of a group, FUT-8) is left out and logged.
pub(super) fn trigger_books(orders: &[TriggerOrder]) -> hedge::SideBooks {
    let mut books = hedge::SideBooks::default();
    for o in orders {
        let book = books.of(o.position_side);
        let trigger = match o.order_type {
            OrderType::TakeProfit => TriggerKind::TakeProfit,
            OrderType::StopLoss => TriggerKind::StopLoss,
            _ => TriggerKind::Stop,
        };
        let conditional = Conditional {
            id: OrderId(o.id),
            member: MemberId(o.member.as_u128()),
            side: engine_side(o.side),
            trigger,
            stop: Ticks(o.stop_ticks),
            working_type: match o.working_type {
                FutWorking::Mark => WorkingType::Mark,
                FutWorking::Last => WorkingType::Contract,
            },
            size: o
                .lots
                .map_or(OrderSize::ClosePosition, |l| OrderSize::Lots(Lots(l))),
            reduce_only: o.reduce_only,
            execution: match o.limit {
                Some((price, tif)) => Execution::Limit {
                    price: Ticks(price),
                    tif: engine_tif(tif),
                },
                None => Execution::Market,
            },
            parent: o.parent.map(OrderId),
            armed: o.armed,
        };
        if let Err(e) = book.insert(conditional) {
            tracing::warn!(order = o.id, error = %e, "risk: conditional order left out of the trigger book");
        }
    }
    books
}

/// The lots a fired order's command trades.
fn fired_lots(command: &Command) -> u64 {
    match command {
        Command::Place(o) => match o.kind {
            OrderKind::Limit { size, .. } => size.0,
            OrderKind::Market {
                amount: MarketAmount::Base(size),
            } => size.0,
            _ => 0,
        },
        _ => 0,
    }
}

/// Evaluates the trigger books on `tick`, each against the positions of its side (the one-way
/// positions, the hedge long and short sides, RSK-53), and has the futures module apply the
/// decisions (FUT-7, FUT-19).
async fn run_triggers(
    cases: &UseCases,
    symbol: &str,
    units: ContractUnits,
    (positions, hedged): (&BTreeMap<MemberId, Isolated>, &hedge::HedgePositions),
    triggers: hedge::SideBooks,
    tick: PriceTick,
) -> Result<(), AppError> {
    let hedge::SideBooks { both, long, short } = triggers;
    let mut decisions: Vec<TriggerDecision> = Vec::new();
    for (mut book, held) in [
        (both, positions),
        (long, &hedged.long),
        (short, &hedged.short),
    ] {
        if book.is_empty() {
            continue;
        }
        let mut sides = PositionBook::new(units);
        for (member, iso) in held {
            sides.restore(*member, iso.position);
        }
        decisions.extend(
            book.on_tick(tick, &sides)
                .into_iter()
                .filter_map(trigger_decision),
        );
    }
    if decisions.is_empty() {
        return Ok(());
    }
    let tick = TriggerTick {
        working_type: match tick.source {
            WorkingType::Mark => FutWorking::Mark,
            WorkingType::Contract => FutWorking::Last,
        },
        ticks: tick.price.0,
        seq: tick.seq,
    };
    cases.apply_triggers(symbol, tick, &decisions).await
}

/// What the futures module does with one action of a trigger book (FUT-7, FUT-8).
pub(super) fn trigger_decision(action: TriggerAction) -> Option<TriggerDecision> {
    match action {
        TriggerAction::Submit(t) => Some(TriggerDecision::Fire {
            id: t.order.id.0,
            lots: fired_lots(&t.command),
        }),
        TriggerAction::Cancelled { order, reason } => {
            let reason = match reason {
                TriggerCancel::ReduceOnly => TriggerExpiry::ReduceOnly,
                TriggerCancel::Oco => TriggerExpiry::Oco,
                TriggerCancel::ParentCancelled => TriggerExpiry::ParentEnded,
                TriggerCancel::PositionClosed => TriggerExpiry::PositionClosed,
                TriggerCancel::User => return None,
            };
            Some(TriggerDecision::Expire {
                id: order.id.0,
                reason,
            })
        }
    }
}

/// Appends one book command of a liquidation to `cmd.perp.<shard>` under `msg_id` (RSK-24,
/// EXC-21); the sequence it is stored at, earlier for a message id the log holds already.
async fn append_command(
    log: &dyn EventLog,
    (shard, symbol): (u32, &Symbol),
    msg_id: &str,
    command: Command,
) -> Result<u64, AppError> {
    let subject = Subject::cmd(PERP_ENGINE, shard).map_err(AppError::internal)?;
    let bytes = codec::encode_command(&ShardCommand::Book {
        symbol: symbol.clone(),
        command,
    })
    .map_err(AppError::internal)?;
    log.append(&subject, msg_id, &bytes, None)
        .await
        .map(|a| a.seq())
        .map_err(AppError::internal)
}

/// Follows `evt.perp.<shard>` from its cursor (the log's end at the first start, RSK-28): a
/// liquidation order that ended, or whose close the engine has run, frees its member for the next
/// stage (RSK-24); the last trade price of a record is a `last` tick of the symbol's trigger book
/// (FUT-6). The lock is taken around the state mutation only.
async fn follow_ends(
    log: &Arc<dyn EventLog>,
    cases: &UseCases,
    state: &LiqState,
    shard: u32,
) -> Result<(), AppError> {
    let subject = Subject::evt(PERP_ENGINE, shard).map_err(AppError::internal)?;
    let cursor = state.lock().await.ends.get(&shard).copied();
    let from = match cursor {
        Some(read) => read + 1,
        None => {
            let last = log.last_seq(&subject).await.map_err(AppError::internal)?;
            state.lock().await.read_through(shard, last);
            last + 1
        }
    };
    let mut reader = log.read(&subject, from).await.map_err(AppError::internal)?;
    while let Some(record) = reader.next().await {
        let record = record.map_err(AppError::internal)?;
        let batch = codec::decode_batch(&record.payload).map_err(AppError::internal)?;
        let (symbol, events) = match (batch.symbol, batch.outcome) {
            (Some(symbol), Outcome::Events(events)) => (Some(symbol), events),
            _ => (None, Vec::new()),
        };
        let ended = events.iter().filter_map(|e| match *e {
            Event::OrderCancelled { id, .. }
            | Event::OrderDone { id, .. }
            | Event::OrderRejected { id, .. }
                if is_liquidation_order(id) =>
            {
                Some(id)
            }
            _ => None,
        });
        let units = {
            let mut liq = state.lock().await;
            let s = symbol
                .as_ref()
                .and_then(|symbol| liq.symbols.get_mut(symbol.as_str()));
            let units = s.map(|s| {
                for id in ended {
                    s.end_order(id);
                }
                s.units
            });
            liq.read_through(shard, record.seq);
            units
        };
        let last = events.iter().rev().find_map(|e| match e {
            Event::Trade(t) => Some(t.price),
            _ => None,
        });
        if let (Some(symbol), Some(units), Some(price)) = (symbol, units, last) {
            let tick = PriceTick {
                source: WorkingType::Contract,
                price,
                seq: record.seq,
            };
            // a failure skips this last-price tick, never the order ends of the log
            if let Err(e) = last_price_triggers(cases, symbol.as_str(), units, tick).await {
                tracing::warn!(%symbol, seq = record.seq, error = %e,
                    "risk: last-price triggers not evaluated");
            }
        }
    }
    Ok(())
}

/// Evaluates `symbol`'s trigger books on a last-price tick (FUT-6, FUT-19).
async fn last_price_triggers(
    cases: &UseCases,
    symbol: &str,
    units: ContractUnits,
    tick: PriceTick,
) -> Result<(), AppError> {
    let positions = positions_of(cases, symbol).await?;
    let hedged = hedge::hedge_positions(cases, symbol).await?;
    let triggers = trigger_books(&cases.trigger_orders(symbol).await?);
    run_triggers(cases, symbol, units, (&positions, &hedged), triggers, tick).await
}

/// The futures positions as the funding feed's [`FundingPositions`] (RSK-31, RSK-34).
struct DeskPositions {
    cases: Arc<UseCases>,
}

fn positions_error(e: impl std::fmt::Display) -> FundingFeedError {
    FundingFeedError::Positions(e.to_string())
}

#[async_trait]
impl FundingPositions for DeskPositions {
    async fn positions(
        &self,
        symbol: &Symbol,
    ) -> Result<Vec<(MemberId, Isolated)>, FundingFeedError> {
        let mut out = self
            .cases
            .open_positions(symbol.as_str())
            .await
            .map_err(positions_error)?
            .iter()
            .map(|(member, p)| {
                Ok((
                    MemberId(member.as_u128()),
                    super::risk_engine::isolated(p).map_err(positions_error)?,
                ))
            })
            .collect::<Result<Vec<_>, FundingFeedError>>()?;
        // hedge positions pay and receive on their own (RSK-31, RSK-53)
        out.extend(
            hedge::hedge_positions(&self.cases, symbol.as_str())
                .await
                .map_err(positions_error)?
                .all(),
        );
        out.sort_by_key(|(member, _)| *member);
        Ok(out)
    }

    async fn apply(&self, event: &FundingEvent) -> Result<(), FundingFeedError> {
        if event.payments.is_empty() {
            return Ok(());
        }
        let application = FundingApplication {
            symbol: event.symbol.clone(),
            funding_time: event.funding_time,
            payments: event
                .payments
                .iter()
                .map(|p| FundingPayment {
                    member: p.member_id,
                    long: p.direction == "long",
                    amount: p.amount.minor(),
                    due: p.due.minor(),
                })
                .collect(),
        };
        self.cases
            .apply_funding(&application)
            .await
            .map(|_| ())
            .map_err(positions_error)
    }
}
