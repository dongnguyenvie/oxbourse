//! `adminListFuturesPositions` (XAD-32): open positions by margin ratio, the nearest to liquidation
//! first (RSK-3, RSK-20), each under its margin type (RSK-51).

use std::collections::BTreeMap;
use std::str::FromStr;

use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::{FuturesPosition, UseCases};
use crate::domain::{MarginType, Market};
use crate::infra;

/// Open positions scanned per request; the ranking is by margin ratio, computed at the mark.
const SCAN_LIMIT: i64 = 5000;

/// One open position of a member with its figures at the mark.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminFuturesPositions {
    pub member_id: Uuid,
    pub position: FuturesPosition,
}

/// The place after the last row of a page in the ranking.
#[derive(Serialize, Deserialize)]
struct RankCursor {
    next: usize,
}

impl UseCases {
    /// Open positions (size ≠ 0) ranked by margin ratio, highest first; positions with no mark
    /// rank last. `after` is the opaque cursor of the previous page.
    ///
    /// # Errors
    /// `INVALID_CURSOR`, `UNKNOWN_SYMBOL` for a position of a market that is gone, a database
    /// error.
    pub async fn admin_futures_positions(
        &self,
        symbol: Option<&str>,
        input: &PageInput,
    ) -> Result<Page<AdminFuturesPositions>, AppError> {
        let start = input
            .after()
            .map(paging::decode::<RankCursor>)
            .transpose()?
            .map_or(0, |c| c.next);
        let rows = infra::open_positions(self.db.conn(), symbol, SCAN_LIMIT).await?;
        let cross = infra::margin_type::cross_holders(self.db.conn(), symbol).await?;
        let mut markets: BTreeMap<String, (Market, Option<u64>)> = BTreeMap::new();
        let mut ranked: Vec<(Option<Decimal>, AdminFuturesPositions)> =
            Vec::with_capacity(rows.len());
        for row in rows {
            if !markets.contains_key(&row.symbol) {
                let market = self.market(&row.symbol).await?;
                let mark = self.mark_ticks(&market).await?;
                markets.insert(row.symbol.clone(), (market, mark));
            }
            let Some((market, mark)) = markets.get(&row.symbol) else {
                continue;
            };
            let position = position_of(&row)?;
            let figures = match mark {
                Some(m) => Some(self.risk.figures(&risk_spec(market)?, &position, *m)?),
                None => None,
            };
            let view = FuturesPosition::of(market, &position, *mark, figures, row.updated_at)
                .on_side(super::hedge::order_side(&row.position_side)?)
                // a cross position has no liquidation price of its own (RSK-51, XAD-32)
                .with_margin_type(MarginType::of(
                    cross.contains(&(row.member_id, row.symbol.clone())),
                ));
            let ratio = view
                .margin_ratio
                .as_deref()
                .and_then(|r| Decimal::from_str(r).ok());
            ranked.push((
                ratio,
                AdminFuturesPositions {
                    member_id: row.member_id,
                    position: view,
                },
            ));
        }
        ranked.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.member_id.cmp(&b.1.member_id))
                .then_with(|| a.1.position.symbol.cmp(&b.1.position.symbol))
        });
        let window: Vec<(usize, AdminFuturesPositions)> = ranked
            .into_iter()
            .map(|(_, p)| p)
            .enumerate()
            .skip(start)
            .take(input.fetch_limit())
            .collect();
        let page = paging::build(window, input, |(i, _)| RankCursor { next: i + 1 })?;
        Ok(Page {
            data: page.data.into_iter().map(|(_, p)| p).collect(),
            page_info: page.page_info,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminListFuturesPositions rules (XAD-32)"]
    fn admin_futures_positions_rules() {}
}
