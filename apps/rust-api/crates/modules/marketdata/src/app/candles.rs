use crate::domain::errors;
use oxb_infra_index::service::MAX_TS_MS;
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
                "one of 15s, 1m, 5m, 15m, 1h, 4h, 1d",
            ));
        }
        let kind = input
            .kind
            .as_deref()
            .map_or(Some(Kind::Market), Kind::parse);
        if kind.is_none() {
            bad.push(FieldError::new("query.kind", "index or market"));
        }
        if input.to <= input.from {
            bad.push(FieldError::new("query.to", "to must be after from"));
        }
        // MKD-11, MKD-27: past this range Postgres cannot make a timestamp of the bound.
        for (field, ms) in [("query.from", input.from), ("query.to", input.to)] {
            if !(0..=MAX_TS_MS).contains(&ms) {
                bad.push(FieldError::new(
                    field,
                    format!("ms since the epoch, 0 to {MAX_TS_MS}"),
                ));
            }
        }
        let (Some(interval), Some(kind), true) = (interval, kind, bad.is_empty()) else {
            return Err(errors::invalid_query(bad));
        };
        if (input.to - input.from) / interval.millis() > MAX_CANDLES {
            return Err(errors::too_many_candles(MAX_CANDLES));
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
    use std::sync::Arc;
    use std::time::Duration;

    use oxb_kernel_db::{Db, DbOptions};

    use super::*;
    use crate::infra::PgStore;

    /// MKD-11: a bound no timestamp can hold is a 422 before any query (nothing listens on the
    /// database address here).
    #[tokio::test]
    async fn out_of_range_bounds_are_refused() {
        let mut opts = DbOptions::new("postgres://u:p@127.0.0.1:1/none");
        opts.acquire_timeout = Duration::from_millis(300);
        let cases = UseCases::new(Arc::new(PgStore), Db::connect_lazy(&opts).unwrap());
        for (from, to) in [
            (i64::MAX - 60_000, i64::MAX),
            (MAX_TS_MS, MAX_TS_MS + 60_000),
            (-60_000, 0),
        ] {
            let err = cases
                .candles(CandlesInput {
                    symbol: "BTCUSDT".into(),
                    interval: "1m".into(),
                    kind: None,
                    from,
                    to,
                })
                .await
                .unwrap_err();
            assert_eq!(err.status(), 422, "from {from} to {to}");
        }
    }

    /// MKD-11: each bad field, and a window of more than [`MAX_CANDLES`] candles, is a 422
    /// before any query.
    #[tokio::test]
    async fn bad_queries_are_refused() {
        let mut opts = DbOptions::new("postgres://u:p@127.0.0.1:1/none");
        opts.acquire_timeout = Duration::from_millis(300);
        let cases = UseCases::new(Arc::new(PgStore), Db::connect_lazy(&opts).unwrap());
        let good = CandlesInput {
            symbol: "BTCUSDT".into(),
            interval: "1m".into(),
            kind: Some("index".into()),
            from: 0,
            to: 60_000,
        };
        let with = |change: fn(&mut CandlesInput)| {
            let mut input = good.clone();
            change(&mut input);
            input
        };
        for input in [
            with(|i| i.symbol = "btc-usdt".into()),
            with(|i| i.symbol = String::new()),
            with(|i| i.interval = "2m".into()),
            with(|i| i.kind = Some("mark".into())),
            with(|i| i.to = i.from),
            with(|i| i.to = (MAX_CANDLES + 1) * 60_000),
        ] {
            let err = cases.candles(input.clone()).await.unwrap_err();
            assert_eq!(err.status(), 422, "{input:?}");
        }
    }
}
