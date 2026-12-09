//! `oxb_mod_futures`'s risk service reads the perp books (RSK-8) from the market-data module
//! (ENG-581, ENG-583): the module's [`follow_board`] keeps a [`MarketBoard`] of
//! `evt.perp.<shard>`, read through `oxb_mod_marketdata_port::TickerReader`.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_eventlog::EventLog;
use oxb_kernel_core::AppError;
use oxb_mod_futures::app::mark_feed::{PerpBoard, Stop};
use oxb_mod_futures::app::risk_service::PERP_ENGINE;
use oxb_mod_marketdata::app::{MarketBoard, follow_board};
use oxb_mod_marketdata_port::{BookTicker, TickerReader};

/// A market-data board of the perp books as the futures module's [`PerpBoard`].
pub struct FuturesBoard {
    log: Arc<dyn EventLog>,
    board: MarketBoard,
}

impl FuturesBoard {
    /// An empty board over the engines' event log `log`.
    pub fn new(log: Arc<dyn EventLog>) -> Self {
        Self {
            log,
            board: MarketBoard::new(),
        }
    }
}

#[async_trait]
impl PerpBoard for FuturesBoard {
    fn ticker(&self, symbol: &str) -> Option<BookTicker> {
        TickerReader::ticker(&self.board, symbol)
    }

    async fn follow(&self, shard: u32, stop: Stop) -> Result<(), AppError> {
        follow_board(
            Arc::clone(&self.log),
            self.board.clone(),
            PERP_ENGINE,
            shard,
            1,
            stop,
        )
        .await
        .map_err(AppError::internal)
    }
}
