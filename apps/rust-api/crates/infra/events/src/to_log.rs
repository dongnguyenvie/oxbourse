//! [`forward_to_log`]: the outbox relayed to the engines' event log (EXC-26).
//!
//! A write that must reach an engine (another service) publishes its event on the caller's `Tx`
//! like any domain event; the relay delivers it at least once to the forwarding job, which appends
//! the payload to the [`EventLog`] under the event id. The log stores a message id once
//! ([`oxb_infra_eventlog::Appended::Duplicate`]), so a redelivery adds nothing: the consumer side
//! of the log is idempotent on the message id.

use std::sync::Arc;

use oxb_infra_eventlog::{EventLog, EventLogError, Subject};
use oxb_infra_queue::{JobError, JobRegistry, QueueError};

use crate::{Router, listen};

/// Registers `lane`'s forwarder of `topic` to `log`: each event's payload (its JSON bytes) is
/// appended to the subject `subject` picks from it, with the event id as the message id.
/// `subject` returning an error fails the event permanently (a payload no shard owns); a backend
/// failure of the log retries.
pub fn forward_to_log<R, S>(
    reg: &mut JobRegistry,
    router: &R,
    lane: &str,
    topic: &str,
    log: Arc<dyn EventLog>,
    subject: S,
) -> Result<(), QueueError>
where
    R: Router + ?Sized,
    S: Fn(&serde_json::Value) -> Result<Subject, String> + Send + Sync + 'static,
{
    let subject = Arc::new(subject);
    listen(
        reg,
        router,
        lane,
        topic,
        move |payload: serde_json::Value, delivery| {
            let log = Arc::clone(&log);
            let subject = Arc::clone(&subject);
            async move {
                let subj = subject(&payload).map_err(|e| {
                    JobError::permanent(format!(
                        "events: {} {}: no log subject: {e}",
                        delivery.topic, delivery.event_id
                    ))
                })?;
                let bytes = serde_json::to_vec(&payload)
                    .map_err(|e| JobError::permanent(format!("events: {e}")))?;
                match log.append(&subj, &delivery.event_id, &bytes, None).await {
                    Ok(_) => Ok(()),
                    Err(e @ (EventLogError::InvalidSubject(_) | EventLogError::EmptyMessageId)) => {
                        Err(JobError::permanent(format!("events: {e}")))
                    }
                    Err(e) => Err(JobError::retry(format!("events: {e}"))),
                }
            }
        },
    )
}
