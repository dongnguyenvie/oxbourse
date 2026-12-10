use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::UseCases;
use crate::domain::{ANSWER_TIMEOUT, EngineEvent, Outcome};
use crate::infra;

/// What `cancelAllFuturesOrders` returns: the orders the engine cancelled, and whether every shard
/// answered within the timeout (XAP-5).
#[derive(Debug, Clone, PartialEq)]
pub struct CancelAllFuturesOrders {
    pub canceled_order_ids: Vec<i64>,
    pub answered: bool,
}

/// What `cancelAllFuturesOrders` takes.
#[derive(Debug, Clone, PartialEq)]
pub struct CancelAllFuturesOrdersInput {
    pub member_id: Uuid,
    /// One market, or every market where the member has open orders.
    pub symbol: Option<String>,
}

impl UseCases {
    /// Cancels every open order of the member on one market or on all (SPT-8, SPT-9): the
    /// untriggered ones at once (FUT-18), then one `CancelAll` command per market, cancelled in
    /// book order (SPT-7).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, `ENGINE_UNAVAILABLE`, a database error.
    pub async fn cancel_all_futures_orders(
        &self,
        input: CancelAllFuturesOrdersInput,
    ) -> Result<CancelAllFuturesOrders, AppError> {
        let symbols = match input.symbol {
            Some(symbol) => vec![self.market(&symbol).await?.symbol],
            None => infra::open_symbols(self.db.conn(), input.member_id).await?,
        };
        let mut out = CancelAllFuturesOrders {
            canceled_order_ids: Vec::new(),
            answered: true,
        };
        for symbol in symbols {
            out.canceled_order_ids.extend(
                self.cancel_all_untriggered(input.member_id, &symbol)
                    .await?,
            );
            let shard = self.shard_of(&symbol)?;
            let matching = &self.engine.matching;
            let seq = matching.cancel_all(shard, &symbol, input.member_id).await?;
            match matching.answer(shard, seq, ANSWER_TIMEOUT).await? {
                None => out.answered = false,
                Some(batch) => {
                    if let Outcome::Events(events) = batch.outcome {
                        for e in events {
                            if let EngineEvent::Cancelled { order, member, .. } = e
                                && member == input.member_id
                            {
                                out.canceled_order_ids
                                    .push(i64::try_from(order).map_err(AppError::internal)?);
                            }
                        }
                    }
                }
            }
        }
        Ok(out)
    }
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`futures_orders_are_placed_cancelled_and_their_margin_adjusted`, OXB-15.37, SPT-7, SPT-8, ENG-442).
