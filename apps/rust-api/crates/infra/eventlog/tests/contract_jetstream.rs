//! The JetStream driver through the shared contract. Needs a NATS server with JetStream:
//! `NATS_URL=nats://127.0.0.1:4222 cargo test -p oxb_infra_eventlog --test contract_jetstream -- --ignored`
//! (the demo compose runs one). Ignored by default: no NATS on a plain checkout.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use oxb_infra_eventlog::EventLog;
use oxb_infra_eventlog::contract;
use oxb_infra_eventlog::jetstream::JetStreamEventLog;

fn make() -> std::pin::Pin<Box<dyn std::future::Future<Output = Box<dyn EventLog>> + Send>> {
    Box::pin(async {
        let url = std::env::var("NATS_URL").expect("NATS_URL is set for the jetstream suite");
        Box::new(JetStreamEventLog::connect(&url).await.unwrap()) as Box<dyn EventLog>
    })
}

/// A unique engine name per run, so reruns do not meet the streams of an earlier one.
fn engine(base: &str) -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{base}_{n}")
}

macro_rules! case {
    ($name:ident, $base:literal) => {
        #[tokio::test]
        #[ignore = "needs NATS_URL (JetStream server)"]
        async fn $name() {
            contract::$name(&make, &engine($base)).await;
        }
    };
}

case!(append_and_read_in_order, "j_order");
case!(read_from_sequence_then_tail, "j_tail");
case!(duplicate_message_id_is_ignored, "j_dup");
case!(expect_last_guards_single_writer, "j_guard");
case!(subjects_are_isolated, "j_iso");
case!(invalid_input_is_refused, "j_invalid");
