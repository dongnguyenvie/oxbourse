//! `record_index_tick` of `oxb_mod_marketdata` returns the candle of each interval as it is after
//! the tick (MKD-11), which the `marketdata` service sends on `candles.index.<symbol>.<interval>`
//! (MKD-25). Needs `TEST_DATABASE_URL` (migrated); skipped when unset.

#![allow(clippy::unwrap_used)]

use oxb_app::Runtime;
use oxb_kernel_config::{Config, Vars};
use oxb_mod_marketdata::{IndexSample, MarketdataModule};

#[tokio::test]
async fn an_index_tick_returns_its_candle_of_every_interval() {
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
    let symbol = format!("T{}", uuid_like());
    // A minute inside an hour, so every interval has one bucket.
    let base = 1_765_200_060_000_i64;
    let sample = |at_ms, price| IndexSample {
        symbol: &symbol,
        at_ms,
        price,
    };
    let first = writer
        .record_index_tick(&sample(base, "100.5"))
        .await
        .unwrap();
    assert_eq!(first.len(), 6, "one candle per interval");
    let again = writer
        .record_index_tick(&sample(base + 1_000, "102"))
        .await
        .unwrap();
    let (_, m1) = again.iter().find(|(i, _)| i.as_str() == "1m").unwrap();
    assert_eq!(
        (m1.open, m1.high, m1.low, m1.close, m1.volume),
        (100.5, 102.0, 100.5, 102.0, 0.0)
    );
}

fn uuid_like() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string()
        .chars()
        .rev()
        .take(12)
        .collect()
}
