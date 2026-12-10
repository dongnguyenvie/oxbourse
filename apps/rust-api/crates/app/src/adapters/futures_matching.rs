//! `oxb_mod_futures` reaches the perp matching shards (FUT-6, SPT-23, SPT-26) through the event
//! log and the records of `oxb_engine_matching` (ENG-581, ENG-583): its commands become command
//! records of `cmd.perp.<shard>`, the records of `evt.perp.<shard>` its answers. A perp symbol is
//! opened with zero fee rates: the futures settlement charges the fee in the settle asset
//! (FUT-13).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use oxb_engine_matching::codec;
use oxb_engine_matching::{
    CancelReason, Command, Event, EventBatch, MemberId, NewOrder, OrderId, OrderKind as EngineKind,
    Outcome as EngineOutcome, RejectReason, Seq, ShardCommand, Side as EngineSide, Symbol,
    SymbolSpec, TimeInForce as EngineTif,
};
use oxb_infra_eventlog::{EventLog, Reader, Subject};
use oxb_kernel_core::{AppError, codes, ids};
use oxb_kernel_platform::Deps;
use oxb_mod_futures::app::{Answers, Matching};
use oxb_mod_futures::domain::{
    Answer, EngineEvent, EngineOrder, Fill, MarketSpec, OrderKind, OrderStatus, Outcome, Side,
    TimeInForce,
};
use uuid::Uuid;

use oxb_mod_futures::app::risk_service::PERP_ENGINE;

/// The event log as the futures module's [`Matching`].
pub struct FuturesMatching {
    log: Arc<dyn EventLog>,
}

impl FuturesMatching {
    /// The matching shards on the process's event log.
    pub fn new(deps: &Deps) -> Self {
        Self {
            log: Arc::clone(&deps.eventlog),
        }
    }

    async fn append(&self, shard: u32, msg_id: &str, c: &ShardCommand) -> Result<u64, AppError> {
        let bytes = codec::encode_command(c).map_err(AppError::internal)?;
        let at = self
            .log
            .append(&cmd(shard)?, msg_id, &bytes, None)
            .await
            .map_err(down)?;
        Ok(at.seq())
    }

    async fn book(
        &self,
        shard: u32,
        msg_id: &str,
        symbol: &str,
        c: Command,
    ) -> Result<u64, AppError> {
        let symbol = Symbol::new(symbol).map_err(AppError::internal)?;
        self.append(shard, msg_id, &ShardCommand::Book { symbol, command: c })
            .await
    }
}

/// A failure of the event log: 503 `ENGINE_UNAVAILABLE`.
fn down(e: impl std::fmt::Display) -> AppError {
    AppError::new(
        503,
        codes::ENGINE_UNAVAILABLE,
        "the matching engine is not reachable; try again",
    )
    .wrap(e.to_string())
}

fn cmd(shard: u32) -> Result<Subject, AppError> {
    Subject::cmd(PERP_ENGINE, shard).map_err(down)
}

fn evt(shard: u32) -> Result<Subject, AppError> {
    Subject::evt(PERP_ENGINE, shard).map_err(down)
}

fn member(id: Uuid) -> MemberId {
    MemberId(id.as_u128())
}

fn side(s: Side) -> EngineSide {
    match s {
        Side::Buy => EngineSide::Buy,
        Side::Sell => EngineSide::Sell,
    }
}

fn side_of(s: EngineSide) -> Side {
    match s {
        EngineSide::Buy => Side::Buy,
        EngineSide::Sell => Side::Sell,
    }
}

fn tif(t: TimeInForce) -> EngineTif {
    match t {
        TimeInForce::Gtc => EngineTif::Gtc,
        TimeInForce::Ioc => EngineTif::Ioc,
        TimeInForce::Fok => EngineTif::Fok,
        TimeInForce::PostOnly => EngineTif::PostOnly,
    }
}

fn kind(k: OrderKind) -> EngineKind {
    match k {
        OrderKind::Limit {
            ticks,
            lots,
            tif: t,
        } => EngineKind::Limit {
            price: oxb_engine_matching::Ticks(ticks),
            size: oxb_engine_matching::Lots(lots),
            tif: tif(t),
        },
    }
}

/// The stored reason of an engine reject (SPT-12).
fn reject_reason(r: RejectReason) -> &'static str {
    match r {
        RejectReason::DuplicateOrder => "duplicate_order",
        RejectReason::ZeroSize => "zero_size",
        RejectReason::ZeroPrice => "zero_price",
        RejectReason::Overflow => "overflow",
        RejectReason::PostOnlyWouldTake => "post_only_would_take",
        RejectReason::FokUnfillable => "fok_unfillable",
        RejectReason::NoLiquidity => "no_liquidity",
        RejectReason::DeadlinePassed => "deadline_passed",
    }
}

fn event(e: &Event) -> EngineEvent {
    match *e {
        Event::OrderAccepted(o) => EngineEvent::Accepted { order: o.id.0 },
        Event::OrderRejected { id, reason, .. } => EngineEvent::Rejected {
            order: id.0,
            reason: reject_reason(reason),
        },
        Event::Trade(t) => EngineEvent::Fill(Fill {
            maker_order: t.maker_order.0,
            maker_member: Uuid::from_u128(t.maker_member.0),
            taker_order: t.taker_order.0,
            taker_member: Uuid::from_u128(t.taker_member.0),
            taker_side: side_of(t.taker_side),
            ticks: t.price.0,
            lots: t.size.0,
            quote: t.quote,
        }),
        Event::OrderRested { id, .. } => EngineEvent::Rested { order: id.0 },
        Event::OrderCancelled {
            id,
            member: m,
            reason,
            ..
        } => EngineEvent::Cancelled {
            order: id.0,
            member: Uuid::from_u128(m.0),
            status: match reason {
                CancelReason::User | CancelReason::SelfTrade => OrderStatus::Canceled,
                CancelReason::Expired => OrderStatus::Expired,
            },
        },
        Event::OrderDone { id, .. } => EngineEvent::Done { order: id.0 },
        Event::CancelRejected { id, .. } => EngineEvent::CancelRejected { order: id.0 },
    }
}

/// The place command of `order`: `PlaceUntil` its deadline when it has one (a gateway order,
/// FUT-12: the engine rejects it `deadline_passed` when the log stores it later), else a plain
/// `Place` (a fired conditional order, FUT-19).
fn place_command(symbol: &str, order: &EngineOrder) -> Result<ShardCommand, AppError> {
    let symbol = Symbol::new(symbol).map_err(AppError::internal)?;
    let new = NewOrder {
        id: OrderId(order.id),
        member: member(order.member),
        side: side(order.side),
        kind: kind(order.kind),
        // the record's stream sequence replaces it (SPT-23)
        seq: Seq(0),
    };
    Ok(match order.deadline_ms {
        Some(deadline_ms) => ShardCommand::PlaceUntil {
            symbol,
            order: new,
            deadline_ms,
        },
        None => ShardCommand::Book {
            symbol,
            command: Command::Place(new),
        },
    })
}

fn answer(b: EventBatch) -> Answer {
    Answer {
        seq: b.seq,
        symbol: b.symbol.map(|s| s.as_str().to_owned()),
        outcome: match b.outcome {
            EngineOutcome::Events(events) => Outcome::Events(events.iter().map(event).collect()),
            EngineOutcome::Opened(_)
            | EngineOutcome::AlreadyOpen
            | EngineOutcome::InvalidSpec(_) => Outcome::Open,
            EngineOutcome::UnknownSymbol => Outcome::UnknownSymbol,
            EngineOutcome::Malformed => Outcome::Malformed,
        },
    }
}

/// The decoded records of a reader.
struct FuturesAnswers {
    reader: Reader,
}

#[async_trait]
impl Answers for FuturesAnswers {
    async fn next(&mut self) -> Option<Result<Answer, AppError>> {
        let record = match self.reader.next().await? {
            Ok(r) => r,
            Err(e) => return Some(Err(down(e))),
        };
        Some(
            codec::decode_batch(&record.payload)
                .map(answer)
                .map_err(AppError::internal),
        )
    }
}

#[async_trait]
impl Matching for FuturesMatching {
    async fn backlog(&self, shard: u32) -> Result<u64, AppError> {
        let commands = self.log.last_seq(&cmd(shard)?).await.map_err(down)?;
        let events = self.log.last_seq(&evt(shard)?).await.map_err(down)?;
        Ok(commands.saturating_sub(events))
    }

    async fn head(&self, shard: u32) -> Result<u64, AppError> {
        self.log.last_seq(&cmd(shard)?).await.map_err(down)
    }

    async fn open(&self, shard: u32, symbol: &str, spec: &MarketSpec) -> Result<u64, AppError> {
        let command = ShardCommand::Open {
            symbol: Symbol::new(symbol).map_err(AppError::internal)?,
            spec: SymbolSpec {
                base_per_lot: 1,
                quote_per_tick_lot: spec.quote_per_tick_lot,
                maker_fee_bps: 0,
                taker_fee_bps: 0,
                market_max_slippage_bps: spec.market_max_slippage_bps,
            },
        };
        self.append(shard, &format!("perp.open.{symbol}"), &command)
            .await
    }

    async fn place(&self, shard: u32, symbol: &str, order: &EngineOrder) -> Result<u64, AppError> {
        let command = place_command(symbol, order)?;
        self.append(shard, &format!("perp.place.{}", order.id), &command)
            .await
    }

    async fn place_as(
        &self,
        shard: u32,
        symbol: &str,
        order: &EngineOrder,
        msg_id: &str,
    ) -> Result<u64, AppError> {
        let command = place_command(symbol, order)?;
        self.append(shard, msg_id, &command).await
    }

    async fn cancel(
        &self,
        shard: u32,
        symbol: &str,
        order: u64,
        by: Uuid,
    ) -> Result<u64, AppError> {
        let command = Command::Cancel {
            id: OrderId(order),
            member: member(by),
        };
        let msg_id = format!("perp.cancel.{order}.{}", ids::new());
        self.book(shard, &msg_id, symbol, command).await
    }

    async fn cancel_all(&self, shard: u32, symbol: &str, by: Uuid) -> Result<u64, AppError> {
        let command = Command::CancelAll { member: member(by) };
        let msg_id = format!("perp.cancel_all.{symbol}.{}", ids::new());
        self.book(shard, &msg_id, symbol, command).await
    }

    async fn answer(
        &self,
        shard: u32,
        seq: u64,
        wait: Duration,
    ) -> Result<Option<Answer>, AppError> {
        let subject = evt(shard)?;
        let read = async {
            let mut reader = self.log.read(&subject, seq).await?;
            while let Some(record) = reader.next().await {
                let record = record?;
                if record.seq == seq {
                    return Ok(Some(record.payload));
                }
            }
            Ok::<_, oxb_infra_eventlog::EventLogError>(None)
        };
        match tokio::time::timeout(wait, read).await {
            Err(_) | Ok(Ok(None)) => Ok(None),
            Ok(Err(e)) => Err(down(e)),
            Ok(Ok(Some(payload))) => codec::decode_batch(&payload)
                .map(|b| Some(answer(b)))
                .map_err(AppError::internal),
        }
    }

    async fn answers(&self, shard: u32, from: u64) -> Result<Box<dyn Answers>, AppError> {
        let reader = self.log.read(&evt(shard)?, from).await.map_err(down)?;
        Ok(Box::new(FuturesAnswers { reader }))
    }
}
