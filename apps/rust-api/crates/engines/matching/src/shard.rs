//! One matching shard as data (EXC-23, EXC-24, SPT-23..25): the command and event envelopes of the
//! shard streams, the snapshot of every book, and [`Shard`], the single-threaded reference the
//! threaded service must agree with byte for byte (EXC-22).

use std::collections::BTreeMap;

use crate::book::OrderBook;
use crate::command::Command;
use crate::command::NewOrder;
use crate::event::{Event, RejectReason};
use crate::matcher::Matcher;
use crate::spec::{SpecError, SymbolSpec};
use crate::types::{BookError, RestingOrder, Seq};

/// Longest symbol name, in bytes.
pub const SYMBOL_MAX_LEN: usize = 20;

/// A symbol name (`BTCUSDT`): 1..=20 of `A-Z` and `0-9`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Symbol(String);

/// Why a symbol name was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("symbol `{0}` must be 1..=20 of A-Z and 0-9")]
pub struct SymbolError(pub String);

impl Symbol {
    /// A checked symbol name.
    pub fn new(name: &str) -> Result<Self, SymbolError> {
        let ok = !name.is_empty()
            && name.len() <= SYMBOL_MAX_LEN
            && name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        if ok {
            Ok(Self(name.to_owned()))
        } else {
            Err(SymbolError(name.to_owned()))
        }
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Symbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One record of a shard's command stream `cmd.spot.<shard>` (SPT-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShardCommand {
    /// Opens the book of `symbol` with `spec`; symbols enter a shard only this way, so a replay
    /// rebuilds them (EXC-22).
    Open {
        /// Symbol to open.
        symbol: Symbol,
        /// Its matching parameters.
        spec: SymbolSpec,
    },
    /// A command of one book. A `Place` gets the record's stream sequence as its
    /// [`NewOrder::seq`](crate::NewOrder::seq); what the writer put there is ignored.
    Book {
        /// Symbol the command is for.
        symbol: Symbol,
        /// The command.
        command: Command,
    },
    /// A `Place` valid until `deadline_ms` (SPT-14): run as `Book { Place(order) }` when the log
    /// stored the record at or before it, else answered `OrderRejected { DeadlinePassed }` alone without
    /// reaching the book. The deadline and the record's log time are both in the log, so a replay
    /// decides the same.
    PlaceUntil {
        /// Symbol the order is for.
        symbol: Symbol,
        /// The order; its `seq` is the record's, as for `Book`.
        order: NewOrder,
        /// Last log time the order may be stored at, ms since the Unix epoch.
        deadline_ms: u64,
    },
}

impl ShardCommand {
    /// The symbol the command names.
    #[must_use]
    pub fn symbol(&self) -> &Symbol {
        match self {
            Self::Open { symbol, .. }
            | Self::Book { symbol, .. }
            | Self::PlaceUntil { symbol, .. } => symbol,
        }
    }

    /// What a book record stored at log time `at_ms` does: the command to run on its book, or the
    /// event that answers a `PlaceUntil` stored after its deadline in its place (SPT-14). `None`
    /// for `Open`.
    #[must_use]
    pub fn book_command(&self, at_ms: u64) -> Option<Result<Command, Event>> {
        match self {
            Self::Open { .. } => None,
            Self::Book { command, .. } => Some(Ok(*command)),
            Self::PlaceUntil {
                order, deadline_ms, ..
            } => Some(if at_ms > *deadline_ms {
                Err(Event::OrderRejected {
                    id: order.id,
                    member: order.member,
                    reason: RejectReason::DeadlinePassed,
                })
            } else {
                Ok(Command::Place(*order))
            }),
        }
    }
}

/// What one command record produced (SPT-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// `Open` added the book with this spec.
    Opened(SymbolSpec),
    /// `Open` named a symbol already open; nothing changed (its spec stays).
    AlreadyOpen,
    /// `Open` carried a spec [`SymbolSpec::validate`] refuses.
    InvalidSpec(SpecError),
    /// `Book` named a symbol not open on this shard.
    UnknownSymbol,
    /// The book's events (SPT-7), possibly none.
    Events(Vec<Event>),
    /// The record did not decode as a [`ShardCommand`].
    Malformed,
}

/// One record of the event stream `evt.spot.<shard>`: the outcome of the command record of the
/// same sequence (SPT-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventBatch {
    /// Sequence of the command, equal to this record's event stream sequence.
    pub seq: u64,
    /// Symbol of the command; `None` for a malformed record.
    pub symbol: Option<Symbol>,
    /// What happened.
    pub outcome: Outcome,
}

/// Outcome of `Open` on a shard where the symbol is `open` already or not.
#[must_use]
pub fn open_outcome(open: bool, spec: &SymbolSpec) -> Outcome {
    if open {
        return Outcome::AlreadyOpen;
    }
    match spec.validate() {
        Ok(()) => Outcome::Opened(*spec),
        Err(e) => Outcome::InvalidSpec(e),
    }
}

/// Runs one book command at stream sequence `seq`: a `Place` takes `seq` as its priority
/// sequence (SPT-4), then [`Matcher::execute`].
pub fn execute_at(matcher: &mut Matcher, seq: u64, command: &Command) -> Vec<Event> {
    let command = match *command {
        Command::Place(mut order) => {
            order.seq = Seq(seq);
            Command::Place(order)
        }
        other => other,
    };
    let mut out = Vec::new();
    matcher.execute(&command, &mut out);
    out
}

/// The state of one book in a snapshot: its spec and resting orders in [`OrderBook::orders`]
/// order (bids best first, then asks best first, each level oldest first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookState {
    /// The symbol.
    pub symbol: Symbol,
    /// Its matching parameters.
    pub spec: SymbolSpec,
    /// Resting orders.
    pub orders: Vec<RestingOrder>,
}

/// Why a snapshot could not be restored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RestoreError {
    /// A book's spec is invalid.
    #[error("snapshot: {symbol}: {source}")]
    Spec {
        /// The book.
        symbol: Symbol,
        /// Why.
        source: SpecError,
    },
    /// A resting order did not insert.
    #[error("snapshot: {symbol}: {source}")]
    Book {
        /// The book.
        symbol: Symbol,
        /// Why.
        source: BookError,
    },
    /// A symbol appears twice.
    #[error("snapshot: {0} appears twice")]
    DuplicateSymbol(Symbol),
}

impl BookState {
    /// The state of `matcher`'s book.
    #[must_use]
    pub fn of(symbol: Symbol, matcher: &Matcher) -> Self {
        Self {
            symbol,
            spec: *matcher.spec(),
            orders: matcher.book().orders().copied().collect(),
        }
    }

    /// Rebuilds the matcher: orders inserted in snapshot order keep their queue positions.
    pub fn restore(&self) -> Result<Matcher, RestoreError> {
        let mut book = OrderBook::new();
        for order in &self.orders {
            book.insert(*order).map_err(|source| RestoreError::Book {
                symbol: self.symbol.clone(),
                source,
            })?;
        }
        Matcher::with_book(self.spec, book).map_err(|source| RestoreError::Spec {
            symbol: self.symbol.clone(),
            source,
        })
    }
}

/// Full state of a shard after the command of sequence `last_seq` (EXC-24): books sorted by
/// symbol, so equal states encode to equal bytes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    /// Last command (and event) sequence the state includes; 0 = empty shard.
    pub last_seq: u64,
    /// Every open book, by symbol.
    pub books: Vec<BookState>,
}

/// A shard in one thread: the reference for replay checks (SPT-20) and the model the threaded
/// service follows (one book per thread, EXC-23).
#[derive(Debug, Default)]
pub struct Shard {
    books: BTreeMap<Symbol, Matcher>,
    last_seq: u64,
}

impl Shard {
    /// An empty shard at sequence 0.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A shard restored from `snapshot`.
    pub fn restore(snapshot: &Snapshot) -> Result<Self, RestoreError> {
        let mut books = BTreeMap::new();
        for state in &snapshot.books {
            let matcher = state.restore()?;
            if books.insert(state.symbol.clone(), matcher).is_some() {
                return Err(RestoreError::DuplicateSymbol(state.symbol.clone()));
            }
        }
        Ok(Self {
            books,
            last_seq: snapshot.last_seq,
        })
    }

    /// Last sequence applied.
    #[must_use]
    pub fn last_seq(&self) -> u64 {
        self.last_seq
    }

    /// The matcher of `symbol`, when open.
    #[must_use]
    pub fn book(&self, symbol: &Symbol) -> Option<&Matcher> {
        self.books.get(symbol)
    }

    /// Applies the command record of sequence `seq` the log stored at `at_ms` (`None` = it did not
    /// decode).
    pub fn apply(&mut self, seq: u64, at_ms: u64, command: Option<&ShardCommand>) -> EventBatch {
        self.last_seq = seq;
        let Some(command) = command else {
            return EventBatch {
                seq,
                symbol: None,
                outcome: Outcome::Malformed,
            };
        };
        let outcome = match command {
            ShardCommand::Open { symbol, spec } => {
                let outcome = open_outcome(self.books.contains_key(symbol), spec);
                if let Outcome::Opened(spec) = outcome {
                    // validated by open_outcome
                    if let Ok(m) = Matcher::new(spec) {
                        self.books.insert(symbol.clone(), m);
                    }
                }
                outcome
            }
            ShardCommand::Book { symbol, .. } | ShardCommand::PlaceUntil { symbol, .. } => {
                match (self.books.get_mut(symbol), command.book_command(at_ms)) {
                    (Some(m), Some(Ok(c))) => Outcome::Events(execute_at(m, seq, &c)),
                    (Some(_), Some(Err(reject))) => Outcome::Events(vec![reject]),
                    // `book_command` is `Some` for every book record
                    (None, _) | (Some(_), None) => Outcome::UnknownSymbol,
                }
            }
        };
        EventBatch {
            seq,
            symbol: Some(command.symbol().clone()),
            outcome,
        }
    }

    /// The shard's state now.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            last_seq: self.last_seq,
            books: self
                .books
                .iter()
                .map(|(s, m)| BookState::of(s.clone(), m))
                .collect(),
        }
    }
}
