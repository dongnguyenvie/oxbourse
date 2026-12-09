//! [`Projector`]: the order and trade tables from the engine events of one shard (SPT-13). It
//! reads `evt.spot.<shard>` ([`Matching::answers`]) after its stored cursor and applies each record in one transaction
//! that moves the cursor, under the cursor's row lock: any number of worker processes may run it,
//! each record is applied once, in order.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use uuid::Uuid;

use super::gateway::market_of;
use super::{Funds, Matching, Notify};
use crate::domain::{
    Answer, Asset, ENGINE_UNAVAILABLE, EngineEvent, Market, Outcome, bookless_reason, release_key,
};
use crate::infra::{self, NewTrade};

/// Wait before reading again after an error or the end of a reader.
const RETRY: Duration = Duration::from_secs(1);

/// The projector of one shard.
pub struct Projector {
    db: Db,
    clock: Arc<dyn Clock>,
    matching: Arc<dyn Matching>,
    funds: Arc<dyn Funds>,
    notify: Arc<dyn Notify>,
    shard: u32,
}

/// What one record asks for, after the cursor check.
enum Step {
    Applied,
    /// Another process applied it already.
    Skipped,
    /// The cursor is not right before the record: read again from the cursor.
    Behind,
}

fn id_of(order: u64) -> Result<i64, AppError> {
    i64::try_from(order).map_err(AppError::internal)
}

impl Projector {
    /// The projector of `shard`.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        matching: Arc<dyn Matching>,
        funds: Arc<dyn Funds>,
        notify: Arc<dyn Notify>,
        shard: u32,
    ) -> Self {
        Self {
            db,
            clock,
            matching,
            funds,
            notify,
            shard,
        }
    }

    /// Runs until the task is aborted; an error is logged and the read starts again from the
    /// stored cursor.
    pub async fn run(self) {
        loop {
            if let Err(e) = self.pass().await {
                tracing::warn!(shard = self.shard, error = %e, "spot projector: retrying");
            }
            tokio::time::sleep(RETRY).await;
        }
    }

    async fn pass(&self) -> Result<(), AppError> {
        let shard = i32::try_from(self.shard).map_err(AppError::internal)?;
        let from = infra::cursor(self.db.conn(), shard).await?;
        let from = u64::try_from(from).map_err(AppError::internal)? + 1;
        let mut answers = self.matching.answers(self.shard, from).await?;
        while let Some(answer) = answers.next().await {
            match self.apply(shard, &answer?).await? {
                Step::Applied | Step::Skipped => {}
                Step::Behind => return Ok(()),
            }
        }
        Ok(())
    }

    async fn apply(&self, shard: i32, answer: &Answer) -> Result<Step, AppError> {
        let seq = i64::try_from(answer.seq).map_err(AppError::internal)?;
        let mut tx = self.db.begin().await?;
        let last = infra::lock_cursor(&mut tx, shard).await?;
        if last >= seq {
            return Ok(Step::Skipped);
        }
        if last != seq - 1 {
            return Ok(Step::Behind);
        }
        let touched = self.project(&mut tx, shard, seq, answer).await?;
        infra::set_cursor(&mut tx, shard, seq, self.clock.now()).await?;
        tx.commit().await?;
        self.announce(touched).await;
        Ok(Step::Applied)
    }

    /// Tells each member whose orders, trades or balances a committed record moved (SPT-29):
    /// the frames carry no figures, the client reads the lists again. A failure is logged only.
    async fn announce(&self, touched: Touched) {
        if touched.is_empty() {
            return;
        }
        let ids: Vec<i64> = touched.orders.iter().copied().collect();
        let owners = match infra::order_owners(self.db.conn(), &ids).await {
            Ok(rows) => rows,
            Err(e) => {
                tracing::warn!(error = %e, "spot projector: order owners");
                return;
            }
        };
        let mut frames: BTreeMap<Uuid, BTreeMap<&'static str, BTreeSet<String>>> = BTreeMap::new();
        for (member, symbol) in owners {
            let kinds = frames.entry(member).or_default();
            kinds.entry("orders").or_default().insert(symbol.clone());
            kinds.entry("balances").or_default().insert(symbol);
        }
        for (member, symbol) in touched.fills {
            let kinds = frames.entry(member).or_default();
            kinds.entry("trades").or_default().insert(symbol.clone());
            kinds.entry("balances").or_default().insert(symbol);
        }
        for (member, kinds) in frames {
            for (kind, symbols) in kinds {
                let data = serde_json::json!({ "symbols": symbols });
                if let Err(e) = self.notify.send(member, kind, data).await {
                    tracing::warn!(error = %e, kind, "spot projector: realtime frame");
                }
            }
        }
    }

    async fn project(
        &self,
        tx: &mut Tx<'_>,
        shard: i32,
        seq: i64,
        answer: &Answer,
    ) -> Result<Touched, AppError> {
        let mut touched = Touched::default();
        let now = self.clock.now();
        let events = match &answer.outcome {
            Outcome::Events(events) => events,
            Outcome::UnknownSymbol | Outcome::Malformed => {
                // a place command that reached no book: no engine event closes its hold. An order
                // whose `command_seq` is not stored yet is the sweep's (SPT-14).
                let reason = bookless_reason(&answer.outcome).unwrap_or(ENGINE_UNAVAILABLE);
                if let Some(id) = infra::pending_by_command(tx, shard, seq).await? {
                    touched.orders.insert(id);
                    reject_and_release(&*self.funds, tx, id, reason, now).await?;
                }
                return Ok(touched);
            }
            Outcome::Open => return Ok(touched),
        };
        let Some(symbol) = answer.symbol.as_deref() else {
            return Ok(touched);
        };
        let Some(row) = infra::market(tx.conn(), symbol).await? else {
            return Err(AppError::internal(format!(
                "spot projector: no market {symbol}"
            )));
        };
        let market = market_of(&row)?;
        let fee = |(asset, amount): (Asset, u128)| match asset {
            Asset::Base => (
                Market::units(amount, market.base_scale).to_string(),
                market.base_asset_id,
            ),
            Asset::Quote => (
                Market::units(amount, market.quote_scale).to_string(),
                market.quote_asset_id,
            ),
        };
        for (index, event) in events.iter().enumerate() {
            match *event {
                EngineEvent::Accepted { order } => {
                    touched.orders.insert(id_of(order)?);
                    infra::accept(tx, id_of(order)?, shard, seq, now).await?;
                }
                EngineEvent::Rejected { order, reason } => {
                    touched.orders.insert(id_of(order)?);
                    // An order the sweep already rejected and released (a place command stored
                    // after its deadline, `deadline_passed`, SPT-14) is not open: no-op.
                    infra::close(tx, id_of(order)?, "rejected", Some(reason), now).await?;
                }
                EngineEvent::Fill(f) => {
                    touched.orders.insert(id_of(f.maker_order)?);
                    touched.orders.insert(id_of(f.taker_order)?);
                    touched
                        .fills
                        .insert((f.maker_member, market.symbol.clone()));
                    touched
                        .fills
                        .insert((f.taker_member, market.symbol.clone()));
                    let (maker_fee, maker_fee_asset_id) = fee(f.maker_fee);
                    let (taker_fee, taker_fee_asset_id) = fee(f.taker_fee);
                    infra::trade(
                        tx,
                        &NewTrade {
                            shard,
                            seq,
                            event_index: i32::try_from(index).map_err(AppError::internal)?,
                            symbol: &market.symbol,
                            maker_order_id: id_of(f.maker_order)?,
                            taker_order_id: id_of(f.taker_order)?,
                            maker_member_id: f.maker_member,
                            taker_member_id: f.taker_member,
                            taker_side: f.taker_side.as_str(),
                            price: market.price(f.ticks).to_string(),
                            quantity: market.quantity(f.lots).to_string(),
                            quote_quantity: Market::units(f.quote, market.quote_scale).to_string(),
                            maker_fee,
                            maker_fee_asset_id,
                            taker_fee,
                            taker_fee_asset_id,
                            now,
                        },
                    )
                    .await?;
                }
                EngineEvent::Rested { order } => {
                    touched.orders.insert(id_of(order)?);
                    infra::rest(tx, id_of(order)?, now).await?;
                }
                EngineEvent::Cancelled { order, status, .. } => {
                    touched.orders.insert(id_of(order)?);
                    infra::close(tx, id_of(order)?, status.as_str(), None, now).await?;
                }
                EngineEvent::Done { order } => {
                    touched.orders.insert(id_of(order)?);
                    infra::close(tx, id_of(order)?, "filled", None, now).await?;
                }
                EngineEvent::CancelRejected { .. } => {}
            }
        }
        Ok(touched)
    }
}

/// Rejects `id` with `reason` when it is still `pending` and releases its hold, in `tx` (SPT-14):
/// the gateway, the projector and the sweep all end a bookless order here, and the second of them
/// finds it no longer `pending`.
pub(crate) async fn reject_and_release(
    funds: &dyn Funds,
    tx: &mut Tx<'_>,
    id: i64,
    reason: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<bool, AppError> {
    let Some(hold) = infra::reject_pending(tx, id, reason, now).await? else {
        return Ok(false);
    };
    if let Some(hold) = hold {
        let order = u64::try_from(id).map_err(AppError::internal)?;
        funds.release(tx, hold, &release_key(order)).await?;
    }
    Ok(true)
}

/// What one record moved: orders by id, and the members with a fill by symbol.
#[derive(Default)]
struct Touched {
    orders: BTreeSet<i64>,
    fills: BTreeSet<(Uuid, String)>,
}

impl Touched {
    fn is_empty(&self) -> bool {
        self.orders.is_empty() && self.fills.is_empty()
    }
}
