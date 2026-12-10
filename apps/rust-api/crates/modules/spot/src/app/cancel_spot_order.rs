use crate::domain::errors;
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{SpotOrder, UseCases};
use crate::domain::{ANSWER_TIMEOUT, EngineEvent, OrderStatus, Outcome};
use crate::infra;

/// What `cancelSpotOrder` returns: the order, and whether the engine answered within the timeout
/// (else 202 with the order to poll, XAP-5).
#[derive(Debug, Clone, PartialEq)]
pub struct CancelSpotOrder {
    pub order: SpotOrder,
    pub answered: bool,
}

impl UseCases {
    /// Cancels one open order of the member (SPT-8, SPT-9: allowed on a halted market): a cancel
    /// command on the order's shard, then the wait for its answer. A filled, cancelled or unknown
    /// order, or a cancel the engine refuses (`CancelRejected`) → `ORDER_NOT_OPEN`.
    ///
    /// # Errors
    /// `ORDER_NOT_OPEN`, `ENGINE_UNAVAILABLE`, a database error.
    pub async fn cancel_spot_order(
        &self,
        member_id: Uuid,
        order_id: i64,
    ) -> Result<CancelSpotOrder, AppError> {
        let row = infra::order(self.db.conn(), member_id, order_id)
            .await?
            .ok_or_else(errors::order_not_open)?;
        let order = SpotOrder::from(row.clone());
        if !order.status.is_open() {
            return Err(errors::order_not_open());
        }
        let shard = u32::try_from(row.shard).map_err(AppError::internal)?;
        let id = u64::try_from(order_id).map_err(AppError::internal)?;
        let matching = &self.engine.matching;
        let seq = matching.cancel(shard, &row.symbol, id, member_id).await?;
        let Some(batch) = matching.answer(shard, seq, ANSWER_TIMEOUT).await? else {
            return Ok(CancelSpotOrder {
                order,
                answered: false,
            });
        };
        let Outcome::Events(events) = batch.outcome else {
            return Err(errors::order_not_open());
        };
        for e in events {
            match e {
                EngineEvent::CancelRejected { order: o } if o == id => {
                    return Err(errors::order_not_open());
                }
                EngineEvent::Cancelled {
                    order: o, status, ..
                } if o == id => {
                    return Ok(CancelSpotOrder {
                        order: SpotOrder {
                            status,
                            updated_at: self.clock.now(),
                            ..order
                        },
                        answered: true,
                    });
                }
                _ => {}
            }
        }
        Ok(CancelSpotOrder {
            order: SpotOrder {
                status: OrderStatus::Canceled,
                ..order
            },
            answered: true,
        })
    }
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`spot_orders_are_cancelled_and_their_trades_listed`, OXB-15.37, SPT-7, ENG-442).
