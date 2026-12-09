//! The mirroring engine (CPY-20..CPY-28): lead fills become copier orders, each copier on its own.
//!
//! - **Fan-out** ([`MirrorEngine::fan_out`]): per lead portfolio, under that portfolio's lock (one
//!   process at a time, CPY-25), the fills of the portfolio's futures account after its per-shard
//!   cursors are read in stream order; each moves the lead position the stream built (CPY-26) and
//!   writes one `pending` copy per active wallet with the wallet's controls at that sequence, in the
//!   transaction that moves the cursor. A crash loses nothing and a replay doubles nothing.
//! - **Copiers** ([`MirrorEngine::work`]): each wallet has its own task and a bounded wake queue
//!   (CPY-23); it works its pending copies in fill order: sizing ([`crate::domain::mirror`]), the
//!   margin moved from the wallet's funds after checking they hold it (a ledger system account may
//!   go below zero, a copy wallet must not), then reduce-only and opening IOC orders through the
//!   normal futures order path keyed `copy:<leadFillKey>:<r|o>` (CPY-22). A refusal or an error is
//!   recorded on that copy and never reaches another copier or the lead.
//! - **Housekeeping** ([`MirrorEngine::housekeep`]): the max loss stop (CPY-13), and wallets that
//!   wait for their last position to close (`unfollowing`, `detached`, CPY-18) close through
//!   `unfollowLeadTrader`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use oxb_kernel_platform::BackgroundTask;
use rust_decimal::Decimal;
use tokio::sync::mpsc;
use uuid::Uuid;

use super::{UnfollowLeadTraderInput, UseCases};
use crate::domain::copy_wallet::{CopyMode, WalletStatus};
use crate::domain::mirror::{self, Copier, LeadFill, MarketRules, Plan, Side, Skip};
use crate::infra::mirrors::{self, CursorRow, FanOut, MirrorRow, Outcome, WalletState};

/// How often the fan-out reads new lead fills (CPY-24).
const POLL: Duration = Duration::from_millis(50);
/// How often the max loss stop and the closing wallets are checked.
const HOUSEKEEPING: Duration = Duration::from_secs(2);
/// Lead fills read per portfolio and pass.
const FILL_BATCH: i64 = 200;
/// Wallets worked by one recovery or housekeeping pass.
const PASS_LIMIT: i64 = 1_000;
/// The wake queue of one copier (CPY-23): a full queue already holds a wake, so the fan-out
/// never waits on a copier.
const QUEUE_CAPACITY: usize = 4;
/// A copier task with nothing to do for this long ends; the next wake starts another.
const IDLE: Duration = Duration::from_secs(30);
/// Tries of a copy that fails with a server error before it is recorded `failed`.
const MAX_ATTEMPTS: i32 = 5;

/// One fill of a lead portfolio's futures account, from the perp event stream (EXC-21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VenueFill {
    pub shard: i32,
    pub seq: i64,
    pub event_index: i32,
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
    /// `perp:<shard>:<seq>:<eventIndex>:<m|t>`: the lead fill id of CPY-22.
    pub fn key(&self) -> String {
        format!(
            "perp:{}:{}:{}:{}",
            self.shard,
            self.seq,
            self.event_index,
            if self.maker { 'm' } else { 't' }
        )
    }
}

/// A perp symbol as the sizing sees it, with its settle asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VenueMarket {
    pub rules: MarketRules,
    pub settle_asset_id: Uuid,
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
        cursors: &[CursorRow],
        limit: i64,
    ) -> Result<Vec<VenueFill>, AppError>;

    /// The symbol's filters, `None` for an unknown symbol.
    async fn market(&self, symbol: &str) -> Result<Option<VenueMarket>, AppError>;

    /// The leverage of `account` on `symbol`, `None` before it traded it.
    async fn leverage(&self, account: Uuid, symbol: &str) -> Result<Option<u32>, AppError>;

    /// The futures balance (available plus locked) of `account`, minor units.
    async fn balance(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError>;

    /// The futures `available` of `account` (free collateral), minor units.
    async fn free(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError>;

    /// The unrealized PnL of every position of `account` at the marks, minor units.
    async fn unrealized(&self, account: Uuid) -> Result<i128, AppError>;

    /// The net position of `account` on `symbol`, signed.
    async fn position(&self, account: Uuid, symbol: &str) -> Result<Decimal, AppError>;

    /// The balance of the wallet's funds account `copy:<walletId>`, minor units.
    async fn funds(&self, tx: &mut Tx<'_>, wallet: Uuid, asset: Uuid) -> Result<i128, AppError>;

    /// Moves `amount` from `copy:<walletId>` to the wallet's futures `available`, keyed `key`
    /// (LED-20). The caller checked [`MirrorVenue::funds`] first.
    async fn fund(
        &self,
        tx: &mut Tx<'_>,
        wallet: Uuid,
        asset: Uuid,
        amount: i128,
        key: &str,
    ) -> Result<(), AppError>;

    /// When the wallet's futures account holds no position and no open order, moves its
    /// `available` back to `copy:<walletId>`, keyed `key`.
    async fn sweep(&self, wallet: Uuid, asset: Uuid, key: &str) -> Result<(), AppError>;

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

/// The mirroring engine of one process.
pub struct MirrorEngine {
    db: Db,
    clock: Arc<dyn Clock>,
    cases: Arc<UseCases>,
    venue: Arc<dyn MirrorVenue>,
    /// `COPY_MAX_SLIPPAGE_BPS` of the config: the cap of a portfolio that sets none (CPY-74).
    default_slippage_bps: u32,
    /// The wake queue of each copy wallet with a running task.
    queues: Mutex<HashMap<Uuid, mpsc::Sender<()>>>,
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
        Self {
            db,
            clock,
            cases,
            venue,
            default_slippage_bps,
            queues: Mutex::new(HashMap::new()),
        }
    }

    /// The fan-out loop and the housekeeping loop; the copier tasks start from them.
    pub fn tasks(self: &Arc<Self>) -> Vec<BackgroundTask> {
        let fan = Arc::clone(self);
        let house = Arc::clone(self);
        vec![
            Box::pin(async move { fan.run_fan_out().await }),
            Box::pin(async move { house.run_housekeeping().await }),
        ]
    }

    async fn run_fan_out(self: Arc<Self>) {
        loop {
            if let Err(e) = self.fan_out_pass().await {
                tracing::warn!(err = %e, "copy mirroring: fan-out pass failed");
            }
            tokio::time::sleep(POLL).await;
        }
    }

    async fn run_housekeeping(self: Arc<Self>) {
        loop {
            tokio::time::sleep(HOUSEKEEPING).await;
            if let Err(e) = self.housekeep().await {
                tracing::warn!(err = %e, "copy mirroring: housekeeping failed");
            }
            match mirrors::wallets_with_pending(self.db.conn(), PASS_LIMIT).await {
                Ok(wallets) => wallets.into_iter().for_each(|w| self.wake(w)),
                Err(e) => tracing::warn!(err = %e, "copy mirroring: recovery pass failed"),
            }
        }
    }

    /// One fan-out of every mirrored portfolio, each on its own task: a slow portfolio never
    /// holds up another (CPY-25).
    async fn fan_out_pass(self: &Arc<Self>) -> Result<(), AppError> {
        let portfolios = mirrors::mirrored_portfolios(self.db.conn()).await?;
        let mut set = tokio::task::JoinSet::new();
        for p in portfolios {
            let engine = Arc::clone(self);
            set.spawn(async move {
                let slippage = engine.slippage_of(p.max_slippage_bps);
                match engine.fan_out(p.id, &p.allowed_symbols, slippage).await {
                    Ok(wallets) => wallets.into_iter().for_each(|w| engine.wake(w)),
                    Err(e) => {
                        tracing::warn!(portfolio = %p.id, err = %e, "copy mirroring: fan-out failed");
                    }
                }
            });
        }
        while set.join_next().await.is_some() {}
        Ok(())
    }

    /// The slippage cap of a portfolio: its own, else the config's (CPY-74).
    fn slippage_of(&self, own: Option<i32>) -> u32 {
        own.and_then(|b| u32::try_from(b).ok())
            .unwrap_or(self.default_slippage_bps)
            .clamp(mirror::MIN_SLIPPAGE_BPS, mirror::MAX_SLIPPAGE_BPS)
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
        let mut cursors = mirrors::cursors(tx.conn(), portfolio).await?;
        let fills = self
            .venue
            .lead_fills(portfolio, &cursors, FILL_BATCH)
            .await?;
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
            let key = fill.key();
            woken.extend(
                mirrors::fan_out(
                    tx.conn(),
                    &FanOut {
                        portfolio_id: portfolio,
                        lead_fill_key: &key,
                        symbol: &fill.symbol,
                        lead_side: fill.side.as_str(),
                        lead_quantity: &text(fill.quantity),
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
            let cursor = CursorRow {
                shard: fill.shard,
                last_seq: fill.seq,
                last_event_index: fill.event_index,
            };
            mirrors::set_cursor(tx.conn(), portfolio, cursor, now).await?;
            match cursors.iter_mut().find(|c| c.shard == fill.shard) {
                Some(c) => *c = cursor,
                None => cursors.push(cursor),
            }
        }
        tx.commit().await?;
        woken.sort_unstable();
        woken.dedup();
        Ok(woken)
    }

    /// Wakes the copier task of `wallet`, starting it when none runs. Never waits (CPY-23).
    fn wake(self: &Arc<Self>, wallet: Uuid) {
        let Ok(mut queues) = self.queues.lock() else {
            return;
        };
        if let Some(sender) = queues.get(&wallet) {
            match sender.try_send(()) {
                Ok(()) | Err(mpsc::error::TrySendError::Full(())) => return,
                Err(mpsc::error::TrySendError::Closed(())) => {
                    queues.remove(&wallet);
                }
            }
        }
        let (sender, receiver) = mpsc::channel(QUEUE_CAPACITY);
        let _ = sender.try_send(());
        queues.insert(wallet, sender);
        let engine = Arc::clone(self);
        tokio::spawn(async move { engine.copier(wallet, receiver).await });
    }

    /// The task of one copy wallet: works its pending copies on each wake until idle.
    async fn copier(self: Arc<Self>, wallet: Uuid, mut wakes: mpsc::Receiver<()>) {
        while let Ok(Some(())) = tokio::time::timeout(IDLE, wakes.recv()).await {
            loop {
                match self.work(wallet).await {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(e) => {
                        tracing::warn!(wallet = %wallet, err = %e, "copy mirroring: copier failed");
                        break;
                    }
                }
            }
        }
        drop(wakes);
        if let Ok(mut queues) = self.queues.lock()
            && queues.get(&wallet).is_some_and(mpsc::Sender::is_closed)
        {
            queues.remove(&wallet);
        }
    }

    /// Works the oldest pending copy of `wallet` (CPY-21..CPY-23); `true` when there may be more.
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
        match self.copy(&mut tx, &state, &row).await {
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
        self.after_copy(&state, &row).await;
        Ok(true)
    }

    /// Records the outcome of a copy, or counts a retry of a server error.
    async fn record(
        &self,
        row: &MirrorRow,
        outcome: Result<Outcome<'static>, AppError>,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        match outcome {
            Ok(o) => mirrors::finish(self.db.conn(), row.id, &o, now).await?,
            Err(e) if e.is_server_error() && row.attempts + 1 < MAX_ATTEMPTS => {
                mirrors::retry(self.db.conn(), row.id, &described(&e), now).await?;
            }
            Err(e) => {
                let o = Outcome {
                    status: "failed",
                    reduce_quantity: None,
                    reduce_order_id: None,
                    open_quantity: None,
                    open_order_id: None,
                    error: Some(described(&e)),
                };
                mirrors::finish(self.db.conn(), row.id, &o, now).await?;
            }
        }
        Ok(())
    }

    /// Sizes a copy and, for its opening part, moves the margin from the wallet's funds after
    /// checking they hold it (CPY-21), on the wallet's transaction.
    async fn copy(
        &self,
        tx: &mut Tx<'_>,
        state: &WalletState,
        row: &MirrorRow,
    ) -> Result<Prepared, AppError> {
        let Some(market) = self.venue.market(&row.symbol).await? else {
            return Ok(Prepared::Done(failed(
                "UNKNOWN_SYMBOL: no such perp symbol",
            )));
        };
        if market.settle_asset_id != state.asset_id {
            return Ok(Prepared::Done(failed(
                "COPY_ASSET_MISMATCH: the symbol settles in another asset",
            )));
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
        let funds = self.venue.funds(tx, state.id, state.asset_id).await?;
        let account = self.venue.balance(state.id, state.asset_id).await?;
        let copier = Copier {
            mode: CopyMode::parse(&row.mode).unwrap_or(CopyMode::FixedRatio),
            fixed_margin: row.fixed_margin,
            leverage: u32::try_from(row.leverage).unwrap_or(0),
            take_profit_bps: u32::try_from(row.take_profit_bps).unwrap_or(0),
            stop_loss_bps: u32::try_from(row.stop_loss_bps).unwrap_or(0),
            position: self.venue.position(state.id, &row.symbol).await?,
            equity: funds + account,
        };
        let plan = mirror::plan(&fill, &copier, &market.rules);
        let mut job = Job {
            plan,
            open_skip: None,
            set_leverage: None,
        };
        if let Ok(Some(open)) = plan.open {
            let free = self.venue.free(state.id, state.asset_id).await?;
            let shortfall = open.margin - free;
            if shortfall > 0 {
                // a ledger system account may go below zero; a copy wallet must not
                if funds < shortfall {
                    job.open_skip = Some("skipped_margin");
                } else {
                    let key = format!("copy-margin:{}:{}", state.id, row.lead_fill_key);
                    self.venue
                        .fund(tx, state.id, state.asset_id, shortfall, &key)
                        .await?;
                }
            }
            let closes = plan
                .reduce
                .is_some_and(|r| r.quantity >= copier.position.abs());
            if job.open_skip.is_none() && (copier.position.is_zero() || closes) {
                job.set_leverage = Some(open.leverage);
            }
        }
        if plan.reduce.is_none() {
            match (plan.open, job.open_skip) {
                (Ok(None), _) => {
                    return Ok(Prepared::Done(Outcome {
                        status: "placed",
                        reduce_quantity: None,
                        reduce_order_id: None,
                        open_quantity: None,
                        open_order_id: None,
                        error: Some("nothing to copy: the copy holds no position".to_owned()),
                    }));
                }
                (Err(skip), _) => return Ok(Prepared::Done(skipped(skip))),
                (Ok(Some(_)), Some(status)) => return Ok(Prepared::Done(skip_status(status))),
                (Ok(Some(_)), None) => {}
            }
        }
        Ok(Prepared::Place(job))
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
        match (plan.open, job.open_skip) {
            (Ok(Some(open)), None) => {
                if let Some(leverage) = job.set_leverage {
                    let key = format!("copy-leverage:{}:{}", row.wallet_id, row.lead_fill_key);
                    if let Err(e) = self
                        .venue
                        .set_leverage(row.wallet_id, &row.symbol, leverage, &key)
                        .await
                    {
                        outcome.error = Some(described(&e));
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

    /// After a copy: the wallet's free futures funds return to its funds account once it holds
    /// nothing, and the max loss stop is checked (CPY-13). Errors are logged: the next pass
    /// retries.
    async fn after_copy(&self, state: &WalletState, row: &MirrorRow) {
        let key = format!("copy-sweep:{}:{}", state.id, row.lead_fill_key);
        if let Err(e) = self.venue.sweep(state.id, state.asset_id, &key).await {
            tracing::warn!(wallet = %state.id, err = %e, "copy mirroring: sweep failed");
        }
        if let Err(e) = self.check_max_loss(state).await {
            tracing::warn!(wallet = %state.id, err = %e, "copy mirroring: max loss check failed");
        }
    }

    /// Stops a wallet whose equity fell by its max loss (CPY-13): it is no longer mirrored and
    /// its positions close at market.
    async fn check_max_loss(&self, state: &WalletState) -> Result<(), AppError> {
        let bps = u32::try_from(state.max_loss_bps).unwrap_or(0);
        if bps == 0 {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        let funds = self.venue.funds(&mut tx, state.id, state.asset_id).await?;
        tx.commit().await?;
        let equity = funds
            + self.venue.balance(state.id, state.asset_id).await?
            + self.venue.unrealized(state.id).await?;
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

    /// The max loss stop of every active wallet that sets one, and the closing of `unfollowing`
    /// and `detached` wallets that no longer hold a position (CPY-13, CPY-18). One wallet's error
    /// is logged and the others go on.
    pub async fn housekeep(&self) -> Result<(), AppError> {
        for state in mirrors::wallets_in(self.db.conn(), "active", true, PASS_LIMIT).await? {
            if let Err(e) = self.check_max_loss(&state).await {
                tracing::warn!(wallet = %state.id, err = %e, "copy mirroring: max loss check failed");
            }
        }
        for status in [WalletStatus::Unfollowing, WalletStatus::Detached] {
            for state in
                mirrors::wallets_in(self.db.conn(), status.as_str(), false, PASS_LIMIT).await?
            {
                if let Err(e) = self.close_when_flat(&state, status).await {
                    tracing::warn!(wallet = %state.id, err = %e, "copy mirroring: close failed");
                }
            }
        }
        Ok(())
    }

    /// Closes a wallet waiting for its last position once it holds none, through
    /// `unfollowLeadTrader` so the profit share and the refund run as at unfollow (CPY-18).
    async fn close_when_flat(
        &self,
        state: &WalletState,
        status: WalletStatus,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let open = self
            .cases
            .accounts
            .open_positions(&mut tx, state.id)
            .await?;
        tx.commit().await?;
        if open > 0 {
            return Ok(());
        }
        self.cases
            .unfollow_lead_trader(UnfollowLeadTraderInput {
                copier_id: state.copier_id,
                portfolio_id: state.portfolio_id,
                close_positions: state
                    .close_positions
                    .unwrap_or(status == WalletStatus::Unfollowing),
            })
            .await?;
        Ok(())
    }
}

/// A sized copy ready to place.
#[derive(Debug, Clone, Copy)]
struct Job {
    plan: Plan,
    /// The opening part skipped (`skipped_margin`) after sizing.
    open_skip: Option<&'static str>,
    /// The leverage to set before opening from flat.
    set_leverage: Option<u32>,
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
