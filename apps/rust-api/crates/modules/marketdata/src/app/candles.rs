use oxb_kernel_core::{AppError, FieldError};

use super::UseCases;
use super::ports::SeriesQuery;
use crate::domain::{Candle, Interval, Kind, MAX_CANDLES, is_symbol};

/// What `candles` takes: a series and a window of open times (MKD-11).
#[derive(Debug, Clone)]
pub struct CandlesInput {
    pub symbol: String,
    pub interval: String,
    /// `index` or `market`; `None` is `market`.
    pub kind: Option<String>,
    /// Window start, ms since the Unix epoch, inclusive.
    pub from: i64,
    /// Window end, ms since the Unix epoch, exclusive.
    pub to: i64,
}

/// What `candles` returns.
#[derive(Debug, Clone, PartialEq)]
pub struct CandlesOutput {
    pub symbol: String,
    pub interval: Interval,
    pub kind: Kind,
    pub candles: Vec<Candle>,
}

impl UseCases {
    /// The candles of a symbol and interval whose open time is in `[from, to)`, oldest first
    /// (MKD-10, MKD-11). A window of more than [`MAX_CANDLES`] candles is refused.
    pub async fn candles(&self, input: CandlesInput) -> Result<CandlesOutput, AppError> {
        let mut bad = Vec::new();
        if !is_symbol(&input.symbol) {
            bad.push(FieldError::new("query.symbol", "1-32 of A-Z0-9"));
        }
        let interval = Interval::parse(&input.interval);
        if interval.is_none() {
            bad.push(FieldError::new(
                "query.interval",
                "one of 1m, 5m, 15m, 1h, 4h, 1d",
            ));
        }
        let kind = input
            .kind
            .as_deref()
            .map_or(Some(Kind::Market), Kind::parse);
        if kind.is_none() {
            bad.push(FieldError::new("query.kind", "index or market"));
        }
        if input.from < 0 || input.to <= input.from {
            bad.push(FieldError::new("query.to", "to must be after from"));
        }
        let (Some(interval), Some(kind), true) = (interval, kind, bad.is_empty()) else {
            return Err(AppError::validation(bad));
        };
        if (input.to - input.from) / interval.millis() > MAX_CANDLES {
            return Err(AppError::validation([FieldError::new(
                "query.to",
                format!("at most {MAX_CANDLES} candles per call"),
            )]));
        }
        let candles = self
            .repo
            .candles(
                self.db.conn(),
                &SeriesQuery {
                    kind,
                    symbol: &input.symbol,
                    interval,
                    from_ms: input.from,
                    to_ms: input.to,
                    limit: MAX_CANDLES,
                },
            )
            .await
            .map_err(AppError::internal)?;
        Ok(CandlesOutput {
            symbol: input.symbol,
            interval,
            kind,
            candles,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: candles rules (fill in with the use case)"]
    fn candles_rules() {}
}
