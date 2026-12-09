//! `oxb_mod_spot` and `oxb_mod_futures` read the public depth of their books (MKD-12, MKD-13,
//! FUT-20) from the market-data module (ENG-581, ENG-583): the module's feeds keep the views, a
//! snapshot is read through its port and mapped to the consumer's type. No task starts here.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_mod_futures::app::{Depth as FuturesDepthPort, GetFuturesDepth};
use oxb_mod_marketdata_port::{Book, DepthReader};
use oxb_mod_spot::app::{Depth, GetSpotDepth};

/// The market-data module's depth as the spot module's [`Depth`].
pub struct SpotDepth(Arc<dyn DepthReader>);

impl SpotDepth {
    /// The spot books of `depth`.
    pub fn new(depth: Arc<dyn DepthReader>) -> Self {
        Self(depth)
    }
}

#[async_trait]
impl Depth for SpotDepth {
    async fn snapshot(&self, symbol: &str) -> Result<Option<GetSpotDepth>, AppError> {
        Ok(self.0.depth(Book::Spot, symbol)?.map(|s| GetSpotDepth {
            last_update_id: s.last_update_id,
            bids: s.bids,
            asks: s.asks,
        }))
    }
}

/// The market-data module's depth of the perp books as the futures module's depth (FUT-20).
pub struct FuturesDepth(Arc<dyn DepthReader>);

impl FuturesDepth {
    /// The perp books of `depth`.
    pub fn new(depth: Arc<dyn DepthReader>) -> Self {
        Self(depth)
    }
}

#[async_trait]
impl FuturesDepthPort for FuturesDepth {
    async fn snapshot(&self, symbol: &str) -> Result<Option<GetFuturesDepth>, AppError> {
        Ok(self.0.depth(Book::Perp, symbol)?.map(|s| GetFuturesDepth {
            last_update_id: s.last_update_id,
            bids: s.bids,
            asks: s.asks,
        }))
    }
}
