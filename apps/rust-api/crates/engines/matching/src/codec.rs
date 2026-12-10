//! Binary encoding of the shard streams and snapshots (SPT-24): little-endian integers, one tag
//! byte per enum variant, a format byte first. Hand-written so equal values always give equal
//! bytes (EXC-22) and nothing in the engine depends on a serializer's layout.

use crate::command::{Command, MarketAmount, NewOrder, OrderKind, TimeInForce};
use crate::event::{CancelReason, Event, RejectReason, Remaining, Trade};
use crate::shard::{BookState, EventBatch, Outcome, ShardCommand, Snapshot, Symbol};
use crate::spec::{Asset, Fee, SpecError, SymbolSpec};
use crate::types::{Lots, MemberId, OrderId, RestingOrder, Seq, Side, Ticks};

/// Format byte of a command record.
pub const COMMAND_FORMAT: u8 = 0xC1;
/// Format byte of an event record.
pub const EVENT_FORMAT: u8 = 0xE1;
/// Format byte of a snapshot.
pub const SNAPSHOT_FORMAT: u8 = 0x51;

/// Why bytes did not decode.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CodecError {
    /// The input ended inside a value.
    #[error("codec: truncated input")]
    Truncated,
    /// The first byte is not the expected format.
    #[error("codec: format byte {found:#04x}, expected {expected:#04x}")]
    Format {
        /// Byte expected.
        expected: u8,
        /// Byte found.
        found: u8,
    },
    /// An enum tag out of range.
    #[error("codec: unknown {what} tag {tag}")]
    Tag {
        /// Which enum.
        what: &'static str,
        /// Tag found.
        tag: u8,
    },
    /// A symbol name that [`Symbol::new`] refuses.
    #[error("codec: invalid symbol")]
    Symbol,
    /// Bytes left after the value.
    #[error("codec: trailing bytes")]
    Trailing,
    /// A length that does not fit the format.
    #[error("codec: length too large")]
    Length,
}

/// Encodes a command record.
pub fn encode_command(c: &ShardCommand) -> Result<Vec<u8>, CodecError> {
    let mut w = W(vec![COMMAND_FORMAT]);
    match c {
        ShardCommand::Open { symbol, spec } => {
            w.u8(0);
            w.symbol(symbol)?;
            w.spec(spec);
        }
        ShardCommand::Book { symbol, command } => {
            w.u8(1);
            w.symbol(symbol)?;
            w.command(command);
        }
        ShardCommand::PlaceUntil {
            symbol,
            order,
            deadline_ms,
        } => {
            w.u8(2);
            w.symbol(symbol)?;
            w.order(order);
            w.u64(*deadline_ms);
        }
    }
    Ok(w.0)
}

/// Decodes a command record; a `Place` gets `seq` as its order sequence.
pub fn decode_command(bytes: &[u8], seq: u64) -> Result<ShardCommand, CodecError> {
    let mut r = R::new(bytes, COMMAND_FORMAT)?;
    let c = match r.u8()? {
        0 => ShardCommand::Open {
            symbol: r.symbol()?,
            spec: r.spec()?,
        },
        1 => ShardCommand::Book {
            symbol: r.symbol()?,
            command: r.command(Seq(seq))?,
        },
        2 => ShardCommand::PlaceUntil {
            symbol: r.symbol()?,
            order: r.order(Seq(seq))?,
            deadline_ms: r.u64()?,
        },
        tag => {
            return Err(CodecError::Tag {
                what: "command",
                tag,
            });
        }
    };
    r.end()?;
    Ok(c)
}

/// Encodes an event record.
pub fn encode_batch(b: &EventBatch) -> Result<Vec<u8>, CodecError> {
    let mut w = W(vec![EVENT_FORMAT]);
    w.u64(b.seq);
    match &b.symbol {
        None => w.u8(0),
        Some(s) => {
            w.u8(1);
            w.symbol(s)?;
        }
    }
    match &b.outcome {
        Outcome::Opened(spec) => {
            w.u8(0);
            w.spec(spec);
        }
        Outcome::AlreadyOpen => w.u8(1),
        Outcome::InvalidSpec(e) => {
            w.u8(2);
            w.u8(match e {
                SpecError::ZeroUnit => 0,
                SpecError::FeeTooHigh => 1,
            });
        }
        Outcome::UnknownSymbol => w.u8(3),
        Outcome::Events(events) => {
            w.u8(4);
            w.len(events.len())?;
            for e in events {
                w.event(e);
            }
        }
        Outcome::Malformed => w.u8(5),
    }
    Ok(w.0)
}

/// Decodes an event record.
pub fn decode_batch(bytes: &[u8]) -> Result<EventBatch, CodecError> {
    let mut r = R::new(bytes, EVENT_FORMAT)?;
    let seq = r.u64()?;
    let symbol = match r.u8()? {
        0 => None,
        1 => Some(r.symbol()?),
        tag => {
            return Err(CodecError::Tag {
                what: "option",
                tag,
            });
        }
    };
    let outcome = match r.u8()? {
        0 => Outcome::Opened(r.spec()?),
        1 => Outcome::AlreadyOpen,
        2 => Outcome::InvalidSpec(match r.u8()? {
            0 => SpecError::ZeroUnit,
            1 => SpecError::FeeTooHigh,
            tag => {
                return Err(CodecError::Tag {
                    what: "spec error",
                    tag,
                });
            }
        }),
        3 => Outcome::UnknownSymbol,
        4 => {
            let n = r.len()?;
            let mut events = Vec::new();
            for _ in 0..n {
                events.push(r.event()?);
            }
            Outcome::Events(events)
        }
        5 => Outcome::Malformed,
        tag => {
            return Err(CodecError::Tag {
                what: "outcome",
                tag,
            });
        }
    };
    r.end()?;
    Ok(EventBatch {
        seq,
        symbol,
        outcome,
    })
}

/// Encodes a snapshot.
pub fn encode_snapshot(s: &Snapshot) -> Result<Vec<u8>, CodecError> {
    let mut w = W(vec![SNAPSHOT_FORMAT]);
    w.u64(s.last_seq);
    w.len(s.books.len())?;
    for b in &s.books {
        w.symbol(&b.symbol)?;
        w.spec(&b.spec);
        w.len(b.orders.len())?;
        for o in &b.orders {
            w.u64(o.id.0);
            w.u128(o.member.0);
            w.side(o.side);
            w.u64(o.price.0);
            w.u64(o.remaining.0);
            w.u64(o.seq.0);
        }
    }
    Ok(w.0)
}

/// Decodes a snapshot.
pub fn decode_snapshot(bytes: &[u8]) -> Result<Snapshot, CodecError> {
    let mut r = R::new(bytes, SNAPSHOT_FORMAT)?;
    let last_seq = r.u64()?;
    let n = r.len()?;
    let mut books = Vec::new();
    for _ in 0..n {
        let symbol = r.symbol()?;
        let spec = r.spec()?;
        let m = r.len()?;
        let mut orders = Vec::new();
        for _ in 0..m {
            orders.push(RestingOrder {
                id: OrderId(r.u64()?),
                member: MemberId(r.u128()?),
                side: r.side()?,
                price: Ticks(r.u64()?),
                remaining: Lots(r.u64()?),
                seq: Seq(r.u64()?),
            });
        }
        books.push(BookState {
            symbol,
            spec,
            orders,
        });
    }
    r.end()?;
    Ok(Snapshot { last_seq, books })
}

struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u128(&mut self, v: u128) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn len(&mut self, n: usize) -> Result<(), CodecError> {
        self.u32(u32::try_from(n).map_err(|_| CodecError::Length)?);
        Ok(())
    }
    fn symbol(&mut self, s: &Symbol) -> Result<(), CodecError> {
        let b = s.as_str().as_bytes();
        self.u8(u8::try_from(b.len()).map_err(|_| CodecError::Length)?);
        self.0.extend_from_slice(b);
        Ok(())
    }
    fn side(&mut self, s: Side) {
        self.u8(match s {
            Side::Buy => 0,
            Side::Sell => 1,
        });
    }
    fn spec(&mut self, s: &SymbolSpec) {
        self.u128(s.base_per_lot);
        self.u128(s.quote_per_tick_lot);
        self.u32(s.maker_fee_bps);
        self.u32(s.taker_fee_bps);
        self.u32(s.market_max_slippage_bps);
    }
    fn kind(&mut self, k: &OrderKind) {
        match *k {
            OrderKind::Limit { price, size, tif } => {
                self.u8(0);
                self.u64(price.0);
                self.u64(size.0);
                self.u8(match tif {
                    TimeInForce::Gtc => 0,
                    TimeInForce::Ioc => 1,
                    TimeInForce::Fok => 2,
                    TimeInForce::PostOnly => 3,
                });
            }
            OrderKind::Market { amount } => {
                self.u8(1);
                match amount {
                    MarketAmount::Base(l) => {
                        self.u8(0);
                        self.u64(l.0);
                    }
                    MarketAmount::Quote(q) => {
                        self.u8(1);
                        self.u128(q);
                    }
                }
            }
        }
    }
    /// A new order without its sequence (the stream gives it).
    fn order(&mut self, o: &NewOrder) {
        self.u64(o.id.0);
        self.u128(o.member.0);
        self.side(o.side);
        self.kind(&o.kind);
    }
    fn command(&mut self, c: &Command) {
        match c {
            Command::Place(o) => {
                self.u8(0);
                self.order(o);
            }
            Command::Cancel { id, member } => {
                self.u8(1);
                self.u64(id.0);
                self.u128(member.0);
            }
            Command::CancelAll { member } => {
                self.u8(2);
                self.u128(member.0);
            }
        }
    }
    fn fee(&mut self, f: &Fee) {
        self.u8(match f.asset {
            Asset::Base => 0,
            Asset::Quote => 1,
        });
        self.u128(f.amount);
    }
    fn remaining(&mut self, r: Remaining) {
        match r {
            Remaining::Lots(l) => {
                self.u8(0);
                self.u64(l.0);
            }
            Remaining::Quote(q) => {
                self.u8(1);
                self.u128(q);
            }
        }
    }
    fn event(&mut self, e: &Event) {
        match e {
            Event::OrderAccepted(o) => {
                self.u8(0);
                self.order(o);
                self.u64(o.seq.0);
            }
            Event::OrderRejected { id, member, reason } => {
                self.u8(1);
                self.u64(id.0);
                self.u128(member.0);
                self.u8(match reason {
                    RejectReason::DuplicateOrder => 0,
                    RejectReason::ZeroSize => 1,
                    RejectReason::Overflow => 2,
                    RejectReason::PostOnlyWouldTake => 3,
                    RejectReason::FokUnfillable => 4,
                    RejectReason::NoLiquidity => 5,
                    RejectReason::DeadlinePassed => 6,
                    RejectReason::ZeroPrice => 7,
                });
            }
            Event::Trade(t) => {
                self.u8(2);
                self.u64(t.maker_order.0);
                self.u128(t.maker_member.0);
                self.u64(t.taker_order.0);
                self.u128(t.taker_member.0);
                self.side(t.taker_side);
                self.u64(t.price.0);
                self.u64(t.size.0);
                self.u128(t.base);
                self.u128(t.quote);
                self.fee(&t.maker_fee);
                self.fee(&t.taker_fee);
            }
            Event::OrderRested {
                id,
                member,
                side,
                price,
                remaining,
            } => {
                self.u8(3);
                self.u64(id.0);
                self.u128(member.0);
                self.side(*side);
                self.u64(price.0);
                self.u64(remaining.0);
            }
            Event::OrderCancelled {
                id,
                member,
                side,
                remaining,
                reason,
            } => {
                self.u8(4);
                self.u64(id.0);
                self.u128(member.0);
                self.side(*side);
                self.remaining(*remaining);
                self.u8(match reason {
                    CancelReason::User => 0,
                    CancelReason::Expired => 1,
                    CancelReason::SelfTrade => 2,
                });
            }
            Event::OrderDone { id, member, side } => {
                self.u8(5);
                self.u64(id.0);
                self.u128(member.0);
                self.side(*side);
            }
            Event::CancelRejected { id, member } => {
                self.u8(6);
                self.u64(id.0);
                self.u128(member.0);
            }
        }
    }
}

struct R<'a>(&'a [u8]);

impl<'a> R<'a> {
    fn new(bytes: &'a [u8], format: u8) -> Result<Self, CodecError> {
        let mut r = Self(bytes);
        let found = r.u8()?;
        if found == format {
            Ok(r)
        } else {
            Err(CodecError::Format {
                expected: format,
                found,
            })
        }
    }
    fn take<const N: usize>(&mut self) -> Result<[u8; N], CodecError> {
        let (head, rest) = self
            .0
            .split_first_chunk::<N>()
            .ok_or(CodecError::Truncated)?;
        self.0 = rest;
        Ok(*head)
    }
    fn end(&self) -> Result<(), CodecError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(CodecError::Trailing)
        }
    }
    fn u8(&mut self) -> Result<u8, CodecError> {
        Ok(self.take::<1>()?[0])
    }
    fn u32(&mut self) -> Result<u32, CodecError> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    fn u64(&mut self) -> Result<u64, CodecError> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    fn u128(&mut self) -> Result<u128, CodecError> {
        Ok(u128::from_le_bytes(self.take()?))
    }
    fn len(&mut self) -> Result<u32, CodecError> {
        self.u32()
    }
    fn symbol(&mut self) -> Result<Symbol, CodecError> {
        let n = usize::from(self.u8()?);
        if self.0.len() < n {
            return Err(CodecError::Truncated);
        }
        let (name, rest) = self.0.split_at(n);
        self.0 = rest;
        let name = std::str::from_utf8(name).map_err(|_| CodecError::Symbol)?;
        Symbol::new(name).map_err(|_| CodecError::Symbol)
    }
    fn side(&mut self) -> Result<Side, CodecError> {
        match self.u8()? {
            0 => Ok(Side::Buy),
            1 => Ok(Side::Sell),
            tag => Err(CodecError::Tag { what: "side", tag }),
        }
    }
    fn spec(&mut self) -> Result<SymbolSpec, CodecError> {
        Ok(SymbolSpec {
            base_per_lot: self.u128()?,
            quote_per_tick_lot: self.u128()?,
            maker_fee_bps: self.u32()?,
            taker_fee_bps: self.u32()?,
            market_max_slippage_bps: self.u32()?,
        })
    }
    fn kind(&mut self) -> Result<OrderKind, CodecError> {
        match self.u8()? {
            0 => {
                let price = Ticks(self.u64()?);
                let size = Lots(self.u64()?);
                let tif = match self.u8()? {
                    0 => TimeInForce::Gtc,
                    1 => TimeInForce::Ioc,
                    2 => TimeInForce::Fok,
                    3 => TimeInForce::PostOnly,
                    tag => return Err(CodecError::Tag { what: "tif", tag }),
                };
                Ok(OrderKind::Limit { price, size, tif })
            }
            1 => {
                let amount = match self.u8()? {
                    0 => MarketAmount::Base(Lots(self.u64()?)),
                    1 => MarketAmount::Quote(self.u128()?),
                    tag => {
                        return Err(CodecError::Tag {
                            what: "amount",
                            tag,
                        });
                    }
                };
                Ok(OrderKind::Market { amount })
            }
            tag => Err(CodecError::Tag { what: "kind", tag }),
        }
    }
    fn order(&mut self, seq: Seq) -> Result<NewOrder, CodecError> {
        Ok(NewOrder {
            id: OrderId(self.u64()?),
            member: MemberId(self.u128()?),
            side: self.side()?,
            kind: self.kind()?,
            seq,
        })
    }
    fn command(&mut self, seq: Seq) -> Result<Command, CodecError> {
        match self.u8()? {
            0 => Ok(Command::Place(self.order(seq)?)),
            1 => Ok(Command::Cancel {
                id: OrderId(self.u64()?),
                member: MemberId(self.u128()?),
            }),
            2 => Ok(Command::CancelAll {
                member: MemberId(self.u128()?),
            }),
            tag => Err(CodecError::Tag {
                what: "book command",
                tag,
            }),
        }
    }
    fn fee(&mut self) -> Result<Fee, CodecError> {
        let asset = match self.u8()? {
            0 => Asset::Base,
            1 => Asset::Quote,
            tag => return Err(CodecError::Tag { what: "asset", tag }),
        };
        Ok(Fee {
            asset,
            amount: self.u128()?,
        })
    }
    fn remaining(&mut self) -> Result<Remaining, CodecError> {
        match self.u8()? {
            0 => Ok(Remaining::Lots(Lots(self.u64()?))),
            1 => Ok(Remaining::Quote(self.u128()?)),
            tag => Err(CodecError::Tag {
                what: "remaining",
                tag,
            }),
        }
    }
    fn event(&mut self) -> Result<Event, CodecError> {
        Ok(match self.u8()? {
            0 => {
                let mut o = self.order(Seq(0))?;
                o.seq = Seq(self.u64()?);
                Event::OrderAccepted(o)
            }
            1 => Event::OrderRejected {
                id: OrderId(self.u64()?),
                member: MemberId(self.u128()?),
                reason: match self.u8()? {
                    0 => RejectReason::DuplicateOrder,
                    1 => RejectReason::ZeroSize,
                    2 => RejectReason::Overflow,
                    3 => RejectReason::PostOnlyWouldTake,
                    4 => RejectReason::FokUnfillable,
                    5 => RejectReason::NoLiquidity,
                    6 => RejectReason::DeadlinePassed,
                    7 => RejectReason::ZeroPrice,
                    tag => {
                        return Err(CodecError::Tag {
                            what: "reject",
                            tag,
                        });
                    }
                },
            },
            2 => Event::Trade(Trade {
                maker_order: OrderId(self.u64()?),
                maker_member: MemberId(self.u128()?),
                taker_order: OrderId(self.u64()?),
                taker_member: MemberId(self.u128()?),
                taker_side: self.side()?,
                price: Ticks(self.u64()?),
                size: Lots(self.u64()?),
                base: self.u128()?,
                quote: self.u128()?,
                maker_fee: self.fee()?,
                taker_fee: self.fee()?,
            }),
            3 => Event::OrderRested {
                id: OrderId(self.u64()?),
                member: MemberId(self.u128()?),
                side: self.side()?,
                price: Ticks(self.u64()?),
                remaining: Lots(self.u64()?),
            },
            4 => Event::OrderCancelled {
                id: OrderId(self.u64()?),
                member: MemberId(self.u128()?),
                side: self.side()?,
                remaining: self.remaining()?,
                reason: match self.u8()? {
                    0 => CancelReason::User,
                    1 => CancelReason::Expired,
                    2 => CancelReason::SelfTrade,
                    tag => {
                        return Err(CodecError::Tag {
                            what: "cancel",
                            tag,
                        });
                    }
                },
            },
            5 => Event::OrderDone {
                id: OrderId(self.u64()?),
                member: MemberId(self.u128()?),
                side: self.side()?,
            },
            6 => Event::CancelRejected {
                id: OrderId(self.u64()?),
                member: MemberId(self.u128()?),
            },
            tag => return Err(CodecError::Tag { what: "event", tag }),
        })
    }
}
