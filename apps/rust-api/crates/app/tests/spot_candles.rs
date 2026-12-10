//! Spot market candles from trades (MKD-30): the spot depth feed folds the fills of
//! `evt.spot.<shard>` into `market` candles at the time of the event log record, converts ticks
//! and lots with the market units, leaves a bucket without fills empty, and a replay of the log
//! folds nothing twice and sends no frame. Needs `TEST_DATABASE_URL` (migrated); skipped when
//! unset.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use oxb_app::Runtime;

use oxb_engine_matching::codec::encode_batch;
use oxb_engine_matching::{
    Asset, Event, EventBatch, Fee, Lots, MemberId, OrderId, Outcome, Side, Symbol, Ticks, Trade,
};
use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_infra_eventlog::{EventLog, Subject};
use oxb_infra_realtime::{RealtimeError, StreamSender};
use oxb_kernel_config::{Config, Vars};
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_marketdata::app::{
    CandleFold, CandlesInput, MarketBoard, Sinks, Units, UnitsSource, run_feed,
};
use rust_decimal::Decimal;

/// Counts the frames it is given, by stream.
#[derive(Default)]
struct Frames(std::sync::Mutex<Vec<(String, serde_json::Value)>>);

#[async_trait]
impl StreamSender for Frames {
    async fn send_to_stream(
        &self,
        stream: &str,
        data: &serde_json::Value,
    ) -> Result<(), RealtimeError> {
        self.0
            .lock()
            .unwrap()
            .push((stream.to_owned(), data.clone()));
        Ok(())
    }
}

struct FixedUnits;

#[async_trait]
impl UnitsSource for FixedUnits {
    async fn units(&self, _symbol: &str) -> Result<Option<Units>, String> {
        Ok(Some(Units {
            tick_size: Decimal::from_str("0.01").unwrap(),
            step_size: Decimal::from_str("0.001").unwrap(),
        }))
    }
}

fn fill(price: u64, lots: u64, taker: Side) -> Event {
    Event::Trade(Trade {
        maker_order: OrderId(1),
        maker_member: MemberId(1),
        taker_order: OrderId(2),
        taker_member: MemberId(2),
        taker_side: taker,
        price: Ticks(price),
        size: Lots(lots),
        base: 0,
        quote: 0,
        maker_fee: Fee {
            asset: Asset::Quote,
            amount: 0,
        },
        taker_fee: Fee {
            asset: Asset::Base,
            amount: 0,
        },
    })
}

async fn append(log: &MemoryEventLog, shard: u32, symbol: &Symbol, seq: u64, events: Vec<Event>) {
    let batch = EventBatch {
        seq,
        symbol: Some(symbol.clone()),
        outcome: Outcome::Events(events),
    };
    log.append(
        &Subject::evt("spot", shard).unwrap(),
        &format!("e{seq}"),
        &encode_batch(&batch).unwrap(),
        None,
    )
    .await
    .unwrap();
}

/// Reads the whole log (from 1) through a feed, until `done` says the candles are in.
async fn run_until(
    log: Arc<MemoryEventLog>,
    sinks: Sinks,
    shard: u32,
    done: impl AsyncFn() -> bool,
) {
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let feed = tokio::spawn(run_feed(
        log,
        sinks,
        MarketBoard::new(),
        "spot",
        shard,
        1,
        async move {
            let _ = stop_rx.await;
        },
    ));
    for _ in 0..100 {
        if done().await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    stop_tx.send(()).unwrap();
    feed.await.unwrap().unwrap();
}

#[tokio::test]
async fn fills_fold_into_candles_at_the_record_time_and_a_replay_adds_nothing() {
    let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate up`)");
        return;
    };
    let cfg = Config::from_vars(&Vars::from_pairs([
        ("DATABASE_URL", url.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ]))
    .unwrap();
    let rt = Runtime::build(cfg).await.unwrap();
    let writer = MarketdataModule::new(&rt.deps).writer();

    let name = format!("S{}", nanos());
    let symbol = Symbol::new(&name[..name.len().min(20)]).unwrap();
    let shard = 7_u32;
    // Minute 1 of an hour in 2025: far from the wall clock, so a fold at read time would show.
    let hour = 1_765_202_400_000_i64;
    let t0 = hour + 60_000;
    let clock = Arc::new(AtomicI64::new(0));
    let log = {
        let clock = Arc::clone(&clock);
        Arc::new(MemoryEventLog::with_stamp(Arc::new(move || {
            u64::try_from(clock.load(Ordering::SeqCst)).unwrap_or(0)
        })))
    };
    // Prices 64000.00 / 64100.00 / 63900.00 in minute 1, 64200.00 in minute 4 (a gap of two
    // minutes between); quantities 0.250 / 0.100 / 0.050 / 1.000.
    for (seq, (at, price, lots)) in [
        (t0 + 1_000, 6_400_000_u64, 250_u64),
        (t0 + 20_000, 6_410_000, 100),
        (t0 + 40_000, 6_390_000, 50),
        (t0 + 3 * 60_000, 6_420_000, 1_000),
    ]
    .into_iter()
    .enumerate()
    {
        clock.store(at, Ordering::SeqCst);
        append(
            &log,
            shard,
            &symbol,
            seq as u64 + 1,
            vec![fill(price, lots, Side::Buy)],
        )
        .await;
    }

    let candles = |interval: &'static str| {
        let writer = Arc::clone(&writer);
        let symbol = symbol.as_str().to_owned();
        async move {
            writer
                .candles(CandlesInput {
                    symbol,
                    interval: interval.to_owned(),
                    kind: None,
                    from: hour,
                    to: hour + 3_600_000,
                })
                .await
                .unwrap()
                .candles
        }
    };

    let frames = Arc::new(Frames::default());
    let sinks = |frames: &Arc<Frames>| Sinks {
        hub: frames.clone(),
        candles: Some(Arc::new(CandleFold::new(
            Arc::clone(&writer),
            Arc::new(FixedUnits),
            frames.clone(),
        ))),
    };
    run_until(Arc::clone(&log), sinks(&frames), shard, async || {
        candles("1m").await.len() == 2
    })
    .await;

    // fold: minute 1 holds three fills, minute 4 one, minutes 2 and 3 have no candle (gaps).
    let m1 = candles("1m").await;
    let secs = t0 / 1_000;
    assert_eq!(m1.len(), 2, "{m1:?}");
    assert_eq!(m1[0].time, secs);
    assert_eq!(
        (m1[0].open, m1[0].high, m1[0].low, m1[0].close),
        (64_000.0, 64_100.0, 63_900.0, 63_900.0)
    );
    assert!((m1[0].volume - 0.4).abs() < 1e-9, "{}", m1[0].volume);
    assert_eq!(m1[1].time, secs + 180);
    assert_eq!(
        (m1[1].open, m1[1].close, m1[1].volume),
        (64_200.0, 64_200.0, 1.0)
    );
    // the same fills in every other interval: one candle covering minutes 1 to 4
    for interval in ["5m", "15m", "1h"] {
        let c = candles(interval).await;
        assert_eq!(c.len(), 1, "{interval}");
        assert_eq!(
            (c[0].open, c[0].high, c[0].low, c[0].close),
            (64_000.0, 64_200.0, 63_900.0, 64_200.0),
            "{interval}"
        );
        assert!((c[0].volume - 1.4).abs() < 1e-9, "{interval}");
    }
    // `candles.<symbol>.<interval>` went out for each interval of each fill
    let sent = frames.0.lock().unwrap().len();
    let ours = |s: &str| s.starts_with(&format!("candles.{symbol}."));
    let count = frames
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|(s, _)| ours(s))
        .count();
    assert_eq!(count, 4 * 7, "four fills, seven intervals");
    assert!(sent >= count);

    // replay: a second feed over the same log from record 1 changes nothing and sends no
    // candle frame
    let again = Arc::new(Frames::default());
    run_until(Arc::clone(&log), sinks(&again), shard, async || {
        tokio::time::sleep(Duration::from_millis(500)).await;
        true
    })
    .await;
    assert_eq!(candles("1m").await, m1);
    assert!(
        again.0.lock().unwrap().iter().all(|(s, _)| !ours(s)),
        "no candle frame on a replay"
    );
    let h1 = candles("1h").await;
    assert!((h1[0].volume - 1.4).abs() < 1e-9, "no fill counted twice");
}

fn nanos() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string()
        .chars()
        .rev()
        .take(10)
        .collect()
}
