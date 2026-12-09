//! Where shard snapshots live (EXC-24, SPT-25): object storage keyed by the last sequence, with a
//! `latest` pointer written after the snapshot so a reader never sees a half-written one.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use oxb_infra_storage::{ObjectStore, StorageError};

/// A snapshot store failure.
#[derive(Debug, thiserror::Error)]
pub enum SnapshotStoreError {
    /// The storage backend failed.
    #[error("snapshot store: {0}")]
    Backend(String),
    /// The `latest` pointer does not hold a sequence.
    #[error("snapshot store: bad latest pointer at {0}")]
    Pointer(String),
}

/// Snapshots of the shards of one engine, by shard and last sequence.
#[async_trait]
pub trait SnapshotStore: Send + Sync {
    /// Stores the snapshot of `shard` taken after sequence `last_seq`, then makes it the newest.
    async fn put(
        &self,
        engine: &str,
        shard: u32,
        last_seq: u64,
        bytes: Vec<u8>,
    ) -> Result<(), SnapshotStoreError>;

    /// The newest snapshot of `shard` and its last sequence; `None` before the first one.
    async fn latest(
        &self,
        engine: &str,
        shard: u32,
    ) -> Result<Option<(u64, Vec<u8>)>, SnapshotStoreError>;
}

/// Snapshots of one shard, by last sequence.
type ShardSnapshots = BTreeMap<u64, Vec<u8>>;

/// Snapshots in memory: `single` mode without object storage, and tests.
#[derive(Debug, Default)]
pub struct MemorySnapshotStore {
    shards: Mutex<BTreeMap<(String, u32), ShardSnapshots>>,
}

impl MemorySnapshotStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl SnapshotStore for MemorySnapshotStore {
    async fn put(
        &self,
        engine: &str,
        shard: u32,
        last_seq: u64,
        bytes: Vec<u8>,
    ) -> Result<(), SnapshotStoreError> {
        let mut map = self.shards.lock().unwrap_or_else(PoisonError::into_inner);
        map.entry((engine.to_owned(), shard))
            .or_default()
            .insert(last_seq, bytes);
        Ok(())
    }

    async fn latest(
        &self,
        engine: &str,
        shard: u32,
    ) -> Result<Option<(u64, Vec<u8>)>, SnapshotStoreError> {
        let map = self.shards.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(map
            .get(&(engine.to_owned(), shard))
            .and_then(|s| s.last_key_value())
            .map(|(seq, b)| (*seq, b.clone())))
    }
}

/// Snapshots in object storage: `snapshots/<engine>/<shard>/<last_seq, 20 digits>.bin`, and
/// `snapshots/<engine>/<shard>/latest` holding the newest sequence in decimal.
pub struct ObjectSnapshotStore {
    store: Arc<dyn ObjectStore>,
}

impl std::fmt::Debug for ObjectSnapshotStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObjectSnapshotStore")
            .field("bucket", &self.store.bucket())
            .finish()
    }
}

impl ObjectSnapshotStore {
    /// Snapshots in `store`.
    pub fn new(store: Arc<dyn ObjectStore>) -> Self {
        Self { store }
    }

    fn dir(engine: &str, shard: u32) -> String {
        format!("snapshots/{engine}/{shard}")
    }
}

fn backend(e: StorageError) -> SnapshotStoreError {
    SnapshotStoreError::Backend(e.to_string())
}

#[async_trait]
impl SnapshotStore for ObjectSnapshotStore {
    async fn put(
        &self,
        engine: &str,
        shard: u32,
        last_seq: u64,
        bytes: Vec<u8>,
    ) -> Result<(), SnapshotStoreError> {
        let dir = Self::dir(engine, shard);
        self.store
            .put(
                &format!("{dir}/{last_seq:020}.bin"),
                bytes,
                "application/octet-stream",
            )
            .await
            .map_err(backend)?;
        self.store
            .put(
                &format!("{dir}/latest"),
                last_seq.to_string().into_bytes(),
                "text/plain",
            )
            .await
            .map_err(backend)
    }

    async fn latest(
        &self,
        engine: &str,
        shard: u32,
    ) -> Result<Option<(u64, Vec<u8>)>, SnapshotStoreError> {
        let dir = Self::dir(engine, shard);
        let pointer = format!("{dir}/latest");
        let raw = match self.store.get(&pointer).await {
            Ok(raw) => raw,
            Err(StorageError::NotFound) => return Ok(None),
            Err(e) => return Err(backend(e)),
        };
        let seq = std::str::from_utf8(&raw)
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .ok_or(SnapshotStoreError::Pointer(pointer))?;
        let bytes = self
            .store
            .get(&format!("{dir}/{seq:020}.bin"))
            .await
            .map_err(backend)?;
        Ok(Some((seq, bytes)))
    }
}
