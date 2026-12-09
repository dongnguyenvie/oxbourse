//! `chats.messageSent`: `new_message` to the recipient (NTF-1).

use oxb_infra_queue::JobResult;
use oxb_mod_chats_port::MessageSent;
use oxb_mod_notifications_port::{NotificationType, PushRequest, preview};

use super::provider::enqueue_push;
use super::{UseCases, retry};

impl UseCases {
    /// Reacts to `messageSent`: queues the push under `message-<id>`. Idempotent: delivery is at
    /// least once, in no promised order (ENG-91), and the queue id drops a second waiting job.
    pub async fn on_message_sent(&self, event: MessageSent) -> JobResult {
        let req = PushRequest {
            kind: NotificationType::NewMessage,
            recipient_id: event.recipient_id,
            actor_id: event.sender_id,
            conversation_id: event.conversation_id,
            text: event.text.as_deref().map(preview).unwrap_or_default(),
            dedupe_id: format!("message-{}", event.message_id),
            delay: None,
        };
        enqueue_push(&self.jobs, &req).await.map_err(retry)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use oxb_mod_chats_port::MessageSent;

    fn sent(id: &str, text: Option<&str>) -> MessageSent {
        MessageSent {
            message_id: id.into(),
            conversation_id: "c1".into(),
            sender_id: "s1".into(),
            recipient_id: "r1".into(),
            kind: "TEXT".into(),
            text: text.map(str::to_owned),
            first: false,
            created_at: chrono::Utc::now(),
        }
    }

    #[tokio::test]
    async fn on_message_sent_idempotent() {
        let h = Harness::offline();
        let long = "é".repeat(100);
        h.cases
            .on_message_sent(sent("m1", Some(&long)))
            .await
            .unwrap();
        let jobs = h.queue.named("notifications.push");
        assert_eq!(jobs.len(), 1);
        // the text is cut to 80 characters, not bytes
        assert_eq!(
            jobs[0].payload["text"].as_str().unwrap().chars().count(),
            80
        );
        assert_eq!(jobs[0].payload["recipientId"], "r1");
        assert_eq!(jobs[0].payload["actorId"], "s1");
        assert_eq!(jobs[0].opts.dedupe_id.as_deref(), Some("message-m1"));

        // a redelivery asks for the same job id, which the queue folds into the first
        h.cases
            .on_message_sent(sent("m1", Some(&long)))
            .await
            .unwrap();
        let jobs = h.queue.named("notifications.push");
        assert_eq!(jobs[0].opts.dedupe_id, jobs[1].opts.dedupe_id);

        // a photo has no text
        h.cases.on_message_sent(sent("m2", None)).await.unwrap();
        let jobs = h.queue.named("notifications.push");
        assert!(jobs[2].payload.get("text").is_none());
        assert_eq!(jobs[2].opts.dedupe_id.as_deref(), Some("message-m2"));
    }
}
