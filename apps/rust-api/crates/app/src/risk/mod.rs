//! The `risk` service loop (EXC-20, RSK-28): for every perp market on a shard of `ENGINE_SHARDS`
//! it runs
//!
//! - the mark feed ([`crate::mark::run_mark`]) on the index (MKD-5) and the perp books, which it
//!   rebuilds from `evt.perp.<shard>` ([`oxb_mod_marketdata::app::follow_board`]) (RSK-1, RSK-8);
//! - funding ([`crate::funding::run_funding`]) over the futures positions, each event's payments
//!   applied once with their ledger entries ([`DeskPositions`], RSK-30..34);
//! - liquidation: each new mark tick of `evt.mark_<symbol>.0` goes to the symbol's
//!   [`Liquidator`] with the open positions as stored, whose `CancelAll` and close commands are
//!   appended to `cmd.perp.<shard>` under their message ids (RSK-20, RSK-24, EXC-21); the end of a
//!   liquidation order on `evt.perp.<shard>` (filled, IOC remainder expired, rejected) frees the
//!   member for the next stage ([`Liquidator::on_order_ended`]). Liquidation fills settle in the
//!   futures projector (RSK-25, FUT-13); a liquidation expires the member's conditional orders.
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

mod adl;
mod hedge;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use oxb_engine_matching::codec;
use oxb_engine_matching::{
    Command, Event, Lots, MarketAmount, MemberId, OrderId, OrderKind, Outcome, ShardCommand,
    Symbol, Ticks, TimeInForce as EngineTif,
};
use oxb_engine_risk::{
    Conditional, ContractUnits, Execution, FundingConfig, Isolated, Liquidation, LiquidationConfig,
    LiquidationStage, Liquidator, MarginTiers, MarkConfig, OrderSize, PositionBook, PriceTick,
    ShortfallPolicy, TriggerAction, TriggerCancel, TriggerKind, WorkingType, is_liquidation_order,
};
use oxb_infra_eventlog::{EventLog, Subject};
use oxb_infra_index::IndexLog;
use oxb_infra_index::eventlog::EventLogIndex;
use oxb_kernel_config::Config;
use oxb_kernel_core::AppError;
use oxb_mod_futures::app::{Engine, RiskMarket, UseCases};
use oxb_mod_futures::domain::{
    FundingApplication, FundingPayment, OrderType, PositionSide, Side as FutSide, TimeInForce,
    TriggerDecision, TriggerExpiry, TriggerOrder, TriggerTick, WorkingType as FutWorking,
};
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::adapters::{
    FuturesAudit, FuturesBook, FuturesDepth, FuturesFeeds, FuturesLedger, FuturesMatching,
    FuturesRisk,
};
use crate::funding::{
    FundingEvent, FundingFeed, FundingFeedError, FundingPositions, FundingSymbol,
};
use crate::mark::{MARK_INDEX_MAX_AGE_MS, MarkFeed, MarkLog, MarkSymbol, MarkTick};
use crate::{AppRunError, Runtime};
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_marketdata::app::{MarketBoard, follow_board};
use oxb_mod_spot::app::matching_service::PERP_ENGINE;

const COMPONENT: &str = "risk";

/// Wait before a stopped follower starts again, and between reads of the markets at start.
const RETRY: Duration = Duration::from_secs(5);

mod cross;
#[cfg(test)]
mod tests;

/// The liquidation state of one symbol.
struct LiqSymbol {
    shard: u32,
    symbol: Symbol,
    tiers: MarginTiers,
    units: ContractUnits,
    liquidator: Liquidator,
    /// The newest mark tick the service has run and its sequence, for the cross accounts of the
    /// other symbols (RSK-51, RSK-54).
    last_mark: Option<cross::RecordedMark>,
    /// The liquidators of the hedge positions (RSK-53).
    hedge: hedge::HedgeLiquidators,
}

type LiqState = Arc<Mutex<BTreeMap<String, LiqSymbol>>>;

fn component(e: impl std::fmt::Display) -> AppRunError {
    AppRunError::component(COMPONENT, e.to_string())
}

/// Wall clock, ms since the Unix epoch.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

/// The futures use cases on the runtime's components, as the `api` builds them.
fn use_cases(rt: &Runtime, cfg: &Config) -> UseCases {
    let deps = &rt.deps;
    UseCases::new(
        deps.db.clone(),
        deps.clock.clone(),
        Arc::new(FuturesLedger::new(deps)),
        Engine {
            matching: Arc::new(FuturesMatching::new(deps)),
            shards: cfg.engine.shards.clone(),
            max_inflight: cfg.engine.max_inflight,
            liq_fee_bps: cfg.engine.liq_fee_bps,
        },
        Arc::new(FuturesRisk),
        Arc::new(FuturesFeeds::new(deps)),
        Arc::new(FuturesAudit::new(deps)),
        Arc::new(FuturesBook::new(deps)),
        // the risk service runs no depth feed: the `api` publishes the perp books (FUT-20)
        Arc::new(FuturesDepth::new(MarketdataModule::new(deps).depth())),
        deps.realtime.clone(),
        deps.guards.clone(),
    )
}

/// The risk service until `stop` resolves (RSK-28).
///
/// # Errors
/// A runtime that does not build.
pub async fn run(
    cfg: &Config,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), AppRunError> {
    let rt = Runtime::build(cfg.clone()).await?;
    let cases = Arc::new(use_cases(&rt, cfg));
    let log = Arc::clone(&rt.deps.eventlog);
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
    let board = MarketBoard::new();
    let shards: BTreeSet<u32> = markets.iter().map(|m| m.shard).collect();
    for &shard in &shards {
        let (log, board, stop_rx) = (Arc::clone(&log), board.clone(), stop_rx.clone());
        tasks.spawn(async move {
            while !*stop_rx.borrow() {
                let ended = follow_board(
                    Arc::clone(&log),
                    board.clone(),
                    PERP_ENGINE,
                    shard,
                    1,
                    crate::run::stopped(stop_rx.clone()),
                )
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
                    symbol: Symbol::new(&m.market.symbol).map_err(component)?,
                    index_symbol: format!("{}{}", m.market.base_code, m.market.settle_code),
                    tick_size: m.market.tick_size,
                })
            })
            .collect::<Result<Vec<_>, AppRunError>>()?,
    );
    let index: Arc<dyn IndexLog> = Arc::new(EventLogIndex::new(Arc::clone(&log)));
    {
        let board = board.clone();
        let hub: Arc<dyn oxb_infra_realtime::StreamSender> = rt.deps.hub.clone();
        let log = Arc::clone(&log);
        let stop_rx = stop_rx.clone();
        tasks.spawn(async move {
            while !*stop_rx.borrow() {
                let ended = crate::mark::run_mark(
                    mark_feed.clone(),
                    Arc::clone(&index),
                    board.clone(),
                    MarkLog::new(Arc::clone(&log)),
                    Arc::clone(&hub),
                    crate::run::stopped(stop_rx.clone()),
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
                    symbol: Symbol::new(&m.market.symbol).map_err(component)?,
                    units: ContractUnits::new(m.spec.quote_per_tick_lot).map_err(component)?,
                    asset: m.market.settle_code.clone(),
                    asset_id: m.market.settle_asset_id,
                })
            })
            .collect::<Result<Vec<_>, AppRunError>>()?,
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
            if let Err(e) = crate::funding::run_funding(
                funding_feed,
                log,
                positions,
                crate::run::stopped(stop_rx),
            )
            .await
            {
                tracing::error!(error = %e, "risk: funding feed stopped");
            }
        });
    }

    // liquidation (RSK-20..27)
    let config = LiquidationConfig {
        fee_bps: cfg.engine.liq_fee_bps,
        partial_bps: cfg.engine.liq_partial_bps,
        shortfall: ShortfallPolicy::Adl,
    };
    let first_seq = now_ms().checked_shl(16).unwrap_or(0) & !oxb_engine_risk::LIQUIDATION_ORDER_BIT;
    let mut state = BTreeMap::new();
    for m in &markets {
        state.insert(m.market.symbol.clone(), liq_symbol(m, config, first_seq)?);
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
                    () = crate::run::stopped(stop_rx.clone()) => Ok(()),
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
                    () = crate::run::stopped(stop_rx.clone()) => Ok(()),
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
    drop(cases);
    rt.close(tokio::time::Instant::now() + Duration::from_secs(5))
        .await;
    Ok(())
}

fn liq_symbol(
    m: &RiskMarket,
    config: LiquidationConfig,
    first_seq: u64,
) -> Result<LiqSymbol, AppRunError> {
    Ok(LiqSymbol {
        shard: m.shard,
        symbol: Symbol::new(&m.market.symbol).map_err(component)?,
        tiers: crate::adapters::futures_risk::tiers(&m.spec).map_err(component)?,
        units: crate::adapters::futures_risk::units(&m.spec).map_err(component)?,
        liquidator: Liquidator::restore(config, first_seq, []),
        last_mark: None,
        hedge: hedge::HedgeLiquidators::new(config, first_seq),
    })
}

/// Follows `symbol`'s mark log from its end: each tick runs the liquidator over the open
/// positions and appends its commands (RSK-20, RSK-24).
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
        let holders = cases.cross_accounts(symbol).await?;
        let hedged = hedge::hedge_positions(cases, symbol).await?;
        let mut triggers = trigger_books(&cases.trigger_orders(symbol).await?);
        let mut state = state.lock().await;
        let Some(s) = state.get_mut(symbol) else {
            return Ok(());
        };
        s.last_mark = Some(cross::RecordedMark {
            mark: tick.mark_price,
            seq: record.seq,
        });
        // the cross accounts weighed as a whole (RSK-51), at the marks recorded with every
        // decision of the tick (RSK-54)
        let marks = cross::mark_set(&state);
        let cross = cross::verdicts(&state, symbol, &holders, &marks)?;
        let Some(s) = state.get_mut(symbol) else {
            return Ok(());
        };
        let price_tick = PriceTick {
            source: WorkingType::Mark,
            price: Ticks(tick.mark_price),
            seq: record.seq,
        };
        let mut liquidations: Vec<(PositionSide, Liquidation)> = s
            .liquidator
            .on_mark_with(
                price_tick,
                &s.tiers,
                s.units,
                &positions,
                &cross.both,
                &mut triggers.both,
            )
            .map_err(AppError::internal)?
            .into_iter()
            .map(|l| (PositionSide::Both, l))
            .collect();
        liquidations.extend(s.hedge.on_mark(
            price_tick,
            &s.tiers,
            s.units,
            &hedged,
            &cross,
            &mut triggers,
        )?);
        let decisions = adl::DecisionLog { log: log.as_ref() };
        // the fund as the tick's market closes would draw on it (RSK-52), read once if needed
        let mut fund: Option<i128> = None;
        for (side, l) in &liquidations {
            if !l.cancelled_triggers.is_empty() {
                cases
                    .expire_member_triggers(symbol, Uuid::from_u128(l.member.0), *side)
                    .await?;
            }
            let mut weighed = None;
            if l.stage == LiquidationStage::FullMarket {
                let held = match fund {
                    Some(f) => f,
                    None => cases.insurance_balance(symbol).await?,
                };
                let w = adl::decide(s, &marks, *side, l, &positions, &hedged, &cross, held)?;
                // a market close draws its deficit from the fund; an ADL nothing
                fund = Some(if w.adl.is_some() {
                    held
                } else {
                    held - w.deficit
                });
                weighed = Some(w);
            }
            let is_cross = match side {
                PositionSide::Both => cross.both.contains_key(&l.member),
                PositionSide::Long => cross.long.contains_key(&l.member),
                PositionSide::Short => cross.short.contains_key(&l.member),
            };
            if let Some((execution, record)) = weighed.and_then(|w| w.adl) {
                decisions.append(&record).await?;
                append_adl_cancel(log.as_ref(), s, l).await?;
                // no order goes to the book: the episode goes on at the next tick
                match side {
                    PositionSide::Both => {
                        s.liquidator.on_order_ended(l.order_id);
                    }
                    _ => s.hedge.end(*side, l.order_id),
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
                continue;
            }
            decisions
                .append(&adl::RiskDecision::liquidation(
                    symbol, &marks, *side, l, is_cross,
                ))
                .await?;
            append_liquidation(log.as_ref(), s, l).await?;
        }
        run_triggers(
            cases,
            symbol,
            s.units,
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

/// The open positions of `symbol` as stored, by member (RSK-23).
async fn positions_of(
    cases: &UseCases,
    symbol: &str,
) -> Result<BTreeMap<MemberId, Isolated>, AppError> {
    cases
        .open_positions(symbol)
        .await?
        .iter()
        .map(|(member, p)| {
            Ok((
                MemberId(member.as_u128()),
                crate::adapters::futures_risk::isolated(p)?,
            ))
        })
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
fn trigger_books(orders: &[TriggerOrder]) -> hedge::SideBooks {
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
fn trigger_decision(action: TriggerAction) -> Option<TriggerDecision> {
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

/// Appends the `CancelAll` of a liquidation an ADL replaced (RSK-52), under the liquidation's
/// cancel message id; its close is not sent.
async fn append_adl_cancel(
    log: &dyn EventLog,
    s: &LiqSymbol,
    l: &Liquidation,
) -> Result<(), AppError> {
    let subject = Subject::cmd(PERP_ENGINE, s.shard).map_err(AppError::internal)?;
    let bytes = codec::encode_command(&ShardCommand::Book {
        symbol: s.symbol.clone(),
        command: l.cancel,
    })
    .map_err(AppError::internal)?;
    log.append(&subject, &l.cancel_msg_id(s.symbol.as_str()), &bytes, None)
        .await
        .map_err(AppError::internal)?;
    Ok(())
}

/// Appends a liquidation's `CancelAll` then its close to `cmd.perp.<shard>` (RSK-24).
async fn append_liquidation(
    log: &dyn EventLog,
    s: &LiqSymbol,
    l: &Liquidation,
) -> Result<(), AppError> {
    let subject = Subject::cmd(PERP_ENGINE, s.shard).map_err(AppError::internal)?;
    let symbol = s.symbol.as_str();
    tracing::warn!(%symbol, member_id = l.member.0, stage = ?l.stage, ratio_bps = ?l.ratio_bps,
        order = l.order_id.0, "risk: liquidation");
    for (msg_id, command) in [
        (l.cancel_msg_id(symbol), l.cancel),
        (l.close_msg_id(symbol), l.close),
    ] {
        let bytes = codec::encode_command(&ShardCommand::Book {
            symbol: s.symbol.clone(),
            command,
        })
        .map_err(AppError::internal)?;
        log.append(&subject, &msg_id, &bytes, None)
            .await
            .map_err(AppError::internal)?;
    }
    Ok(())
}

/// Follows `evt.perp.<shard>` from its end: a liquidation order that ended frees its member for
/// the next stage (RSK-24); the last trade price of a record is a `last` tick of the symbol's
/// trigger book (FUT-6).
async fn follow_ends(
    log: &Arc<dyn EventLog>,
    cases: &UseCases,
    state: &LiqState,
    shard: u32,
) -> Result<(), AppError> {
    let subject = Subject::evt(PERP_ENGINE, shard).map_err(AppError::internal)?;
    let from = log.last_seq(&subject).await.map_err(AppError::internal)? + 1;
    let mut reader = log.read(&subject, from).await.map_err(AppError::internal)?;
    while let Some(record) = reader.next().await {
        let record = record.map_err(AppError::internal)?;
        let batch = codec::decode_batch(&record.payload).map_err(AppError::internal)?;
        let (Some(symbol), Outcome::Events(events)) = (batch.symbol, batch.outcome) else {
            continue;
        };
        let last = events.iter().rev().find_map(|e| match e {
            Event::Trade(t) => Some(t.price),
            _ => None,
        });
        if let Some(price) = last {
            let units = state.lock().await.get(symbol.as_str()).map(|s| s.units);
            if let Some(units) = units {
                let positions = positions_of(cases, symbol.as_str()).await?;
                let hedged = hedge::hedge_positions(cases, symbol.as_str()).await?;
                let triggers = trigger_books(&cases.trigger_orders(symbol.as_str()).await?);
                let tick = PriceTick {
                    source: WorkingType::Contract,
                    price,
                    seq: record.seq,
                };
                run_triggers(
                    cases,
                    symbol.as_str(),
                    units,
                    (&positions, &hedged),
                    triggers,
                    tick,
                )
                .await?;
            }
        }
        let ended: Vec<OrderId> = events
            .iter()
            .filter_map(|e| match *e {
                Event::OrderCancelled { id, .. }
                | Event::OrderDone { id, .. }
                | Event::OrderRejected { id, .. }
                    if is_liquidation_order(id) =>
                {
                    Some(id)
                }
                _ => None,
            })
            .collect();
        if ended.is_empty() {
            continue;
        }
        let mut state = state.lock().await;
        if let Some(s) = state.get_mut(symbol.as_str()) {
            for id in ended {
                if !s.liquidator.on_order_ended(id) {
                    s.hedge.on_order_ended(id);
                }
            }
        }
    }
    Ok(())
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
                    crate::adapters::futures_risk::isolated(p).map_err(positions_error)?,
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
