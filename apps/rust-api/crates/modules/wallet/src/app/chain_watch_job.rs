//! The chain watcher (WAL-11, WAL-12, WAL-13): job `wallet.chain-watch`. One tick, in one
//! transaction that holds the chain's cursor row:
//!
//! 1. **Reorg check** (WAL-12): the newest stored block is compared with the node's block at that
//!    height; on a mismatch the window is walked down to the fork point, deposits above it that
//!    were not credited become `dropped`, credited ones are flagged (`reorged_at`) and raise
//!    `wallet.depositReorged` (an admin alert; the balance stays until a staff adjustment), and the
//!    cursor goes back to the fork point.
//! 2. **Scan**: up to `CHAIN_WATCH_BATCH_BLOCKS` blocks from the cursor: headers (with their
//!    native transfers when a native network takes deposits), ERC-20 `Transfer` logs of each token
//!    that takes deposits, kept only when their block hash is the header's. A transfer to a
//!    member's deposit address (looked up by `lower(address)`) is recorded once by its key (the
//!    log's position in its transaction, never the block-wide log index), `seen` or
//!    `below_minimum` (WAL-13); a native transfer only when its transaction succeeded. A transfer
//!    the exchange sent (from the hot wallet or a deposit address, or a stored sweep or gas
//!    top-up transaction, WAL-33) is not a deposit and is skipped.
//! 3. **Credit**: each `seen` deposit with its network's confirmations is credited to the member's
//!    real `funding` wallet in one ledger `deposit` entry (from `hot_wallet:<asset>`, LED-1),
//!    idempotent on `deposit:<key>` (LED-20), and becomes `credited`.

use std::collections::{BTreeMap, HashMap, HashSet};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_queue::{JobError, JobResult};
use oxb_infra_signer::KeyRef;
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::{Conn, DbError, Tx};
use oxb_kernel_money::Amount;
use oxb_mod_wallet_port::DepositReorged;
use uuid::Uuid;

use super::UseCases;
use crate::domain::{
    ChainBlock, ChainTransfer, Deposit, WatchNetwork, deposit_key, exchange_sent, initial_status,
    is_confirmed, ledger_amount, scan_range, set_tx_positions, window_floor,
};

/// The node the watcher reads (WAL-1, WAL-11), adapted in `infra` over `oxb_infra_chain`.
/// Addresses and hashes are lowercase `0x` hex.
#[async_trait]
pub trait ChainReader: Send + Sync {
    /// The verified chain id (WAL-1), connecting on first use; `None` when no node is configured
    /// (`CHAIN_RPC_URL` unset: the watcher is off).
    async fn chain_id(&self) -> Result<Option<u64>, AppError>;
    /// Height of the chain head.
    async fn head(&self) -> Result<u64, AppError>;
    /// Header of block `number`, with its native-coin value transfers when `transfers`; `None`
    /// when the node does not have it yet.
    async fn block(
        &self,
        number: u64,
        transfers: bool,
    ) -> Result<Option<(ChainBlock, Vec<ChainTransfer>)>, AppError>;
    /// ERC-20 `Transfer` logs of `token` in blocks `from..=to`.
    async fn token_transfers(
        &self,
        token: &str,
        from: u64,
        to: u64,
    ) -> Result<Vec<ChainTransfer>, AppError>;
    /// Whether the transaction succeeded (a reverted one moved no coin); `false` without a receipt.
    async fn succeeded(&self, tx_hash: &str) -> Result<bool, AppError>;
}

/// The watcher's tables (`wallet_deposits`, `wallet_chain_cursors`, `wallet_chain_blocks`) and
/// the registry and deposit addresses it reads. `conn` is the tick's transaction.
#[async_trait]
pub trait ChainWatchStore: Send + Sync {
    /// Creates the chain's cursor at `start` when it has none.
    async fn ensure_cursor(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        start: u64,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Locks the chain's cursor (`FOR UPDATE SKIP LOCKED`) and returns the next block; `None`
    /// when another tick holds it.
    async fn lock_cursor(&self, conn: Conn<'_>, chain_id: i64) -> Result<Option<u64>, DbError>;
    /// Moves the cursor.
    async fn set_cursor(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        next: u64,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// The stored window, newest first.
    async fn window(&self, conn: Conn<'_>, chain_id: i64) -> Result<Vec<ChainBlock>, DbError>;
    /// Stores scanned blocks (replacing a stored height) and drops those below `floor`.
    async fn put_blocks(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        blocks: &[ChainBlock],
        floor: u64,
    ) -> Result<(), DbError>;
    /// Removes the stored blocks above `number` (they left the canonical chain).
    async fn delete_blocks_above(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        number: u64,
    ) -> Result<(), DbError>;
    /// The members owning these deposit addresses, by lowercase address (WAL-10).
    async fn owners(
        &self,
        conn: Conn<'_>,
        addresses: &[String],
    ) -> Result<HashMap<String, Uuid>, DbError>;
    /// The hashes among `tx_hashes` of transactions the exchange stored (sweeps and gas top-ups,
    /// `wallet_sweeps`, WAL-33).
    async fn exchange_txs(
        &self,
        conn: Conn<'_>,
        tx_hashes: &[String],
    ) -> Result<HashSet<String>, DbError>;
    /// Records a deposit; a key already recorded is left as it is unless it was `dropped`, which
    /// takes the new block, amount and status (the transfer came back in another block).
    async fn record_deposit(&self, conn: Conn<'_>, d: &Deposit) -> Result<(), DbError>;
    /// Marks the not-credited deposits above `number` `dropped` (WAL-12); returns how many.
    async fn drop_deposits_above(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        number: u64,
        now: DateTime<Utc>,
    ) -> Result<u64, DbError>;
    /// Flags the credited deposits above `number` not flagged yet (`reorged_at`) and returns them.
    async fn flag_reorged_above(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        number: u64,
        now: DateTime<Utc>,
    ) -> Result<Vec<Deposit>, DbError>;
    /// The `seen` deposits of the chain up to block `max_block`, oldest first.
    async fn seen_deposits(
        &self,
        conn: Conn<'_>,
        chain_id: i64,
        max_block: u64,
    ) -> Result<Vec<Deposit>, DbError>;
    /// Marks a deposit `credited` with its ledger entry.
    async fn mark_credited(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        entry_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// When the member's latest credited deposit of the asset was credited (WAL-26).
    async fn last_credited_at(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        asset_id: Uuid,
    ) -> Result<Option<DateTime<Utc>>, DbError>;
}

/// A credit to post for a confirmed deposit (WAL-11), through [`super::Funds`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositCredit {
    pub member_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub amount: Amount,
    /// `deposit:<deposit key>` (LED-20).
    pub idempotency_key: String,
    /// The deposit id.
    pub reference: String,
}

/// What one tick did, for the log.
#[derive(Debug, Default)]
struct Tick {
    scanned: u64,
    recorded: usize,
    credited: usize,
    dropped: u64,
    reorged: usize,
}

fn retry(e: &impl std::fmt::Display) -> JobError {
    JobError::retry(e.to_string())
}

impl UseCases {
    /// The run of `wallet.chain-watch`. Idempotent: deposits are keyed by transfer and credits by
    /// deposit, and a tick that fails rolls back whole (ENG-588).
    pub async fn run_chain_watch(&self) -> JobResult {
        let Some(chain_id) = self.chain.chain_id().await.map_err(|e| retry(&e))? else {
            return Ok(());
        };
        let chain = i64::try_from(chain_id).map_err(|e| JobError::permanent(e.to_string()))?;
        match self.watch(chain_id, chain).await {
            Ok(Some(t)) => {
                tracing::info!(
                    chain_id,
                    scanned = t.scanned,
                    recorded = t.recorded,
                    credited = t.credited,
                    dropped = t.dropped,
                    reorged = t.reorged,
                    "wallet: chain watch ok"
                );
                Ok(())
            }
            Ok(None) => Ok(()),
            Err(e) => {
                tracing::warn!(chain_id, error = %e, "wallet: chain watch failed");
                Err(retry(&e))
            }
        }
    }

    /// One tick; `None` when another tick holds the cursor.
    async fn watch(&self, chain_id: u64, chain: i64) -> Result<Option<Tick>, AppError> {
        let head = self.chain.head().await?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        self.watch_store
            .ensure_cursor(
                tx.conn(),
                chain,
                self.watch.start_block.unwrap_or(head),
                now,
            )
            .await?;
        let Some(mut cursor) = self.watch_store.lock_cursor(tx.conn(), chain).await? else {
            return Ok(None);
        };
        let mut tick = Tick::default();
        let mut window = self.watch_store.window(tx.conn(), chain).await?;
        if let Some(fork) = self.fork_point(&window).await? {
            self.unwind(&mut tx, chain, fork, now, &mut tick).await?;
            window.retain(|b| b.number <= fork);
            cursor = cursor.min(fork + 1);
        }
        let networks = self.registry().await?.watch_networks(chain)?;
        if let Some((from, to)) = scan_range(cursor, head, self.watch.batch_blocks) {
            let (scanned, recorded) = self
                .scan(
                    &mut tx,
                    chain_id,
                    &networks,
                    window.first(),
                    (from, to),
                    now,
                )
                .await?;
            tick.recorded = recorded;
            if let Some(last) = scanned.last().map(|b| b.number) {
                tick.scanned = last - from + 1;
                self.watch_store
                    .put_blocks(tx.conn(), chain, &scanned, window_floor(last))
                    .await?;
                cursor = last + 1;
            }
        }
        self.watch_store
            .set_cursor(tx.conn(), chain, cursor, now)
            .await?;
        tick.credited = self.credit(&mut tx, chain, head, &networks, now).await?;
        tx.commit().await?;
        Ok(Some(tick))
    }

    /// The highest stored block still canonical when the newest stored one is not (WAL-12);
    /// `None` when the newest is canonical (so is every block below it). A reorg deeper than the
    /// window forks below its lowest block.
    async fn fork_point(&self, window: &[ChainBlock]) -> Result<Option<u64>, AppError> {
        let Some(top) = window.first() else {
            return Ok(None);
        };
        if self.canonical(top).await? {
            return Ok(None);
        }
        for b in &window[1..] {
            if self.canonical(b).await? {
                return Ok(Some(b.number));
            }
        }
        let lowest = window.last().map_or(top.number, |b| b.number);
        tracing::error!(
            alert = "wallet_deep_reorg",
            lowest,
            "chain reorg deeper than the window: rescanning from its lowest block"
        );
        Ok(Some(lowest.saturating_sub(1)))
    }

    async fn canonical(&self, stored: &ChainBlock) -> Result<bool, AppError> {
        Ok(self
            .chain
            .block(stored.number, false)
            .await?
            .is_some_and(|(b, _)| b.hash == stored.hash))
    }

    /// Unwinds the blocks above `fork` (WAL-12).
    async fn unwind(
        &self,
        tx: &mut Tx<'_>,
        chain: i64,
        fork: u64,
        now: DateTime<Utc>,
        tick: &mut Tick,
    ) -> Result<(), AppError> {
        tick.dropped = self
            .watch_store
            .drop_deposits_above(tx.conn(), chain, fork, now)
            .await?;
        let reorged = self
            .watch_store
            .flag_reorged_above(tx.conn(), chain, fork, now)
            .await?;
        for d in &reorged {
            tracing::error!(
                alert = "wallet_deposit_reorged",
                deposit_id = %d.id,
                member_id = %d.user_id,
                block = d.block_number,
                "a credited deposit left the canonical chain: staff adjustment needed"
            );
            self.publish_deposit_reorged(
                tx,
                &DepositReorged {
                    deposit_id: d.id,
                    user_id: d.user_id,
                },
            )
            .await?;
        }
        tick.reorged = reorged.len();
        self.watch_store
            .delete_blocks_above(tx.conn(), chain, fork)
            .await?;
        tracing::warn!(chain_id = chain, fork, "wallet: chain reorg");
        Ok(())
    }

    /// Scans blocks `from..=to` after the newest stored block `prev`: returns the blocks scanned
    /// in order (stopping where the node lacks a block or the chain no longer links to `prev`,
    /// which the next tick's reorg check unwinds) and how many deposits it recorded.
    #[allow(
        clippy::too_many_arguments,
        reason = "the transaction, the chain and the range of one scan"
    )]
    async fn scan(
        &self,
        tx: &mut Tx<'_>,
        chain_id: u64,
        networks: &[WatchNetwork],
        prev: Option<&ChainBlock>,
        (from, to): (u64, u64),
        now: DateTime<Utc>,
    ) -> Result<(Vec<ChainBlock>, usize), AppError> {
        let watched: Vec<&WatchNetwork> = networks.iter().filter(|n| n.watched).collect();
        let native = watched.iter().find(|n| n.token.is_none()).copied();
        let mut blocks: Vec<ChainBlock> = Vec::new();
        let mut transfers: Vec<ChainTransfer> = Vec::new();
        let mut parent = prev
            .filter(|p| p.number + 1 == from)
            .map(|p| p.hash.clone());
        for number in from..=to {
            let Some((block, natives)) = self.chain.block(number, native.is_some()).await? else {
                break;
            };
            if parent.as_ref().is_some_and(|h| *h != block.parent_hash) {
                break;
            }
            parent = Some(block.hash.clone());
            transfers.extend(natives);
            blocks.push(block);
        }
        let Some(last) = blocks.last().map(|b| b.number) else {
            return Ok((blocks, 0));
        };
        for n in watched.iter().filter(|n| n.token.is_some()) {
            if let Some(token) = &n.token {
                // WAL-11: the key numbers a log within its transaction, not the block.
                let mut logs = self.chain.token_transfers(token, from, last).await?;
                set_tx_positions(&mut logs);
                transfers.extend(logs);
            }
        }
        // A log from a block the headers do not have: the chain moved while scanning. Keep the
        // blocks below it; the rest is scanned again next tick.
        let hashes: BTreeMap<u64, &str> =
            blocks.iter().map(|b| (b.number, b.hash.as_str())).collect();
        let stale = transfers
            .iter()
            .filter(|t| hashes.get(&t.block_number) != Some(&t.block_hash.as_str()))
            .map(|t| t.block_number)
            .min();
        if let Some(stale) = stale {
            blocks.retain(|b| b.number < stale);
            transfers.retain(|t| t.block_number < stale);
        }

        // Senders are looked up with recipients: a deposit address sending is a sweep (WAL-33).
        let addresses: Vec<String> = transfers
            .iter()
            .flat_map(|t| [t.to.clone(), t.from.clone()])
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let owners = if addresses.is_empty() {
            HashMap::new()
        } else {
            self.watch_store.owners(tx.conn(), &addresses).await?
        };
        transfers.retain(|t| owners.contains_key(&t.to));
        if transfers.is_empty() {
            return Ok((blocks, 0));
        }
        let hot = self
            .signer
            .address(KeyRef::Hot)
            .await
            .map_err(|e| AppError::internal(format!("hot wallet address: {e}")))?
            .to_hex();
        let hashes: Vec<String> = transfers
            .iter()
            .map(|t| t.tx_hash.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let ours = self.watch_store.exchange_txs(tx.conn(), &hashes).await?;
        let mut recorded = 0;
        for t in &transfers {
            let Some(&user_id) = owners.get(&t.to) else {
                continue;
            };
            // WAL-11: what the exchange sent itself (a gas top-up, a sweep) is not a deposit.
            if exchange_sent(t, &hot, |a| owners.contains_key(a), |h| ours.contains(h)) {
                tracing::debug!(tx_hash = %t.tx_hash, "sent by the exchange: not a deposit");
                continue;
            }
            let Some(net) = watched.iter().find(|n| n.token == t.token) else {
                continue;
            };
            if t.token.is_none() && !self.chain.succeeded(&t.tx_hash).await? {
                continue;
            }
            let Some(deposit) = new_deposit(chain_id, t, net, user_id, now) else {
                tracing::error!(tx_hash = %t.tx_hash, "deposit amount out of range: not recorded");
                continue;
            };
            self.watch_store.record_deposit(tx.conn(), &deposit).await?;
            recorded += 1;
        }
        Ok((blocks, recorded))
    }

    /// Credits each `seen` deposit with its confirmations at `head` (WAL-11); returns how many.
    async fn credit(
        &self,
        tx: &mut Tx<'_>,
        chain: i64,
        head: u64,
        networks: &[WatchNetwork],
        now: DateTime<Utc>,
    ) -> Result<usize, AppError> {
        let pending = self
            .watch_store
            .seen_deposits(tx.conn(), chain, head)
            .await?;
        let mut credited = 0;
        for d in pending {
            let Some(net) = networks
                .iter()
                .find(|n| n.asset_id == d.asset_id && n.token == d.token_address)
            else {
                continue;
            };
            if !is_confirmed(d.block_number, head, net.confirmations) {
                continue;
            }
            let entry_id = self
                .funds
                .credit_deposit(
                    tx,
                    &DepositCredit {
                        member_id: d.user_id,
                        asset_id: d.asset_id,
                        asset_code: net.asset_code.clone(),
                        amount: d.amount,
                        idempotency_key: format!("deposit:{}", d.idempotency_key),
                        reference: d.id.to_string(),
                    },
                )
                .await?;
            self.watch_store
                .mark_credited(tx.conn(), d.id, entry_id, now)
                .await?;
            credited += 1;
        }
        Ok(credited)
    }

    /// Whether the member has a credited deposit of the asset not traded since (the
    /// `UNTRADED_DEPOSIT` risk flag, WAL-26).
    pub(crate) async fn untraded_deposit(
        &self,
        member: Uuid,
        asset_id: Uuid,
    ) -> Result<bool, AppError> {
        let Some(at) = self
            .watch_store
            .last_credited_at(self.db.conn(), member, asset_id)
            .await?
        else {
            return Ok(false);
        };
        Ok(!self.trades.traded_since(member, asset_id, at).await?)
    }
}

/// The deposit a transfer to a member's address records (WAL-11, WAL-13); `None` when the amount
/// does not fit the ledger.
fn new_deposit(
    chain_id: u64,
    t: &ChainTransfer,
    net: &WatchNetwork,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Option<Deposit> {
    let amount = ledger_amount(t.value, net.scale, net.decimals)?;
    Some(Deposit {
        id: ids::new(),
        idempotency_key: deposit_key(chain_id, &t.tx_hash, t.token.as_deref().zip(t.position)),
        user_id,
        asset_id: net.asset_id,
        chain_id: i64::try_from(chain_id).ok()?,
        token_address: t.token.clone(),
        from_address: t.from.clone(),
        to_address: t.to.clone(),
        tx_hash: t.tx_hash.clone(),
        log_index: t.log_index,
        block_number: t.block_number,
        block_hash: t.block_hash.clone(),
        chain_amount: t.value,
        amount,
        status: initial_status(amount, net.min_deposit),
        ledger_entry_id: None,
        seen_at: now,
    })
}

// Integration on Anvil: `crates/app/tests/wallet_anvil.rs` (a deposit is seen, credited once after
// its confirmations, dropped on a reorg before crediting, flagged and alerted after).
