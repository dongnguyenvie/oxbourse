//! The mirroring engine (CPY-20..CPY-28): lead fills become copier orders, each copier on its own.
//!
//! - **Fan-out** ([`MirrorEngine::fan_out`]): per lead portfolio, under that portfolio's lock (one
//!   process at a time, CPY-25), the fills of the portfolio's futures account after its per-shard
//!   cursors are read in stream order; each moves the lead position the stream built (CPY-26) and
//!   writes one `pending` copy per active wallet with the wallet's controls at that sequence, in the
//!   transaction that moves the cursor. A crash loses nothing and a replay doubles nothing.
//! - **Copiers** ([`MirrorEngine::work_chunk`]): a woken wallet is queued once (CPY-23) and worked
//!   in a batch of up to [`BATCH`] wallets, a wallet in one batch at a time so its copies go in
//!   fill order. One transaction takes the oldest pending copy of each wallet of the batch: sizing
//!   ([`crate::domain::mirror`]), the margin moved from the wallet's funds after checking they hold
//!   it (a ledger system account may go below zero, a copy wallet must not); then the batch's
//!   reduce-only and opening IOC orders go through the normal futures order path at once, keyed
//!   `copy:<leadFillKey>:<r|o>` (CPY-22), and their outcomes are written in one statement: two
//!   commits per batch instead of two per copier (CPY-24). A batch whose transaction fails splits
//!   in halves, worked at once, down to the one wallet that fails, which leaves the batch and is
//!   worked alone ([`MirrorEngine::work`]): a refusal or an error is recorded on that copy and
//!   never reaches another copier or the lead.
//! - **Housekeeping** ([`MirrorEngine::housekeep`]): the max loss stop (CPY-13), and wallets that
//!   wait for their last position to close (`unfollowing`, `detached`, CPY-18) close through
//!   `unfollowLeadTrader`.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use oxb_kernel_platform::BackgroundTask;
use rust_decimal::Decimal;
use tokio::sync::{Notify, Semaphore};
use tokio::task::JoinSet;
use uuid::Uuid;

use super::{UnfollowLeadTraderInput, UseCases};
use crate::domain::copy_wallet::{CopyMode, WalletStatus};
use crate::domain::mirror::{self, Copier, LeadFill, MarketRules, Plan, Side, Skip};
use crate::infra::mirrors::{self, CursorRow, FanOut, MirrorRow, Outcome, Settle, WalletState};

/// How often the fan-out reads new lead fills (CPY-24).
const POLL: Duration = Duration::from_millis(50);
/// How often the max loss stop and the closing wallets are checked.
const HOUSEKEEPING: Duration = Duration::from_secs(2);
/// Lead fills read per portfolio and pass.
const FILL_BATCH: i64 = 200;
/// Wallets worked by one recovery or housekeeping pass.
const PASS_LIMIT: i64 = 1_000;
/// Wallets worked by one batch transaction (CPY-24): 1 000 copiers are 20 batches, 40 commits.
pub const BATCH: usize = 50;
/// Batches worked at once, at most; bounded further by half the pool.
pub const MAX_BATCHES: usize = 16;
/// Portfolios fanned out at once by a pass, at most; bounded further by a quarter of the pool, so
/// the fan-out never takes the connections the copiers and the API need (CPY-25).
pub const MAX_FAN_OUTS: usize = 8;
/// The after-copy work (sweep, max loss stop) of a batch run at once.
const AFTER_COPY_CONCURRENCY: usize = 8;
/// Tries of a copy that fails with a server error before it is recorded `failed`.
const MAX_ATTEMPTS: i32 = 5;

/// Where a lead fill comes from (CPY-26).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillSource {
    /// A fill of the perp event stream (EXC-21), read after the per-shard cursor.
    Stream {
        shard: i32,
        seq: i64,
        event_index: i32,
    },
    /// An ADL reduction (RSK-52): no engine event, so outside the cursors; applied once per
    /// `adl_key` (`copy_mirror_adl_fills`).
    Adl { adl_key: String },
}

/// Where a portfolio's fan-out stands on one perp shard: the last `(seq, event index)` it read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamCursor {
    pub shard: i32,
    pub last_seq: i64,
    pub last_event_index: i32,
}

impl From<&CursorRow> for StreamCursor {
    fn from(c: &CursorRow) -> Self {
        Self {
            shard: c.shard,
            last_seq: c.last_seq,
            last_event_index: c.last_event_index,
        }
    }
}

/// One fill of a lead portfolio's futures account: from the perp event stream (EXC-21), or an
/// ADL reduction (RSK-52).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VenueFill {
    pub source: FillSource,
    /// True for the maker side of the fill.
    pub maker: bool,
    pub symbol: String,
    /// The lead's side.
    pub side: Side,
    pub quantity: Decimal,
    pub price: Decimal,
    /// When the fill was made.
    pub at: chrono::DateTime<chrono::Utc>,
}

impl VenueFill {
    /// The lead fill id of CPY-22: `perp:<shard>:<seq>:<eventIndex>:<m|t>` for a stream fill,
    /// `adl:<adlKey>` for an ADL reduction (CPY-27).
    pub fn key(&self) -> String {
        match &self.source {
            FillSource::Stream {
                shard,
                seq,
                event_index,
            } => format!(
                "perp:{shard}:{seq}:{event_index}:{}",
                if self.maker { 'm' } else { 't' }
            ),
            FillSource::Adl { adl_key } => format!("adl:{adl_key}"),
        }
    }
}

/// One risk-limit bracket of a perp symbol (RSK-50): positions of notional up to `cap` (settle
/// minor units; `None` above the last cap) trade at `max_leverage` at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tier {
    pub cap: Option<i128>,
    pub max_leverage: u32,
}

/// A perp symbol as the sizing sees it, with its settle asset and its brackets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VenueMarket {
    /// `rules.max_leverage` is the first bracket's: the cap of the smallest position.
    pub rules: MarketRules,
    pub settle_asset_id: Uuid,
    /// The brackets, bracket 1 first (RSK-50); empty: `rules.max_leverage` at any notional.
    pub tiers: Vec<Tier>,
}

impl VenueMarket {
    /// The max leverage of the bracket a position of `notional` (settle minor units) falls in:
    /// the first whose cap is at least `notional`, as the risk engine picks it (RSK-50).
    pub fn tier_leverage(&self, notional: i128) -> u32 {
        self.tiers
            .iter()
            .find(|t| t.cap.is_none_or(|cap| notional <= cap))
            .map_or(self.rules.max_leverage, |t| t.max_leverage)
    }
}

/// A mirrored order: an IOC limit at the slippage cap on the copy wallet's futures account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyOrder {
    /// The copy wallet: its futures account is keyed by the wallet id.
    pub wallet: Uuid,
    pub symbol: String,
    pub side: Side,
    pub quantity: Decimal,
    pub limit_price: Decimal,
    pub reduce_only: bool,
    pub take_profit_price: Option<Decimal>,
    pub stop_loss_price: Option<Decimal>,
    /// The futures idempotency key (XAP-2, CPY-22).
    pub key: String,
}

/// What sizing a copy reads of its wallet (CPY-21): money in minor units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WalletMoney {
    /// The balance of the wallet's funds account `copy:<walletId>`.
    pub funds: i128,
    /// The futures balance (available plus locked) of the wallet's account.
    pub balance: i128,
    /// The futures `available` (free collateral) of the wallet's account.
    pub free: i128,
    /// The net position on the copy's symbol, signed (zero without a symbol).
    pub position: Decimal,
}

/// A wallet whose money a batch reads: its settle asset and the symbol of its copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoneyQuery<'a> {
    pub wallet: Uuid,
    pub asset: Uuid,
    pub symbol: Option<&'a str>,
}

/// A margin move of a copy: `amount` from `copy:<walletId>` to the wallet's futures `available`,
/// keyed `key`, `copy-margin:<walletId>:<leadFillKey>:<amount>` (CPY-28, LED-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Funding {
    pub wallet: Uuid,
    pub asset: Uuid,
    pub amount: i128,
    pub key: String,
}

/// The sweep after a copy: once the wallet's futures account holds no position and no open
/// order, its `available` returns to `copy:<walletId>`, keyed `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sweep {
    pub wallet: Uuid,
    pub asset: Uuid,
    pub key: String,
}

/// What the order path answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyPlaced {
    pub order_id: i64,
    /// False when the engine did not answer in time: the order is placed, its fill unknown.
    pub answered: bool,
    /// The futures order status (`filled`, `expired`, `rejected`, ...).
    pub status: String,
    pub executed: Decimal,
}

/// The futures side of the mirroring engine (ENG-583): the lead's fills, the symbols, the futures
/// accounts of lead portfolios and copy wallets, and the order path. `oxb_app` implements it over
/// the futures module and the ledger. A lead portfolio trades from its own futures account keyed
/// by the portfolio id (CPY-2), a copy wallet from one keyed by the wallet id; the wallet's funds
/// not yet in a position sit on the ledger system account `copy:<walletId>` (CPY-16).
#[async_trait]
pub trait MirrorVenue: Send + Sync {
    /// The fills of `account` after `cursors` (per shard; a shard with no cursor from its start),
    /// in stream order per shard, at most `limit`.
    async fn lead_fills(
        &self,
        account: Uuid,
        cursors: &[StreamCursor],
        limit: i64,
    ) -> Result<Vec<VenueFill>, AppError>;

    /// The ADL reductions of `account` (RSK-52) after `after` (`(at, adl_key)` of the last one
    /// read; from the first without one), oldest first, at most `limit`; a [`FillSource::Adl`]
    /// each. The engine leaves out the ones it applied (`copy_mirror_adl_fills`).
    async fn lead_adl_fills(
        &self,
        account: Uuid,
        after: Option<(chrono::DateTime<chrono::Utc>, String)>,
        limit: i64,
    ) -> Result<Vec<VenueFill>, AppError>;

    /// The symbol's filters and brackets, `None` for an unknown symbol.
    async fn market(&self, symbol: &str) -> Result<Option<VenueMarket>, AppError>;

    /// The leverage of `account` on `symbol`, `None` before it traded it.
    async fn leverage(&self, account: Uuid, symbol: &str) -> Result<Option<u32>, AppError>;

    /// The futures balance (available plus locked) of `account`, minor units.
    async fn balance(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError>;

    /// The futures `available` of `account` (free collateral), minor units.
    async fn free(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError>;

    /// The unrealized PnL of every position of `account` at the marks, minor units.
    async fn unrealized(&self, account: Uuid) -> Result<i128, AppError>;

    /// The money and position of each wallet of `wallets`, in order, read on the batch's
    /// transaction in a few statements whatever their number (CPY-24).
    async fn money(
        &self,
        tx: &mut Tx<'_>,
        wallets: &[MoneyQuery<'_>],
    ) -> Result<Vec<WalletMoney>, AppError>;

    /// Moves each margin of `moves` on the batch's transaction (CPY-21, CPY-24). The caller
    /// checked each wallet's funds first ([`MirrorVenue::money`]).
    async fn fund(&self, tx: &mut Tx<'_>, moves: &[Funding]) -> Result<(), AppError>;

    /// The wallets of `wallets` whose futures account holds no position and no live order, read
    /// on `tx`.
    async fn flat(&self, tx: &mut Tx<'_>, wallets: &[Uuid]) -> Result<Vec<Uuid>, AppError>;

    /// Moves each of `moves` back on `tx`: `amount` from the wallet's futures `available` to its
    /// funds account `copy:<walletId>`, keyed `key` (LED-20).
    async fn unfund(&self, tx: &mut Tx<'_>, moves: &[Funding]) -> Result<(), AppError>;

    /// Sets the leverage of the wallet's futures account on `symbol` (RSK-10).
    async fn set_leverage(
        &self,
        wallet: Uuid,
        symbol: &str,
        leverage: u32,
        key: &str,
    ) -> Result<(), AppError>;

    /// Places `order` through the futures order path (FUT-3..5, XAP-2).
    async fn place(&self, order: &CopyOrder) -> Result<CopyPlaced, AppError>;
}

/// The lock of a portfolio's fan-out.
fn portfolio_lock(portfolio: Uuid) -> i64 {
    const SALT: i64 = 0x0C07_3A11_C0DE_5EED;
    let b = portfolio.as_bytes();
    i64::from_be_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]) ^ SALT
}

fn dec(s: &str) -> Result<Decimal, AppError> {
    s.parse::<Decimal>().map_err(AppError::internal)
}

fn text(d: Decimal) -> String {
    d.normalize().to_string()
}

fn described(e: &AppError) -> String {
    format!("{}: {}", e.code(), e.message())
}

/// Told the wallets of each copy recorded, as soon as it is.
pub type Worked<'a> = &'a (dyn Fn(&[Uuid]) + Send + Sync);

/// A batch's work: the wallets worked in a batch, and the ones worked alone.
type BatchFuture<'a> = Pin<Box<dyn Future<Output = (Vec<Uuid>, Vec<Uuid>)> + Send + 'a>>;

/// The mirroring engine of one process.
pub struct MirrorEngine {
    db: Db,
    clock: Arc<dyn Clock>,
    cases: Arc<UseCases>,
    venue: Arc<dyn MirrorVenue>,
    /// `COPY_MAX_SLIPPAGE_BPS` of the config: the cap of a portfolio that sets none (CPY-74).
    default_slippage_bps: u32,
    /// The woken wallets waiting for a batch, and the ones in a batch.
    wakes: Mutex<Wakes>,
    /// Signals the dispatcher that `wakes.ready` holds wallets.
    woken: Notify,
    /// The batches worked at once.
    batches: Arc<Semaphore>,
    /// The portfolios a fan-out pass works at once.
    fan_outs: usize,
    /// The last wallet each housekeeping pass of a status worked: the next pass goes on after
    /// it, so every wallet is reached however many there are (CPY-28).
    pages: Mutex<HashMap<&'static str, Uuid>>,
}

/// The wake set of the copiers (CPY-23): a wallet is queued at most once, so its queue is bounded
/// and the fan-out never waits on a copier.
#[derive(Default)]
struct Wakes {
    /// Woken wallets in wake order, each once.
    ready: Vec<Uuid>,
    queued: HashSet<Uuid>,
    /// Wallets in a batch now.
    running: HashSet<Uuid>,
    /// Wallets woken while in a batch: queued again when it ends.
    again: HashSet<Uuid>,
}

impl MirrorEngine {
    /// The engine on the module's use cases and the venue.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        cases: Arc<UseCases>,
        venue: Arc<dyn MirrorVenue>,
        default_slippage_bps: u32,
    ) -> Self {
        let pool = usize::try_from(db.pool().options().get_max_connections()).unwrap_or(2);
        let batches = (pool / 2).clamp(1, MAX_BATCHES);
        let fan_outs = (pool / 4).clamp(1, MAX_FAN_OUTS);
        Self {
            db,
            clock,
            cases,
            venue,
            default_slippage_bps,
            wakes: Mutex::new(Wakes::default()),
            woken: Notify::new(),
            batches: Arc::new(Semaphore::new(batches)),
            fan_outs,
            pages: Mutex::new(HashMap::new()),
        }
    }

    /// The fan-out loop, the copier dispatcher and the housekeeping loop.
    pub fn tasks(self: &Arc<Self>) -> Vec<BackgroundTask> {
        let fan = Arc::clone(self);
        let dispatch = Arc::clone(self);
        let house = Arc::clone(self);
        vec![
            Box::pin(async move { fan.run_fan_out().await }),
            Box::pin(async move { dispatch.run_dispatch().await }),
            Box::pin(async move { house.run_housekeeping().await }),
        ]
    }

    async fn run_fan_out(self: Arc<Self>) {
        loop {
            if let Err(e) = self.fan_out_pass().await {
                tracing::warn!(error = %e, "copy mirroring: fan-out pass failed");
            }
            tokio::time::sleep(POLL).await;
        }
    }

    async fn run_housekeeping(self: Arc<Self>) {
        loop {
            tokio::time::sleep(HOUSEKEEPING).await;
            if let Err(e) = self.housekeep().await {
                tracing::warn!(error = %e, "copy mirroring: housekeeping failed");
            }
            match mirrors::wallets_with_pending(self.db.conn(), PASS_LIMIT).await {
                Ok(wallets) => wallets.into_iter().for_each(|w| self.wake(w)),
                Err(e) => tracing::warn!(error = %e, "copy mirroring: recovery pass failed"),
            }
        }
    }

    /// One fan-out of every mirrored portfolio, at most `fan_outs` at once (a quarter of the
    /// pool, [`MAX_FAN_OUTS`]): a slow portfolio holds up no other beyond its slot, and the pass
    /// never takes the connections the copiers and the API need, however many portfolios there
    /// are (CPY-25).
    async fn fan_out_pass(self: &Arc<Self>) -> Result<(), AppError> {
        let portfolios = mirrors::mirrored_portfolios(self.db.conn()).await?;
        futures_util::stream::iter(portfolios)
            .for_each_concurrent(self.fan_outs, |p| async move {
                let slippage = self.slippage_of(p.max_slippage_bps);
                match self.fan_out(p.id, &p.allowed_symbols, slippage).await {
                    Ok(wallets) => wallets.into_iter().for_each(|w| self.wake(w)),
                    Err(e) => {
                        tracing::warn!(portfolio = %p.id, error = %e, "copy mirroring: fan-out failed");
                    }
                }
            })
            .await;
        Ok(())
    }

    /// The slippage cap of a portfolio: its own, else the config's (CPY-74).
    fn slippage_of(&self, own: Option<i32>) -> u32 {
        own.and_then(|b| u32::try_from(b).ok())
            .unwrap_or(self.default_slippage_bps)
            .clamp(mirror::MIN_SLIPPAGE_BPS, mirror::MAX_SLIPPAGE_BPS)
    }

    /// The ADL reductions of the portfolio's account not applied yet (CPY-26), oldest first, at
    /// most [`FILL_BATCH`]: the venue's pages, less the keys in `copy_mirror_adl_fills`.
    async fn unapplied_adl_fills(
        &self,
        tx: &mut Tx<'_>,
        portfolio: Uuid,
    ) -> Result<Vec<VenueFill>, AppError> {
        let mut out = Vec::new();
        let mut after = None;
        loop {
            let page = self
                .venue
                .lead_adl_fills(portfolio, after.clone(), FILL_BATCH)
                .await?;
            let full = i64::try_from(page.len()).unwrap_or(i64::MAX) >= FILL_BATCH;
            let keys: Vec<String> = page
                .iter()
                .filter_map(|f| match &f.source {
                    FillSource::Adl { adl_key } => Some(adl_key.clone()),
                    FillSource::Stream { .. } => None,
                })
                .collect();
            if let (Some(last), Some(key)) = (page.last(), keys.last()) {
                after = Some((last.at, key.clone()));
            }
            let applied = mirrors::applied_adl_fills(tx.conn(), portfolio, &keys).await?;
            out.extend(page.into_iter().filter(|f| match &f.source {
                FillSource::Adl { adl_key } => !applied.contains(adl_key),
                FillSource::Stream { .. } => false,
            }));
            if !full || i64::try_from(out.len()).unwrap_or(i64::MAX) >= FILL_BATCH {
                break;
            }
        }
        out.truncate(usize::try_from(FILL_BATCH).unwrap_or(usize::MAX));
        Ok(out)
    }

    /// Fans out the new fills of a portfolio (CPY-20, CPY-25, CPY-26) with the portfolio's
    /// slippage cap at this sequence (CPY-74); returns the wallets that got a copy. Nothing when
    /// another process holds the portfolio.
    pub async fn fan_out(
        &self,
        portfolio: Uuid,
        allowed_symbols: &[String],
        slippage_bps: u32,
    ) -> Result<Vec<Uuid>, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        if !mirrors::try_lock_portfolio(tx.conn(), portfolio_lock(portfolio)).await? {
            tx.rollback().await?;
            return Ok(Vec::new());
        }
        // a suspended portfolio stops new copies; its reducing fills still reach the copies
        // that hold a position (CPY-50)
        let suspended = mirrors::portfolio_suspended(tx.conn(), portfolio).await?;
        let mut cursors = mirrors::cursors(tx.conn(), portfolio).await?;
        // the ADL reductions first: a stream fill read after them is never older than one
        let adl = self.unapplied_adl_fills(&mut tx, portfolio).await?;
        let read: Vec<StreamCursor> = cursors.iter().map(StreamCursor::from).collect();
        let stream = self.venue.lead_fills(portfolio, &read, FILL_BATCH).await?;
        let caught_up = i64::try_from(stream.len()).unwrap_or(i64::MAX) < FILL_BATCH;
        let fills = with_adl(stream, adl, caught_up);
        let mut woken = Vec::new();
        for fill in &fills {
            let before = dec(&mirrors::lead_position(tx.conn(), portfolio, &fill.symbol).await?)?;
            let after = before + fill.side.signed(fill.quantity);
            mirrors::set_lead_position(tx.conn(), portfolio, &fill.symbol, &text(after), now)
                .await?;
            let (equity, leverage) = match self.venue.market(&fill.symbol).await? {
                Some(m) => (
                    self.venue.balance(portfolio, m.settle_asset_id).await?,
                    self.venue
                        .leverage(portfolio, &fill.symbol)
                        .await?
                        .unwrap_or(1),
                ),
                None => (0, 1),
            };
            let allowed = allowed_symbols.is_empty() || allowed_symbols.contains(&fill.symbol);
            let copied = if suspended {
                mirror::reducing_part(before, fill.side, fill.quantity)
            } else {
                fill.quantity
            };
            let key = fill.key();
            // nothing of an opening fill of a suspended portfolio is copied
            if !copied.is_zero() {
                woken.extend(
                    mirrors::fan_out(
                        tx.conn(),
                        &FanOut {
                            portfolio_id: portfolio,
                            lead_fill_key: &key,
                            symbol: &fill.symbol,
                            lead_side: fill.side.as_str(),
                            lead_quantity: &text(copied),
                            lead_price: &text(fill.price),
                            lead_position_before: &text(before),
                            lead_equity: &equity.to_string(),
                            lead_leverage: i32::try_from(leverage).unwrap_or(1),
                            slippage_bps: i32::try_from(slippage_bps).unwrap_or(i32::MAX),
                            status: if allowed { "pending" } else { "skipped_symbol" },
                            filled_at: fill.at,
                            now,
                        },
                    )
                    .await?
                    .into_iter()
                    .filter(|_| allowed),
                );
            }
            match &fill.source {
                FillSource::Stream {
                    shard,
                    seq,
                    event_index,
                } => {
                    let cursor = CursorRow {
                        shard: *shard,
                        last_seq: *seq,
                        last_event_index: *event_index,
                    };
                    mirrors::set_cursor(tx.conn(), portfolio, cursor, now).await?;
                    match cursors.iter_mut().find(|c| c.shard == *shard) {
                        Some(c) => *c = cursor,
                        None => cursors.push(cursor),
                    }
                }
                FillSource::Adl { adl_key } => {
                    mirrors::mark_adl_fill(tx.conn(), portfolio, adl_key, now).await?;
                }
            }
        }
        tx.commit().await?;
        woken.sort_unstable();
        woken.dedup();
        Ok(woken)
    }

    /// Queues `wallet` for a batch; a wallet in a batch now is queued again when it ends. Never
    /// waits (CPY-23).
    fn wake(&self, wallet: Uuid) {
        let Ok(mut wakes) = self.wakes.lock() else {
            return;
        };
        if wakes.running.contains(&wallet) {
            wakes.again.insert(wallet);
        } else if wakes.queued.insert(wallet) {
            wakes.ready.push(wallet);
        }
        drop(wakes);
        self.woken.notify_one();
    }

    /// Takes the queued wallets into batches of [`BATCH`], each on its own task, at most
    /// [`MAX_BATCHES`] at once. The batch tasks live in a [`JoinSet`] owned by this loop: when the
    /// process stops it aborts this task, and dropping the set aborts every batch in flight, so
    /// no detached batch keeps a database connection and the pool closes within the shutdown
    /// deadline (ENG-599). Finished batches are reaped as they end.
    async fn run_dispatch(self: Arc<Self>) {
        let mut batches: JoinSet<()> = JoinSet::new();
        loop {
            tokio::select! {
                // a batch ended: reap it (a batch that panicked is logged, not fatal)
                Some(done) = batches.join_next(), if !batches.is_empty() => {
                    if let Err(e) = done
                        && e.is_panic()
                    {
                        tracing::error!(error = %e, "copy mirroring: a batch panicked");
                    }
                    continue;
                }
                () = self.woken.notified() => {}
            }
            let ready = {
                let Ok(mut wakes) = self.wakes.lock() else {
                    return;
                };
                let ready = std::mem::take(&mut wakes.ready);
                for w in &ready {
                    wakes.queued.remove(w);
                    wakes.running.insert(*w);
                }
                ready
            };
            for chunk in ready.chunks(BATCH) {
                let Ok(permit) = Arc::clone(&self.batches).acquire_owned().await else {
                    return;
                };
                let engine = Arc::clone(&self);
                let chunk = chunk.to_vec();
                batches.spawn(async move {
                    engine.work_chunk(&chunk, &|_| {}).await;
                    drop(permit);
                    engine.release(&chunk);
                });
            }
        }
    }

    /// Works the wallets of one batch until none has a pending copy left. `worked` is told the
    /// wallets of each copy recorded, as soon as it is (the CPY-24 bench times them). A wallet
    /// whose copy failed its batch transaction leaves the batch: its next copies are worked alone,
    /// so a copier that keeps failing never holds up the others again.
    pub async fn work_chunk(&self, chunk: &[Uuid], worked: Worked<'_>) {
        let mut group = chunk.to_vec();
        let mut alone = Vec::new();
        while !group.is_empty() {
            let (more, failing) = self.work_batch(group, worked).await;
            alone.extend(failing);
            group = more;
        }
        alone.sort_unstable();
        alone.dedup();
        futures_util::stream::iter(alone)
            .for_each_concurrent(AFTER_COPY_CONCURRENCY, |wallet| async move {
                loop {
                    match self.work(wallet).await {
                        Ok(true) => worked(&[wallet]),
                        Ok(false) => break,
                        Err(e) => {
                            tracing::warn!(member_id = %wallet, error = %e, "copy mirroring: copier failed");
                            break;
                        }
                    }
                }
            })
            .await;
    }

    /// Ends a batch: a wallet woken meanwhile is queued again.
    fn release(&self, chunk: &[Uuid]) {
        let Ok(mut wakes) = self.wakes.lock() else {
            return;
        };
        let mut requeued = false;
        for w in chunk {
            wakes.running.remove(w);
            if wakes.again.remove(w) && wakes.queued.insert(*w) {
                wakes.ready.push(*w);
                requeued = true;
            }
        }
        drop(wakes);
        if requeued {
            self.woken.notify_one();
        }
    }

    /// Works the oldest pending copy of each wallet of `group` (CPY-21..CPY-24): one transaction
    /// sizes and funds them all, the orders go out at once, one statement records them. Returns
    /// the wallets that worked a copy in a batch (they may have more), and the ones worked alone.
    /// When the transaction fails the batch splits in halves, worked at once, down to the one
    /// wallet whose copy fails, worked alone by [`MirrorEngine::work`] so its error is recorded on
    /// its copy and the others go on.
    fn work_batch<'a>(&'a self, group: Vec<Uuid>, worked: Worked<'a>) -> BatchFuture<'a> {
        Box::pin(async move {
            match self.prepare_batch(&group).await {
                Ok(batch) => {
                    let ids = self.complete(batch, worked).await;
                    (ids, Vec::new())
                }
                Err(e) if group.len() > 1 => {
                    tracing::debug!(error = %e, size = group.len(), "copy mirroring: batch splits");
                    let mut a = group;
                    let b = a.split_off(a.len() / 2);
                    let ((mut more, mut alone), (more_b, alone_b)) = futures_util::future::join(
                        self.work_batch(a, worked),
                        self.work_batch(b, worked),
                    )
                    .await;
                    more.extend(more_b);
                    alone.extend(alone_b);
                    (more, alone)
                }
                Err(_) => {
                    let wallet = group[0];
                    match self.work(wallet).await {
                        Ok(true) => worked(&[wallet]),
                        Ok(false) => {}
                        Err(e) => {
                            tracing::warn!(member_id = %wallet, error = %e, "copy mirroring: copier failed");
                        }
                    }
                    (Vec::new(), vec![wallet])
                }
            }
        })
    }

    /// Places the orders of a prepared batch at once, records their outcomes in one statement,
    /// then runs the after-copy work; returns the wallets of the batch.
    async fn complete(&self, prepared: Vec<Batched>, worked: Worked<'_>) -> Vec<Uuid> {
        // each copier's own orders, keyed by its copy (CPY-22)
        let placed = futures_util::future::join_all(prepared.iter().map(|p| async move {
            match &p.job {
                Some(job) => Some(self.place(&p.row, job).await),
                None => None,
            }
        }))
        .await;
        let settled: Vec<(i64, Settle)> = prepared
            .iter()
            .zip(placed)
            .filter_map(|(p, outcome)| outcome.map(|o| (p.row.id, settle(&p.row, o))))
            .collect();
        let now = self.clock.now();
        if let Err(e) = mirrors::settle_many(self.db.conn(), &settled, now).await {
            tracing::warn!(error = %e, "copy mirroring: batch record failed, one by one");
            for row in &settled {
                if let Err(e) =
                    mirrors::settle_many(self.db.conn(), std::slice::from_ref(row), now).await
                {
                    tracing::warn!(copy = row.0, error = %e, "copy mirroring: record failed");
                }
            }
        }
        let ids: Vec<Uuid> = prepared.iter().map(|p| p.state.id).collect();
        worked(&ids);
        let copies: Vec<(&WalletState, &MirrorRow)> =
            prepared.iter().map(|p| (&p.state, &p.row)).collect();
        self.after_copies(&copies).await;
        ids
    }

    /// The transaction of a batch: locks its wallets (one held by another worker is left out),
    /// takes the oldest pending copy of each, sizes and funds them, and records the copies that
    /// place nothing. Any error rolls back the whole batch.
    async fn prepare_batch(&self, wallets: &[Uuid]) -> Result<Vec<Batched>, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let states = mirrors::lock_wallets(tx.conn(), wallets).await?;
        if states.is_empty() {
            tx.rollback().await?;
            return Ok(Vec::new());
        }
        let ids: Vec<Uuid> = states.iter().map(|w| w.id).collect();
        let mut states: HashMap<Uuid, WalletState> =
            states.into_iter().map(|w| (w.id, w)).collect();
        let rows = mirrors::next_pending_many(tx.conn(), &ids).await?;
        let copies: Vec<(WalletState, MirrorRow)> = rows
            .into_iter()
            .filter_map(|row| states.remove(&row.wallet_id).map(|state| (state, row)))
            .collect();
        let active = |s: &WalletState| s.status == WalletStatus::Active.as_str();
        let sized = {
            let mirrored: Vec<(&WalletState, &MirrorRow)> = copies
                .iter()
                .filter(|(s, _)| active(s))
                .map(|(s, r)| (s, r))
                .collect();
            self.prepare(&mut tx, &mirrored).await?
        };
        let mut sized = sized.into_iter();
        let mut batch = Vec::with_capacity(copies.len());
        let mut done = Vec::new();
        for (state, row) in copies {
            let job = if active(&state) {
                match sized
                    .next()
                    .ok_or_else(|| AppError::internal("a copy of the batch was not sized"))?
                {
                    Prepared::Done(outcome) => {
                        done.push((row.id, Settle::Finish(outcome)));
                        None
                    }
                    Prepared::Place(job) => Some(job),
                }
            } else {
                let outcome = failed("COPY_NOT_ACTIVE: the copy wallet no longer copies");
                done.push((row.id, Settle::Finish(outcome)));
                None
            };
            batch.push(Batched { state, row, job });
        }
        mirrors::settle_many(tx.conn(), &done, now).await?;
        // the margin moved is durable before any order can use it
        tx.commit().await?;
        Ok(batch)
    }

    /// Works the oldest pending copy of `wallet` alone (CPY-21..CPY-23); `true` when there may be
    /// more.
    pub async fn work(&self, wallet: Uuid) -> Result<bool, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let Some(state) = mirrors::lock_wallet(tx.conn(), wallet).await? else {
            tx.rollback().await?;
            return Ok(false);
        };
        let Some(row) = mirrors::next_pending(tx.conn(), wallet).await? else {
            tx.commit().await?;
            return Ok(false);
        };
        if state.status != WalletStatus::Active.as_str() {
            let outcome = failed("COPY_NOT_ACTIVE: the copy wallet no longer copies");
            mirrors::finish(tx.conn(), row.id, &outcome, now).await?;
            tx.commit().await?;
            return Ok(true);
        }
        let sized = self
            .prepare(&mut tx, &[(&state, &row)])
            .await
            .and_then(|mut one| {
                one.pop()
                    .ok_or_else(|| AppError::internal("the copy was not sized"))
            });
        match sized {
            Ok(Prepared::Done(outcome)) => {
                mirrors::finish(tx.conn(), row.id, &outcome, now).await?;
                tx.commit().await?;
            }
            Ok(Prepared::Place(job)) => {
                // the margin moved is durable before any order can use it
                tx.commit().await?;
                let outcome = self.place(&row, &job).await;
                self.record(&row, outcome).await?;
            }
            Err(e) => {
                tx.rollback().await?;
                self.record(&row, Err(e)).await?;
            }
        }
        self.after_copies(&[(&state, &row)]).await;
        Ok(true)
    }

    /// Records the outcome of a copy, or counts a retry of a server error.
    async fn record(
        &self,
        row: &MirrorRow,
        outcome: Result<Outcome<'static>, AppError>,
    ) -> Result<(), AppError> {
        let one = [(row.id, settle(row, outcome))];
        mirrors::settle_many(self.db.conn(), &one, self.clock.now()).await?;
        Ok(())
    }

    /// Sizes the copies of a batch and moves their margin on its transaction (CPY-21, CPY-24):
    /// each symbol is read once, the wallets' money in one call ([`MirrorVenue::money`]) and the
    /// margins move in one ([`MirrorVenue::fund`]), so a batch costs a few round trips, not a few
    /// per copier. The plan of each copy that places orders is written on it in the same
    /// transaction (CPY-27): a copy that already has one (worked before, its outcome not recorded)
    /// places that plan again and moves no margin, so its order keys meet the same payload
    /// whatever its wallet holds now. Returns what each copy needs, in order.
    async fn prepare(
        &self,
        tx: &mut Tx<'_>,
        all: &[(&WalletState, &MirrorRow)],
    ) -> Result<Vec<Prepared>, AppError> {
        let mut out: Vec<Option<Prepared>> = Vec::with_capacity(all.len());
        let mut copies = Vec::with_capacity(all.len());
        for (state, row) in all {
            match &row.plan {
                Some(plan) => out.push(Some(Prepared::Place(
                    serde_json::from_value(plan.clone()).map_err(AppError::internal)?,
                ))),
                None => {
                    out.push(None);
                    copies.push((*state, *row));
                }
            }
        }
        if copies.is_empty() {
            return Ok(out.into_iter().flatten().collect());
        }
        let mut markets: HashMap<&str, Option<VenueMarket>> = HashMap::new();
        for (_, row) in &copies {
            if !markets.contains_key(row.symbol.as_str()) {
                markets.insert(&row.symbol, self.venue.market(&row.symbol).await?);
            }
        }
        let queries: Vec<MoneyQuery<'_>> = copies
            .iter()
            .map(|(state, row)| MoneyQuery {
                wallet: state.id,
                asset: state.asset_id,
                symbol: Some(&row.symbol),
            })
            .collect();
        let money = self.venue.money(tx, &queries).await?;
        if money.len() != copies.len() {
            return Err(AppError::internal(
                "the venue read another number of wallets",
            ));
        }
        let mut moves = Vec::new();
        let mut plans = Vec::new();
        let mut sized = Vec::with_capacity(copies.len());
        for ((state, row), money) in copies.iter().zip(money) {
            let market = markets.get(row.symbol.as_str()).cloned().flatten();
            let (prepared, funding) = size(state, row, market, money)?;
            if let Prepared::Place(job) = &prepared {
                plans.push((
                    row.id,
                    serde_json::to_value(job).map_err(AppError::internal)?,
                ));
            }
            moves.extend(funding);
            sized.push(prepared);
        }
        if !moves.is_empty() {
            self.venue.fund(tx, &moves).await?;
        }
        if !plans.is_empty() {
            mirrors::set_plans(tx.conn(), &plans).await?;
        }
        let mut sized = sized.into_iter();
        out.into_iter()
            .map(|p| {
                p.or_else(|| sized.next())
                    .ok_or_else(|| AppError::internal("a copy was not sized"))
            })
            .collect()
    }

    /// Places the orders of a sized copy: the reduction first, then the opening part.
    async fn place(&self, row: &MirrorRow, job: &Job) -> Result<Outcome<'static>, AppError> {
        let plan = &job.plan;
        let mut outcome = Outcome {
            status: "placed",
            reduce_quantity: None,
            reduce_order_id: None,
            open_quantity: None,
            open_order_id: None,
            error: None,
        };
        let mut short = false;
        if let Some(r) = plan.reduce {
            let placed = self
                .venue
                .place(&CopyOrder {
                    wallet: row.wallet_id,
                    symbol: row.symbol.clone(),
                    side: plan.side,
                    quantity: r.quantity,
                    limit_price: r.limit_price,
                    reduce_only: true,
                    take_profit_price: None,
                    stop_loss_price: None,
                    key: format!("copy:{}:r", row.lead_fill_key),
                })
                .await?;
            short |= placed.answered && placed.executed < r.quantity;
            outcome.reduce_quantity = Some(text(r.quantity));
            outcome.reduce_order_id = Some(placed.order_id);
        }
        match (plan.open, job.open_skip()) {
            (Ok(Some(open)), None) => {
                if let Some(leverage) = job.set_leverage {
                    let key = format!("copy-leverage:{}:{}", row.wallet_id, row.lead_fill_key);
                    if let Err(e) = self
                        .venue
                        .set_leverage(row.wallet_id, &row.symbol, leverage, &key)
                        .await
                    {
                        // never open at another leverage than the margin was sized for
                        // (CPY-12): a server error is tried again, a refusal fails the copy
                        // with the reduction it placed (CPY-27)
                        if e.is_server_error() {
                            return Err(e);
                        }
                        outcome.status = "failed";
                        outcome.error = Some(format!("leverage not set: {}", described(&e)));
                        return Ok(outcome);
                    }
                }
                let placed = self
                    .venue
                    .place(&CopyOrder {
                        wallet: row.wallet_id,
                        symbol: row.symbol.clone(),
                        side: plan.side,
                        quantity: open.quantity,
                        limit_price: open.limit_price,
                        reduce_only: false,
                        take_profit_price: open.take_profit_price,
                        stop_loss_price: open.stop_loss_price,
                        key: format!("copy:{}:o", row.lead_fill_key),
                    })
                    .await?;
                short |= placed.answered && placed.executed < open.quantity;
                if placed.status == "rejected" {
                    outcome.status = "failed";
                    outcome.error = Some(format!("the order was rejected ({})", placed.status));
                }
                outcome.open_quantity = Some(text(open.quantity));
                outcome.open_order_id = Some(placed.order_id);
            }
            (Ok(Some(_)), Some(status)) => outcome.error = Some(status.to_owned()),
            (Err(skip), _) => outcome.error = Some(skip_name(skip).to_owned()),
            (Ok(None), _) => {}
        }
        if short && outcome.status == "placed" {
            outcome.status = "slippage_canceled";
        }
        Ok(outcome)
    }

    /// The sweeps of a batch in one transaction ([`Sweep`]): the free futures funds of each wallet
    /// that holds no position and no live order return to its funds account, keyed
    /// `<key>:<amount>` so a repeat with another amount is its own entry.
    async fn sweep(&self, sweeps: &[Sweep]) -> Result<(), AppError> {
        if sweeps.is_empty() {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        let wallets: Vec<Uuid> = sweeps.iter().map(|s| s.wallet).collect();
        let flat = self.venue.flat(&mut tx, &wallets).await?;
        let flat: Vec<&Sweep> = sweeps.iter().filter(|s| flat.contains(&s.wallet)).collect();
        let queries: Vec<MoneyQuery<'_>> = flat
            .iter()
            .map(|s| MoneyQuery {
                wallet: s.wallet,
                asset: s.asset,
                symbol: None,
            })
            .collect();
        let money = self.venue.money(&mut tx, &queries).await?;
        let moves: Vec<Funding> = flat
            .iter()
            .zip(money)
            .filter(|(_, m)| m.free > 0)
            .map(|(s, m)| Funding {
                wallet: s.wallet,
                asset: s.asset,
                amount: m.free,
                key: format!("{}:{}", s.key, m.free),
            })
            .collect();
        if !moves.is_empty() {
            self.venue.unfund(&mut tx, &moves).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// After copies: each wallet's free futures funds return to its funds account once it holds
    /// nothing (one transaction for them all; when it fails, one per wallet so a wallet's error
    /// stays its own), and the max loss stop is checked (CPY-13). Errors are logged: the next
    /// copy retries.
    async fn after_copies(&self, copies: &[(&WalletState, &MirrorRow)]) {
        let sweeps: Vec<Sweep> = copies
            .iter()
            .map(|(state, row)| Sweep {
                wallet: state.id,
                asset: state.asset_id,
                key: format!("copy-sweep:{}:{}", state.id, row.lead_fill_key),
            })
            .collect();
        if let Err(e) = self.sweep(&sweeps).await {
            if sweeps.len() == 1 {
                tracing::warn!(member_id = %sweeps[0].wallet, error = %e, "copy mirroring: sweep failed");
            } else {
                tracing::debug!(error = %e, "copy mirroring: batch sweep failed, one by one");
                for one in &sweeps {
                    if let Err(e) = self.sweep(std::slice::from_ref(one)).await {
                        tracing::warn!(member_id = %one.wallet, error = %e, "copy mirroring: sweep failed");
                    }
                }
            }
        }
        futures_util::stream::iter(copies.iter().filter(|(s, _)| s.max_loss_bps != 0))
            .for_each_concurrent(AFTER_COPY_CONCURRENCY, |(state, _)| async move {
                if let Err(e) = self.check_max_loss(state).await {
                    tracing::warn!(member_id = %state.id, error = %e, "copy mirroring: max loss check failed");
                }
            })
            .await;
    }

    /// Stops a wallet whose equity fell by its max loss (CPY-13): it is no longer mirrored and
    /// its positions close at market.
    async fn check_max_loss(&self, state: &WalletState) -> Result<(), AppError> {
        let bps = u32::try_from(state.max_loss_bps).unwrap_or(0);
        if bps == 0 {
            return Ok(());
        }
        let query = MoneyQuery {
            wallet: state.id,
            asset: state.asset_id,
            symbol: None,
        };
        let mut tx = self.db.begin().await?;
        let money = self.venue.money(&mut tx, &[query]).await?.pop();
        tx.commit().await?;
        let money = money.unwrap_or_default();
        let equity = money.funds + money.balance + self.venue.unrealized(state.id).await?;
        if !mirror::max_loss_hit(state.invested, equity, bps) {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        let stopped =
            mirrors::stop_wallet(tx.conn(), state.id, "max_loss", self.clock.now()).await?;
        if stopped {
            self.cases
                .accounts
                .close_positions(&mut tx, state.id)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// One housekeeping pass (CPY-13, CPY-18, CPY-28): the max loss stop of active wallets that
    /// set one; the closes of `stopped` wallets and of `unfollowing` ones that asked for them,
    /// sent again while a position is left (a reduce-only market close cancelled on a thin book
    /// is tried again, under a new key); and the closing of `unfollowing` and `detached` wallets
    /// that no longer hold a position. Each status is read in pages of [`PASS_LIMIT`] by wallet
    /// id, a pass going on after the last one ([`MirrorEngine::page`]). One wallet's error is
    /// logged and the others go on.
    pub async fn housekeep(&self) -> Result<(), AppError> {
        for state in self.page(WalletStatus::Active, true).await? {
            if let Err(e) = self.check_max_loss(&state).await {
                tracing::warn!(member_id = %state.id, error = %e, "copy mirroring: max loss check failed");
            }
        }
        for state in self.page(WalletStatus::Stopped, false).await? {
            if let Err(e) = self.close_left(&state).await {
                tracing::warn!(member_id = %state.id, error = %e, "copy mirroring: close failed");
            }
        }
        for status in [WalletStatus::Unfollowing, WalletStatus::Detached] {
            for state in self.page(status, false).await? {
                if let Err(e) = self.close_when_flat(&state, status).await {
                    tracing::warn!(member_id = %state.id, error = %e, "copy mirroring: close failed");
                }
            }
        }
        Ok(())
    }

    /// The next page of the wallets in `status` (with a max loss stop set when `max_loss`),
    /// after the last wallet the previous pass of that status read; past the last wallet it
    /// starts again from the first (CPY-28).
    async fn page(
        &self,
        status: WalletStatus,
        max_loss: bool,
    ) -> Result<Vec<WalletState>, AppError> {
        let key = status.as_str();
        let after = self
            .pages
            .lock()
            .map_err(|_| AppError::internal("housekeeping pages"))?
            .get(key)
            .copied();
        let page = mirrors::wallets_in(self.db.conn(), key, max_loss, after, PASS_LIMIT).await?;
        let mut pages = self
            .pages
            .lock()
            .map_err(|_| AppError::internal("housekeeping pages"))?;
        match page.last() {
            Some(last) if i64::try_from(page.len()).unwrap_or(i64::MAX) >= PASS_LIMIT => {
                pages.insert(key, last.id);
            }
            _ => {
                pages.remove(key);
            }
        }
        Ok(page)
    }

    /// Sends the closes of a wallet's positions again while it holds one (CPY-13, CPY-14).
    /// Returns the positions and live orders it held.
    async fn close_left(&self, state: &WalletState) -> Result<i64, AppError> {
        let mut tx = self.db.begin().await?;
        let open = self
            .cases
            .accounts
            .open_positions(&mut tx, state.id)
            .await?;
        if open > 0 {
            self.cases
                .accounts
                .close_positions(&mut tx, state.id)
                .await?;
        }
        tx.commit().await?;
        Ok(open)
    }

    /// Closes a wallet waiting for its last position once it holds none, through
    /// `unfollowLeadTrader` so the profit share and the refund run as at unfollow (CPY-18); a
    /// wallet that asked for its positions closed (`unfollowing`, or `detached` then unfollowed
    /// with `closePositions`) sends the closes left again.
    async fn close_when_flat(
        &self,
        state: &WalletState,
        status: WalletStatus,
    ) -> Result<(), AppError> {
        let closes = state
            .close_positions
            .unwrap_or(status == WalletStatus::Unfollowing);
        let open = if closes {
            self.close_left(state).await?
        } else {
            let mut tx = self.db.begin().await?;
            let open = self
                .cases
                .accounts
                .open_positions(&mut tx, state.id)
                .await?;
            tx.commit().await?;
            open
        };
        // an `unfollowing` wallet that keeps its positions waited for a copy in flight:
        // `unfollowLeadTrader` detaches it once the copy lands (CPY-18)
        if open > 0 && (closes || status == WalletStatus::Detached) {
            return Ok(());
        }
        self.cases
            .unfollow_lead_trader(UnfollowLeadTraderInput {
                copier_id: state.copier_id,
                portfolio_id: state.portfolio_id,
                close_positions: closes,
            })
            .await?;
        Ok(())
    }
}

/// The stream fills of a fan-out with the ADL reductions among them by time (CPY-26): an ADL
/// reduction goes before the first stream fill made after it, so the lead position before each
/// fill is the one the account had. Only fills of one symbol move one lead position, and a
/// symbol's fills are on one shard in time order. While the stream is behind (`caught_up` false,
/// a full batch) the ADL reductions wait: an older stream fill may still be unread.
fn with_adl(stream: Vec<VenueFill>, adl: Vec<VenueFill>, caught_up: bool) -> Vec<VenueFill> {
    if !caught_up {
        return stream;
    }
    let mut adl = adl.into_iter().peekable();
    let mut out = Vec::with_capacity(stream.len() + adl.len());
    for fill in stream {
        while let Some(a) = adl.next_if(|a| a.at < fill.at) {
            out.push(a);
        }
        out.push(fill);
    }
    out.extend(adl);
    out
}

/// Sizes one copy on its wallet's money (CPY-21): the copy to record or the orders to place, and
/// the margin to move from the wallet's funds for its opening part, when they hold it (a ledger
/// system account may go below zero, a copy wallet must not).
fn size(
    state: &WalletState,
    row: &MirrorRow,
    market: Option<VenueMarket>,
    money: WalletMoney,
) -> Result<(Prepared, Option<Funding>), AppError> {
    let Some(market) = market else {
        return Ok((
            Prepared::Done(failed("UNKNOWN_SYMBOL: no such perp symbol")),
            None,
        ));
    };
    if market.settle_asset_id != state.asset_id {
        return Ok((
            Prepared::Done(failed(
                "COPY_ASSET_MISMATCH: the symbol settles in another asset",
            )),
            None,
        ));
    }
    let side = Side::parse(&row.lead_side).ok_or_else(|| AppError::internal("lead side"))?;
    let fill = LeadFill {
        side,
        quantity: dec(&row.lead_quantity)?,
        price: dec(&row.lead_price)?,
        position_before: dec(&row.lead_position_before)?,
        equity: row
            .lead_equity
            .parse::<i128>()
            .map_err(AppError::internal)?,
        leverage: u32::try_from(row.lead_leverage).unwrap_or(1),
        slippage_bps: u32::try_from(row.slippage_bps)
            .unwrap_or(mirror::COPY_MAX_SLIPPAGE_BPS)
            .clamp(mirror::MIN_SLIPPAGE_BPS, mirror::MAX_SLIPPAGE_BPS),
    };
    let copier = Copier {
        mode: CopyMode::parse(&row.mode).unwrap_or(CopyMode::FixedRatio),
        fixed_margin: row.fixed_margin,
        leverage: u32::try_from(row.leverage).unwrap_or(0),
        take_profit_bps: u32::try_from(row.take_profit_bps).unwrap_or(0),
        stop_loss_bps: u32::try_from(row.stop_loss_bps).unwrap_or(0),
        position: money.position,
        equity: money.funds + money.balance,
    };
    let plan = plan_in_tier(&fill, &copier, &market);
    let mut job = Job {
        plan,
        margin_short: false,
        set_leverage: None,
    };
    let mut funding = None;
    if let Ok(Some(open)) = plan.open {
        let shortfall = open.margin - money.free;
        if shortfall > 0 {
            if money.funds < shortfall {
                job.margin_short = true;
            } else {
                funding = Some(Funding {
                    wallet: state.id,
                    asset: state.asset_id,
                    amount: shortfall,
                    key: format!("copy-margin:{}:{}:{shortfall}", state.id, row.lead_fill_key),
                });
            }
        }
        let closes = plan
            .reduce
            .is_some_and(|r| r.quantity >= copier.position.abs());
        if !job.margin_short && (copier.position.is_zero() || closes) {
            job.set_leverage = Some(open.leverage);
        }
    }
    if plan.reduce.is_none() {
        let done = match (plan.open, job.open_skip()) {
            (Ok(None), _) => Some(Outcome {
                status: "placed",
                reduce_quantity: None,
                reduce_order_id: None,
                open_quantity: None,
                open_order_id: None,
                error: Some("nothing to copy: the copy holds no position".to_owned()),
            }),
            (Err(skip), _) => Some(skipped(skip)),
            (Ok(Some(_)), Some(status)) => Some(skip_status(status)),
            (Ok(Some(_)), None) => None,
        };
        if let Some(outcome) = done {
            return Ok((Prepared::Done(outcome), None));
        }
    }
    Ok((Prepared::Place(job), funding))
}

/// The plan of a copy at a leverage the symbol's bracket allows for the position it opens to
/// (CPY-12, RSK-50): sized at the copier's (or the lead's) leverage within the first bracket, then,
/// while the position's notional at the IOC limit (what the wallet holds on the fill's side plus
/// the opening quantity) falls in a bracket of lower max leverage, sized again at that one. The
/// leverage only goes down, so it ends within the brackets.
fn plan_in_tier(fill: &LeadFill, copier: &Copier, market: &VenueMarket) -> Plan {
    let mut rules = market.rules;
    loop {
        let plan = mirror::plan(fill, copier, &rules);
        let Ok(Some(open)) = plan.open else {
            return plan;
        };
        let same_side = !copier.position.is_zero()
            && copier.position.is_sign_positive() == (fill.side == Side::Buy);
        let held = if same_side {
            copier.position.abs()
        } else {
            Decimal::ZERO
        };
        let notional = (held + open.quantity)
            .checked_mul(open.limit_price)
            .and_then(|n| mirror::minor_ceil(n, rules.settle_scale))
            .unwrap_or(i128::MAX);
        let cap = market.tier_leverage(notional).max(1);
        if open.leverage <= cap {
            return plan;
        }
        rules.max_leverage = cap;
    }
}

/// A copy of a batch, sized and funded.
struct Batched {
    state: WalletState,
    row: MirrorRow,
    /// The orders to place; `None` when the copy is already recorded.
    job: Option<Job>,
}

/// What one try of a copy leaves on its row: a server error is tried again, at most
/// [`MAX_ATTEMPTS`] times, then the copy is `failed` (CPY-27).
fn settle(row: &MirrorRow, outcome: Result<Outcome<'static>, AppError>) -> Settle {
    match outcome {
        Ok(o) => Settle::Finish(o),
        Err(e) if e.is_server_error() && row.attempts + 1 < MAX_ATTEMPTS => {
            Settle::Retry(described(&e))
        }
        Err(e) => Settle::Finish(failed(&described(&e))),
    }
}

/// A sized copy ready to place; written on the copy (`copy_mirrors.plan`) with its margin move,
/// so a copy worked again places the same orders (CPY-27).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Job {
    plan: Plan,
    /// The opening part skipped (`skipped_margin`) after sizing: the wallet lacked its margin.
    margin_short: bool,
    /// The leverage to set before opening from flat.
    set_leverage: Option<u32>,
}

impl Job {
    /// The status of the opening part skipped after sizing.
    fn open_skip(&self) -> Option<&'static str> {
        self.margin_short.then_some("skipped_margin")
    }
}

/// What sizing a copy decided.
enum Prepared {
    /// Nothing to place: the outcome to record.
    Done(Outcome<'static>),
    /// Orders to place.
    Place(Job),
}

fn failed(error: &str) -> Outcome<'static> {
    Outcome {
        status: "failed",
        reduce_quantity: None,
        reduce_order_id: None,
        open_quantity: None,
        open_order_id: None,
        error: Some(error.to_owned()),
    }
}

fn skip_name(skip: Skip) -> &'static str {
    match skip {
        Skip::MinNotional => "skipped_min_notional",
        Skip::NoLeadEquity => "skipped_margin",
    }
}

fn skipped(skip: Skip) -> Outcome<'static> {
    let mut o = skip_status(skip_name(skip));
    if skip == Skip::NoLeadEquity {
        o.error = Some("the lead portfolio's balance is not above zero".to_owned());
    }
    o
}

fn skip_status(status: &'static str) -> Outcome<'static> {
    Outcome {
        status,
        reduce_quantity: None,
        reduce_order_id: None,
        open_quantity: None,
        open_order_id: None,
        error: None,
    }
}
