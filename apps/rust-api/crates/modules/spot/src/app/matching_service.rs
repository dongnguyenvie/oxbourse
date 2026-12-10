//! The spot matching service (EXC-20, EXC-23, EXC-24, EXC-28, SPT-23..26): one shard reads its
//! command stream `cmd.spot.<shard>`, runs each book on its own thread and writes one record per
//! command to `evt.spot.<shard>`, snapshots every `SNAPSHOT_EVERY` records and at clean
//! shutdown, and restarts from the newest snapshot plus a replay of the commands after it.
//!
//! - [`ShardMap`]: `ENGINE_SHARDS`, which shard owns which symbol (EXC-23).
//! - [`run_shard`]: one shard until its stop signal; [`ShardSettings`] its knobs.
//! - [`SnapshotStore`]: where snapshots live ([`ObjectSnapshotStore`], [`MemorySnapshotStore`]).
//! - [`engine_busy`]: the gateway's `ENGINE_BUSY` test (EXC-28).
//! - [`ledger`]: the spot decoder of the ledger-writer and its service (SPT-27, LED-22).
//!
//! Perp symbols run the same service under engine name [`PERP_ENGINE`] (FUT-6).
//!
//! The books themselves are the pure `oxb_engine_matching` crate; this module is its IO.

pub use super::matching_ledger as ledger;
pub use super::matching_shard::{MatchingError, ShardReport, engine_busy, run_shard};

use std::collections::{BTreeMap, BTreeSet};

pub use super::matching_store::{
    MemorySnapshotStore, ObjectSnapshotStore, SnapshotStore, SnapshotStoreError,
};

use oxb_engine_matching::Symbol;

/// Engine name of spot in subjects and snapshot keys (`cmd.spot.0`).
pub const SPOT_ENGINE: &str = "spot";
/// Engine name of perps in subjects and snapshot keys (`cmd.perp.0`): perp symbols run on the same
/// matching engine in their own shards (FUT-6).
pub const PERP_ENGINE: &str = "perp";
/// Default `SNAPSHOT_EVERY` (EXC-24).
pub const DEFAULT_SNAPSHOT_EVERY: u64 = 10_000;
/// Default `ENGINE_MAX_INFLIGHT` (EXC-28).
pub const DEFAULT_MAX_INFLIGHT: usize = 1_024;
/// Commands queued to one book thread before the shard waits (bounded, EXC-28).
pub const BOOK_QUEUE: usize = 1_024;

/// The knobs of one shard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardSettings {
    /// Engine name in subjects and keys.
    pub engine: String,
    /// Shard number.
    pub shard: u32,
    /// `SNAPSHOT_EVERY`: a snapshot after each sequence that is a multiple of it.
    pub snapshot_every: u64,
    /// `ENGINE_MAX_INFLIGHT`: commands read but not yet published before reading stops.
    pub max_inflight: usize,
    /// Queue of each book thread.
    pub book_queue: usize,
}

impl ShardSettings {
    /// Spot shard `shard` with the defaults.
    pub fn spot(shard: u32) -> Self {
        Self {
            engine: SPOT_ENGINE.to_owned(),
            shard,
            snapshot_every: DEFAULT_SNAPSHOT_EVERY,
            max_inflight: DEFAULT_MAX_INFLIGHT,
            book_queue: BOOK_QUEUE,
        }
    }

    /// Perp shard `shard` with the defaults (FUT-6).
    pub fn perp(shard: u32) -> Self {
        Self {
            engine: PERP_ENGINE.to_owned(),
            ..Self::spot(shard)
        }
    }
}

/// Why `ENGINE_SHARDS` was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShardMapError {
    /// An entry is not `SYMBOL=shard`.
    #[error("ENGINE_SHARDS: `{0}` is not SYMBOL=shard")]
    Entry(String),
    /// A symbol is listed twice (one symbol is on one shard, EXC-23).
    #[error("ENGINE_SHARDS: {0} is listed twice")]
    Duplicate(String),
}

/// `ENGINE_SHARDS` (EXC-23): `BTCUSDT=0,ETHUSDT=0,SOLUSDT=1`; empty = no symbol.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShardMap {
    by_symbol: BTreeMap<Symbol, u32>,
}

impl ShardMap {
    /// Parses the variable; spaces around entries are ignored.
    pub fn parse(raw: &str) -> Result<Self, ShardMapError> {
        let mut by_symbol = BTreeMap::new();
        for entry in raw.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            let bad = || ShardMapError::Entry(entry.to_owned());
            let (name, shard) = entry.split_once('=').ok_or_else(bad)?;
            let symbol = Symbol::new(name.trim()).map_err(|_| bad())?;
            let shard = shard.trim().parse::<u32>().map_err(|_| bad())?;
            if by_symbol.insert(symbol, shard).is_some() {
                return Err(ShardMapError::Duplicate(name.trim().to_owned()));
            }
        }
        Ok(Self { by_symbol })
    }

    /// The map `oxb_kernel_config` read from `ENGINE_SHARDS` (it checked the entries).
    pub fn from_config(
        shards: &std::collections::BTreeMap<String, u32>,
    ) -> Result<Self, ShardMapError> {
        let mut by_symbol = BTreeMap::new();
        for (name, shard) in shards {
            let symbol = Symbol::new(name).map_err(|_| ShardMapError::Entry(name.clone()))?;
            by_symbol.insert(symbol, *shard);
        }
        Ok(Self { by_symbol })
    }

    /// The shard of `symbol`.
    pub fn shard_of(&self, symbol: &Symbol) -> Option<u32> {
        self.by_symbol.get(symbol).copied()
    }

    /// Every shard named, ascending.
    pub fn shards(&self) -> BTreeSet<u32> {
        self.by_symbol.values().copied().collect()
    }

    /// The symbols of `shard`, ascending.
    pub fn symbols(&self, shard: u32) -> impl Iterator<Item = &Symbol> {
        self.by_symbol
            .iter()
            .filter(move |(_, s)| **s == shard)
            .map(|(sym, _)| sym)
    }
}
