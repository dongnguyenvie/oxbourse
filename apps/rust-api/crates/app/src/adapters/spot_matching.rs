//! `oxb_mod_spot` reaches the spot matching shards (SPT-14, SPT-23, SPT-26) through the event log
//! and the records of `oxb_engine_matching` (ENG-581, ENG-583): its commands become shard command
//! records, the event records its answers.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use oxb_engine_matching::codec;
use oxb_engine_matching::{
    Asset as EngineAsset, CancelReason, Command, Event, EventBatch, MarketAmount, MemberId,
    NewOrder, OrderId, OrderKind as EngineKind, Outcome as EngineOutcome, RejectReason, Seq,
    ShardCommand, Side as EngineSide, Symbol, SymbolSpec, TimeInForce as EngineTif,
};
use oxb_infra_eventlog::{EventLog, Reader, Subject};
use oxb_kernel_core::{AppError, codes, ids};
use oxb_kernel_platform::Deps;
use oxb_mod_spot::app::{Answers, Matching};
use oxb_mod_spot::domain::{
    Answer, Asset, EngineEvent, EngineOrder, Fill, MarketSpec, OrderKind, OrderStatus, Outcome,
    Side, TimeInForce,
};
use uuid::Uuid;

use oxb_mod_spot::app::matching_service::{SPOT_ENGINE, engine_busy};

/// The event log as the spot module's [`Matching`].
pub struct SpotMatching {
    log: Arc<dyn EventLog>,
}

impl SpotMatching {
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
    Subject::cmd(SPOT_ENGINE, shard).map_err(down)
}

fn evt(shard: u32) -> Result<Subject, AppError> {
    Subject::evt(SPOT_ENGINE, shard).map_err(down)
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
        OrderKind::MarketBase { lots } => EngineKind::Market {
            amount: MarketAmount::Base(oxb_engine_matching::Lots(lots)),
        },
        OrderKind::MarketQuote { minor } => EngineKind::Market {
            amount: MarketAmount::Quote(minor),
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

fn asset(a: EngineAsset) -> Asset {
    match a {
        EngineAsset::Base => Asset::Base,
        EngineAsset::Quote => Asset::Quote,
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
            maker_fee: (asset(t.maker_fee.asset), t.maker_fee.amount),
            taker_fee: (asset(t.taker_fee.asset), t.taker_fee.amount),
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
struct SpotAnswers {
    reader: Reader,
}

#[async_trait]
impl Answers for SpotAnswers {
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
impl Matching for SpotMatching {
    async fn busy(&self, shard: u32, max_inflight: usize) -> Result<bool, AppError> {
        engine_busy(self.log.as_ref(), SPOT_ENGINE, shard, max_inflight)
            .await
            .map_err(down)
    }

    async fn head(&self, shard: u32) -> Result<u64, AppError> {
        self.log.last_seq(&cmd(shard)?).await.map_err(down)
    }

    async fn open(&self, shard: u32, symbol: &str, spec: &MarketSpec) -> Result<u64, AppError> {
        let command = ShardCommand::Open {
            symbol: Symbol::new(symbol).map_err(AppError::internal)?,
            spec: SymbolSpec {
                base_per_lot: spec.base_per_lot,
                quote_per_tick_lot: spec.quote_per_tick_lot,
                maker_fee_bps: spec.maker_fee_bps,
                taker_fee_bps: spec.taker_fee_bps,
                market_max_slippage_bps: spec.market_max_slippage_bps,
            },
        };
        self.append(shard, &format!("spot.open.{symbol}"), &command)
            .await
    }

    async fn place(&self, shard: u32, symbol: &str, order: &EngineOrder) -> Result<u64, AppError> {
        let command = ShardCommand::PlaceUntil {
            symbol: Symbol::new(symbol).map_err(AppError::internal)?,
            order: NewOrder {
                id: OrderId(order.id),
                member: member(order.member),
                side: side(order.side),
                kind: kind(order.kind),
                // the record's stream sequence replaces it (SPT-23)
                seq: Seq(0),
            },
            deadline_ms: order.deadline_ms,
        };
        self.append(shard, &format!("spot.place.{}", order.id), &command)
            .await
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
        let msg_id = format!("spot.cancel.{order}.{}", ids::new());
        self.book(shard, &msg_id, symbol, command).await
    }

    async fn cancel_all(&self, shard: u32, symbol: &str, by: Uuid) -> Result<u64, AppError> {
        let command = Command::CancelAll { member: member(by) };
        let msg_id = format!("spot.cancel_all.{symbol}.{}", ids::new());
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
        Ok(Box::new(SpotAnswers { reader }))
    }
}
