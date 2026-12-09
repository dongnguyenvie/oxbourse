//! Shared event log contract (EXC-21, EXC-26): the memory driver always, the JetStream driver
//! only with `NATS_URL` set (ENG-441, ENG-442). Each case takes a fresh log and its own engine
//! name, so cases never share subjects.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use oxb_infra_eventlog::EventLog;
use oxb_infra_eventlog::contract;
use oxb_infra_eventlog::memory::MemoryEventLog;

fn memory() -> std::pin::Pin<Box<dyn std::future::Future<Output = Box<dyn EventLog>> + Send>> {
    Box::pin(async { Box::new(MemoryEventLog::new()) as Box<dyn EventLog> })
}

macro_rules! suite {
    ($driver:ident, $make:expr) => {
        mod $driver {
            use super::*;
            #[tokio::test]
            async fn append_and_read_in_order() {
                contract::append_and_read_in_order(&$make, "t_order").await;
            }
            #[tokio::test]
            async fn read_from_sequence_then_tail() {
                contract::read_from_sequence_then_tail(&$make, "t_tail").await;
            }
            #[tokio::test]
            async fn duplicate_message_id_is_ignored() {
                contract::duplicate_message_id_is_ignored(&$make, "t_dup").await;
            }
            #[tokio::test]
            async fn expect_last_guards_single_writer() {
                contract::expect_last_guards_single_writer(&$make, "t_guard").await;
            }
            #[tokio::test]
            async fn subjects_are_isolated() {
                contract::subjects_are_isolated(&$make, "t_iso").await;
            }
            #[tokio::test]
            async fn invalid_input_is_refused() {
                contract::invalid_input_is_refused(&$make, "t_invalid").await;
            }
        }
    };
}

suite!(memory_driver, memory);
