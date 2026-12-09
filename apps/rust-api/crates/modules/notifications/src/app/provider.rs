//! [`NotificationsProvider`]: what other modules ask of notifications through
//! `oxb_mod_notifications_port`.

use std::sync::Arc;

use oxb_infra_queue::{EnqueueOptions, QueueExt};
use oxb_kernel_core::AppError;
use oxb_mod_notifications_port::PushRequest;

use super::UseCases;
use crate::domain::jobs::{PUSH, PushPayload};

/// Queues pushes for other modules.
pub struct NotificationsProvider {
    cases: Arc<UseCases>,
}

impl NotificationsProvider {
    pub(crate) fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// Queues `notifications.push` under `dedupe_id`, after `delay` when set, so a retried event
    /// adds no second waiting job. The gate runs when the job runs. The queue is not
    /// transactional: a caller enqueues after its commit (or from a listener).
    pub async fn send_push(&self, req: &PushRequest) -> Result<(), AppError> {
        enqueue_push(&self.cases.jobs, req).await
    }
}

/// Queues `notifications.push` for `req` (shared with the listeners of this module).
pub(super) async fn enqueue_push(
    jobs: &std::sync::Arc<dyn oxb_infra_queue::Queue>,
    req: &PushRequest,
) -> Result<(), AppError> {
    let payload = PushPayload {
        kind: req.kind,
        recipient_id: req.recipient_id.clone(),
        actor_id: req.actor_id.clone(),
        conversation_id: req.conversation_id.clone(),
        text: req.text.clone(),
    };
    let mut opts = EnqueueOptions::new().dedupe_id(req.dedupe_id.clone());
    if let Some(d) = req.delay.filter(|d| !d.is_zero()) {
        opts = opts.delay(d);
    }
    jobs.enqueue_json(PUSH, &payload, opts)
        .await
        .map(|_| ())
        .map_err(|e| {
            AppError::internal(format!(
                "enqueueing push {:?} for {}: {e}",
                req.kind, req.recipient_id
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;
    use std::time::Duration;

    #[tokio::test]
    async fn send_push_enqueues() {
        let h = Harness::offline();
        let p = NotificationsProvider::new(h.cases.clone());
        let mut req = PushRequest {
            kind: oxb_mod_notifications_port::NotificationType::NewMessage,
            recipient_id: "r1".into(),
            actor_id: "a1".into(),
            conversation_id: "c1".into(),
            text: "hello".into(),
            dedupe_id: "message-m1".into(),
            delay: Some(Duration::from_secs(30)),
        };
        p.send_push(&req).await.unwrap();
        let jobs = h.queue.named("notifications.push");
        assert_eq!(jobs.len(), 1);
        // the PushJob JSON
        assert_eq!(
            jobs[0].payload,
            serde_json::json!({
                "type": "new_message",
                "recipientId": "r1",
                "actorId": "a1",
                "conversationId": "c1",
                "text": "hello"
            })
        );
        assert_eq!(jobs[0].opts.dedupe_id.as_deref(), Some("message-m1"));
        assert_eq!(jobs[0].opts.delay, Some(Duration::from_secs(30)));

        // no delay and no text: the keys are left out and the job runs now
        req.delay = None;
        req.text = String::new();
        req.conversation_id = String::new();
        p.send_push(&req).await.unwrap();
        let jobs = h.queue.named("notifications.push");
        assert_eq!(jobs[1].opts.delay, None);
        assert!(jobs[1].payload.get("text").is_none());
        assert!(jobs[1].payload.get("conversationId").is_none());
    }
}
