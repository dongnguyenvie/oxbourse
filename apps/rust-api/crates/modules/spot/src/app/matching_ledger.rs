//! The spot side of the ledger-writer (SPT-7, SPT-27, LED-13, LED-22): [`SpotDecoder`] turns one
//! record of `evt.spot.<shard>` into what it asks of the ledger, and [`run_spot_writers`] runs one
//! [`LedgerWriter`] per spot shard.
//!
//! A `Trade` is one balanced entry: the buyer's quote and the seller's base are captured from the
//! holds of their orders (`spot:order:<orderId>`, SPT-11), each side receives the other asset less
//! its fee, and the fees go to the `fees` account. Accounts take the asset, book and wallet of the
//! holds, so the decoder needs no market table. An order that leaves the engine (`OrderCancelled`,
//! `OrderDone`, `OrderRejected`) releases what its hold has left.

use std::sync::Arc;
use std::time::Duration;

use oxb_engine_matching::codec;
use oxb_engine_matching::{Asset, Event, OrderId, Outcome, RejectReason, Side, Trade};
use oxb_infra_eventlog::Subject;
use oxb_kernel_core::AppError;
use oxb_mod_ledger_port::{
    Amount, EngineAccount, EngineEntry, EngineOp, EnginePosting, EntryKind, EventDecoder, Owner,
    Side as Posting, SubBalance, Uuid,
};

use super::matching_service::SPOT_ENGINE;

/// The system account spot fees go to (LED-1, SPT-6).
pub const FEES_ACCOUNT: &str = "fees";

/// Wait before a stopped writer starts again from its cursor (SPT-27).
pub const WRITER_RETRY: Duration = Duration::from_secs(5);

/// The hold reference of a spot order (SPT-11): the one definition of `oxb_mod_spot`, on the
/// engine's order id.
#[must_use]
pub fn hold_reference(order: OrderId) -> String {
    crate::domain::hold_reference(order.0)
}

/// The spot engine's [`EventDecoder`].
#[derive(Debug, Clone, Copy, Default)]
pub struct SpotDecoder;

impl EventDecoder for SpotDecoder {
    fn ops(&self, payload: &[u8]) -> Result<Vec<EngineOp>, AppError> {
        let batch = codec::decode_batch(payload).map_err(AppError::internal)?;
        let Outcome::Events(events) = batch.outcome else {
            // No book ran: an `Open`, or a command the spot projector rejects (SPT-13).
            return Ok(Vec::new());
        };
        let mut ops = Vec::new();
        for event in &events {
            match event {
                Event::Trade(t) => ops.push(EngineOp::Post(trade_entry(t)?)),
                // The id is resting already: the hold of that reference is the resting order's.
                Event::OrderRejected {
                    reason: RejectReason::DuplicateOrder,
                    ..
                } => {}
                Event::OrderCancelled { id, .. }
                | Event::OrderDone { id, .. }
                | Event::OrderRejected { id, .. } => {
                    ops.push(EngineOp::Release(hold_reference(*id)));
                }
                Event::OrderAccepted(_)
                | Event::OrderRested { .. }
                | Event::CancelRejected { .. } => {}
            }
        }
        Ok(ops)
    }
}

fn amount(minor: u128) -> Result<Amount, AppError> {
    i128::try_from(minor)
        .map(Amount::from_minor)
        .map_err(|_| AppError::internal("spot trade amount overflows the ledger"))
}

/// The entry of one fill (SPT-7): balanced per asset, as both holds and the fees account see it.
///
/// # Errors
/// A fee above what its side receives, or an amount beyond `i128`: the writer stops (LED-22).
pub fn trade_entry(t: &Trade) -> Result<EngineEntry, AppError> {
    let (buy_order, buyer, sell_order, seller, buyer_fee, seller_fee) = match t.taker_side {
        Side::Buy => (
            t.taker_order,
            t.taker_member,
            t.maker_order,
            t.maker_member,
            t.taker_fee,
            t.maker_fee,
        ),
        Side::Sell => (
            t.maker_order,
            t.maker_member,
            t.taker_order,
            t.taker_member,
            t.maker_fee,
            t.taker_fee,
        ),
    };
    let buy_hold = hold_reference(buy_order);
    let sell_hold = hold_reference(sell_order);
    // A base amount sits beside the seller's hold (base), a quote amount beside the buyer's.
    let beside = |asset: Asset| match asset {
        Asset::Base => sell_hold.clone(),
        Asset::Quote => buy_hold.clone(),
    };
    let fee_of = |fee: oxb_engine_matching::Fee, receives: Asset| {
        if fee.amount > 0 && fee.asset != receives {
            return Err(AppError::internal(
                "a spot fee is not in the asset its side receives",
            ));
        }
        Ok(fee.amount)
    };
    let buyer_fee_minor = fee_of(buyer_fee, Asset::Base)?;
    let seller_fee_minor = fee_of(seller_fee, Asset::Quote)?;
    let buyer_gets = t
        .base
        .checked_sub(buyer_fee_minor)
        .ok_or_else(|| AppError::internal("the buyer's fee is above the base received"))?;
    let seller_gets = t
        .quote
        .checked_sub(seller_fee_minor)
        .ok_or_else(|| AppError::internal("the seller's fee is above the quote received"))?;

    let mut postings = Vec::with_capacity(6);
    let mut push = |account: EngineAccount, side: Posting, minor: u128| -> Result<(), AppError> {
        if minor > 0 {
            postings.push(EnginePosting {
                account,
                side,
                amount: amount(minor)?,
            });
        }
        Ok(())
    };
    let member = |id: u128| Owner::Member(Uuid::from_u128(id));
    let available = |hold: String, owner: Owner| EngineAccount::BesideHold {
        hold,
        owner,
        sub_balance: SubBalance::Available,
    };
    let fees = || Owner::System(FEES_ACCOUNT.to_owned());
    // Quote: from the buyer's hold to the seller and the fees account.
    push(
        EngineAccount::Hold(buy_hold.clone()),
        Posting::Debit,
        t.quote,
    )?;
    push(
        available(beside(Asset::Quote), member(seller.0)),
        Posting::Credit,
        seller_gets,
    )?;
    push(
        available(beside(Asset::Quote), fees()),
        Posting::Credit,
        seller_fee_minor,
    )?;
    // Base: from the seller's hold to the buyer and the fees account.
    push(
        EngineAccount::Hold(sell_hold.clone()),
        Posting::Debit,
        t.base,
    )?;
    push(
        available(beside(Asset::Base), member(buyer.0)),
        Posting::Credit,
        buyer_gets,
    )?;
    push(
        available(beside(Asset::Base), fees()),
        Posting::Credit,
        buyer_fee_minor,
    )?;
    Ok(EngineEntry {
        kind: EntryKind::Trade,
        reference: Some(format!(
            "spot:trade:{}:{}",
            t.taker_order.0, t.maker_order.0
        )),
        postings,
    })
}

/// One ledger-writer, as the process wires it (ENG-583): `oxb_app` implements it over
/// `oxb_mod_ledger::LedgerWriter`, which reads `subject` and decodes with `decoder`.
#[async_trait::async_trait]
pub trait SpotWriter: Send + Sync {
    /// Runs the writer of `subject` until the log closes or an event is refused (LED-22).
    async fn run(&self, subject: Subject, decoder: Arc<dyn EventDecoder>) -> Result<(), AppError>;
}

/// One writer per spot shard of `shards` (SPT-27). A writer that stops (a refused or
/// undecodable event, a log or database error) logs it and starts again from its cursor after
/// [`WRITER_RETRY`], so no event is ever skipped; runs until the future is dropped.
pub async fn run_spot_writers(
    writer: Arc<dyn SpotWriter>,
    shards: impl IntoIterator<Item = u32>,
) -> Result<(), AppError> {
    let decoder: Arc<dyn EventDecoder> = Arc::new(SpotDecoder);
    let mut tasks = tokio::task::JoinSet::new();
    for shard in shards {
        let subject = Subject::evt(SPOT_ENGINE, shard).map_err(AppError::internal)?;
        let (writer, decoder) = (Arc::clone(&writer), Arc::clone(&decoder));
        tasks.spawn(async move {
            loop {
                match writer.run(subject.clone(), Arc::clone(&decoder)).await {
                    Ok(()) => tracing::warn!(subject = %subject, "ledger-writer: log ended, reading again"),
                    Err(e) => tracing::error!(subject = %subject, error = %e, "ledger-writer: stopped; starting again from its cursor"),
                }
                tokio::time::sleep(WRITER_RETRY).await;
            }
        });
    }
    tracing::info!(writers = tasks.len(), "spot: ledger-writers started");
    // A writer task only ends by a panic.
    if let Some(Err(e)) = tasks.join_next().await {
        return Err(AppError::internal(e));
    }
    std::future::pending().await
}
