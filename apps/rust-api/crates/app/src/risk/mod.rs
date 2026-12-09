//! The `risk` service loop (EXC-20, RSK-28): for every perp market on a shard of `ENGINE_SHARDS`
//! it runs
//!
//! - the mark feed ([`crate::mark::run_mark`]) on the index (MKD-5) and the perp books, which it
//!   rebuilds from `evt.perp.<shard>` ([`crate::marketdata::follow_board`]) (RSK-1, RSK-8);
//! - funding ([`crate::funding::run_funding`]) over the futures positions, each event's payments
//!   applied once with their ledger entries ([`DeskPositions`], RSK-30..34);
//! - liquidation: each new mark tick of `evt.mark_<symbol>.0` goes to the symbol's
//!   [`Liquidator`] with the open positions as stored, whose `CancelAll` and close commands are
//!   appended to `cmd.perp.<shard>` under their message ids (RSK-20, RSK-24, EXC-21); the end of a
//!   liquidation order on `evt.perp.<shard>` (filled, IOC remainder expired, rejected) frees the
//!   member for the next stage ([`Liquidator::on_order_ended`]). Liquidation fills settle in the
//!   futures projector (RSK-25, FUT-13).
//!
//! The liquidator holds no snapshot in v1: a restart starts each symbol with no episode, its
//! order ids from a sequence that starts at the start time in ms × 2¹⁶ (unique across restarts,
//! below `LIQUIDATION_ORDER_BIT`), and reads the mark and event logs from their ends.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use oxb_engine_matching::codec;
use oxb_engine_matching::{Event, MemberId, OrderId, Outcome, ShardCommand, Symbol};
use oxb_engine_risk::{
    ContractUnits, FundingConfig, Isolated, Liquidation, LiquidationConfig, Liquidator,
    MarginTiers, MarkConfig, PriceTick, ShortfallPolicy, TriggerBook, WorkingType,
    is_liquidation_order,
};
use oxb_infra_eventlog::{EventLog, Subject};
use oxb_infra_index::IndexLog;
use oxb_infra_index::eventlog::EventLogIndex;
use oxb_kernel_config::Config;
use oxb_kernel_core::AppError;
use oxb_mod_futures::app::{Engine, RiskMarket, UseCases};
use oxb_mod_futures::domain::{FundingApplication, FundingPayment};
use tokio::sync::{Mutex, watch};

use crate::adapters::{
    FuturesAudit, FuturesBook, FuturesFeeds, FuturesLedger, FuturesMatching, FuturesRisk,
};
use crate::funding::{
    FundingEvent, FundingFeed, FundingFeedError, FundingPositions, FundingSymbol,
};
use crate::mark::{MARK_INDEX_MAX_AGE_MS, MarkFeed, MarkLog, MarkSymbol, MarkTick};
use crate::marketdata::{MarketBoard, follow_board};
use crate::matching::PERP_ENGINE;
use crate::{AppRunError, Runtime};

const COMPONENT: &str = "risk";

/// Wait before a stopped follower starts again, and between reads of the markets at start.
const RETRY: Duration = Duration::from_secs(5);

/// The liquidation state of one symbol.
struct LiqSymbol {
    shard: u32,
    symbol: Symbol,
    tiers: MarginTiers,
    units: ContractUnits,
    liquidator: Liquidator,
    /// Conditional orders are not taken yet (FUT-12): the book stays empty.
    triggers: TriggerBook,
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
            Err(e) => tracing::warn!(err = %e, "risk: markets not readable; retrying"),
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
                    tracing::warn!(shard, err = %e, "risk: perp book follower stopped; restarting");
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
                    tracing::error!(err = %e, "risk: mark feed stopped; restarting");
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
                tracing::error!(err = %e, "risk: funding feed stopped");
            }
        });
    }

    // liquidation (RSK-20..27)
    let config = LiquidationConfig {
        fee_bps: cfg.engine.liq_fee_bps,
        partial_bps: cfg.engine.liq_partial_bps,
        shortfall: ShortfallPolicy::PauseReduceOnly,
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
                    tracing::warn!(%symbol, err = %e, "risk: liquidation follower stopped; restarting");
                }
                tokio::time::sleep(RETRY).await;
            }
        });
    }
    for &shard in &shards {
        let (log, state, stop_rx) = (Arc::clone(&log), Arc::clone(&state), stop_rx.clone());
        tasks.spawn(async move {
            while !*stop_rx.borrow() {
                let ended = tokio::select! {
                    r = follow_ends(&log, &state, shard) => r,
                    () = crate::run::stopped(stop_rx.clone()) => Ok(()),
                };
                if let Err(e) = ended {
                    tracing::warn!(shard, err = %e, "risk: order-end follower stopped; restarting");
                }
                tokio::time::sleep(RETRY).await;
            }
        });
    }
    tracing::info!(
        markets = markets.len(),
        "risk: mark, funding and liquidation running"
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
        triggers: TriggerBook::new(),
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
        let positions: BTreeMap<MemberId, Isolated> = cases
            .open_positions(symbol)
            .await?
            .iter()
            .map(|(member, p)| {
                Ok((
                    MemberId(member.as_u128()),
                    crate::adapters::futures_risk::isolated(p)?,
                ))
            })
            .collect::<Result<_, AppError>>()?;
        let mut state = state.lock().await;
        let Some(s) = state.get_mut(symbol) else {
            return Ok(());
        };
        let price_tick = PriceTick {
            source: WorkingType::Mark,
            price: oxb_engine_matching::Ticks(tick.mark_price),
            seq: record.seq,
        };
        let liquidations = s
            .liquidator
            .on_mark(price_tick, &s.tiers, s.units, &positions, &mut s.triggers)
            .map_err(AppError::internal)?;
        for l in &liquidations {
            append_liquidation(log.as_ref(), s, l).await?;
        }
    }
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
    tracing::warn!(%symbol, member = l.member.0, stage = ?l.stage, ratio_bps = ?l.ratio_bps,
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
/// the next stage (RSK-24).
async fn follow_ends(
    log: &Arc<dyn EventLog>,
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
                s.liquidator.on_order_ended(id);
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
        self.cases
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
            .collect()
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
