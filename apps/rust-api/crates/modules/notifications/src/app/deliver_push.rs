//! The run of `notifications.push` (NTF-1..4): re-checks the gate at send time, builds the
//! localized payload and hands it to Expo; receipts are checked later (NTF-10). A skipped push is
//! not an error; a transport failure is, so the queue retries.

use oxb_infra_push::{ERROR_DEVICE_NOT_REGISTERED, Message};
use oxb_infra_queue::{EnqueueOptions, JobResult, QueueExt};
use oxb_kernel_core::enums::NotificationType;
use serde_json::{Map, Value};

use super::{UseCases, retry};
use crate::domain::constants::{MESSAGE_COLLAPSE_WINDOW, RECEIPTS_DELAY};
use crate::domain::jobs::{PushPayload, RECEIPTS, ReceiptsPayload, TicketRef};
use crate::domain::{PushTextInput, deep_link, is_expo_token, push_text_for};

impl UseCases {
    pub async fn run_push(&self, j: PushPayload) -> JobResult {
        let Some(pc) = self.allow_push(&j).await.map_err(retry)? else {
            return Ok(());
        };
        if let Some(prefs) = self
            .repo
            .preferences(self.db.conn(), &j.recipient_id)
            .await
            .map_err(retry)?
            && !prefs.enabled(j.kind)
        {
            return Ok(());
        }
        let tokens: Vec<String> = self
            .repo
            .active_tokens(self.db.conn(), &j.recipient_id)
            .await
            .map_err(retry)?
            .into_iter()
            .map(|t| t.token)
            .filter(|t| is_expo_token(t))
            .collect();
        if tokens.is_empty() {
            return Ok(());
        }

        let count = match j.kind {
            NotificationType::NewMessage => self.burst_count(&j).await,
        };
        let text = push_text_for(
            j.kind,
            &pc.recipient_locale,
            &PushTextInput {
                name: pc.actor_name,
                text: j.text.clone(),
                count,
            },
        );
        let badge = self.badge(&j.recipient_id).await;
        let mut data = Map::new();
        data.insert(
            "type".into(),
            serde_json::to_value(j.kind).unwrap_or(Value::Null),
        );
        data.insert(
            "conversationId".into(),
            if j.conversation_id.is_empty() {
                Value::Null
            } else {
                Value::String(j.conversation_id.clone())
            },
        );
        data.insert(
            "url".into(),
            Value::String(deep_link(j.kind, &j.conversation_id)),
        );
        let msgs: Vec<Message> = tokens
            .iter()
            .map(|t| Message {
                to: t.clone(),
                title: text.title.clone(),
                body: text.body.clone(),
                data: data.clone(),
                sound: "default".into(),
                badge,
                // NTF-3: a burst in one conversation replaces the earlier notification.
                collapse_id: match j.kind {
                    NotificationType::NewMessage => j.conversation_id.clone(),
                },
                ..Message::default()
            })
            .collect();

        let tickets = self
            .push
            .send(&msgs)
            .await
            .map_err(|e| oxb_infra_queue::JobError::retry(e.to_string()))?;
        let mut sent = Vec::new();
        let mut dead = Vec::new();
        for (msg, t) in msgs.iter().zip(tickets) {
            if t.ok {
                sent.push(TicketRef {
                    id: t.id,
                    token: msg.to.clone(),
                });
            } else if t.error == ERROR_DEVICE_NOT_REGISTERED {
                dead.push(msg.to.clone());
            } else {
                tracing::warn!(kind = ?j.kind, message = %t.message, "expo rejected a push");
            }
        }
        if !dead.is_empty() {
            self.repo
                .disable_tokens(self.db.conn(), &dead, self.clock.now())
                .await
                .map_err(retry)?;
        }
        if !sent.is_empty()
            && let Err(e) = self
                .jobs
                .enqueue_json(
                    RECEIPTS,
                    &ReceiptsPayload { tickets: sent },
                    EnqueueOptions::new().delay(RECEIPTS_DELAY),
                )
                .await
        {
            tracing::warn!(error = %e, "scheduling push receipts failed");
        }
        Ok(())
    }

    /// NTF-3: how many message pushes this conversation got in the current window, this one
    /// included. It fails open to 1.
    async fn burst_count(&self, j: &PushPayload) -> i64 {
        let key = format!("ntf:msg:{}:{}", j.recipient_id, j.conversation_id);
        self.cache
            .incr(&key, MESSAGE_COLLAPSE_WINDOW)
            .await
            .unwrap_or(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Repository;
    use crate::app::testing::{Harness, expo, tw};
    use crate::infra::PgStore;
    use oxb_kernel_core::ids;
    use std::sync::atomic::Ordering;

    struct Rig {
        h: Harness,
        recipient: String,
        job: PushPayload,
    }

    fn rig() -> Option<Rig> {
        let h = Harness::with_db()?;
        let (recipient, actor) = (h.active("vi"), h.active("en"));
        let job = PushPayload {
            kind: NotificationType::NewMessage,
            recipient_id: recipient.clone(),
            actor_id: actor,
            conversation_id: ids::new_string(),
            text: "hello".into(),
        };
        Some(Rig { h, recipient, job })
    }

    impl Rig {
        async fn token(&self) -> String {
            let t = expo();
            PgStore
                .upsert_token(
                    self.h.db.conn(),
                    &tw(&self.recipient, &ids::new_string(), &t, self.h.now()),
                )
                .await
                .unwrap();
            t
        }
        fn pushes(&self) -> usize {
            self.h.push.calls.load(Ordering::SeqCst)
        }
    }

    #[tokio::test]
    async fn run_push_job() {
        // gated: a recipient the world does not know gets nothing
        let Some(mut r) = rig() else { return };
        r.token().await;
        r.job.recipient_id = ids::new_string();
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        assert_eq!(r.pushes(), 0);

        // the toggle is off
        let Some(r) = rig() else { return };
        r.token().await;
        PgStore
            .save_preferences(r.h.db.conn(), &r.recipient, Some(false), r.h.now())
            .await
            .unwrap();
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        assert_eq!(r.pushes(), 0);

        // no token, and a stored token that is not an Expo token, send nothing
        let Some(r) = rig() else { return };
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        PgStore
            .upsert_token(
                r.h.db.conn(),
                &tw(
                    &r.recipient,
                    "dev",
                    &format!("not-an-expo-{}", ids::new_string()),
                    r.h.now(),
                ),
            )
            .await
            .unwrap();
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        assert_eq!(r.pushes(), 0);

        // valid tokens: one message each with the collapse id, the badge and the deep link; the
        // receipts check is scheduled 15 minutes later
        let Some(r) = rig() else { return };
        let (t1, t2) = (r.token().await, r.token().await);
        *r.h.world.unread.lock().unwrap() = 4;
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        let sent = r.h.push.sent();
        assert_eq!(sent.len(), 2);
        let mut to: Vec<_> = sent.iter().map(|m| m.to.clone()).collect();
        to.sort();
        let mut want = vec![t1.clone(), t2.clone()];
        want.sort();
        assert_eq!(to, want);
        for m in &sent {
            assert_eq!(m.collapse_id, r.job.conversation_id);
            assert_eq!(m.badge, Some(4));
            assert_eq!(m.sound, "default");
            assert!(!m.title.is_empty() && !m.body.is_empty());
            assert_eq!(m.data["conversationId"], r.job.conversation_id.as_str());
            assert!(
                m.data["url"]
                    .as_str()
                    .unwrap()
                    .contains(&r.job.conversation_id)
            );
        }
        let receipts = r.h.queue.named("notifications.receipts");
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0].opts.delay, Some(RECEIPTS_DELAY));
        assert_eq!(receipts[0].payload["tickets"].as_array().unwrap().len(), 2);

        // DeviceNotRegistered disables that token and only the live one is checked later
        let Some(r) = rig() else { return };
        let (dead, live) = (r.token().await, r.token().await);
        r.h.push.dead.lock().unwrap().insert(dead.clone());
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        let active: Vec<_> = PgStore
            .active_tokens(r.h.db.conn(), &r.recipient)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.token)
            .collect();
        assert_eq!(active, vec![live.clone()]);
        let receipts = r.h.queue.named("notifications.receipts");
        assert_eq!(receipts[0].payload["tickets"][0]["token"], live.as_str());
        assert_eq!(receipts[0].payload["tickets"].as_array().unwrap().len(), 1);

        // a send failure is an error the queue retries, and schedules nothing
        let Some(r) = rig() else { return };
        r.token().await;
        r.h.push.fail.store(true, Ordering::SeqCst);
        assert!(r.h.cases.run_push(r.job.clone()).await.is_err());
        assert!(r.h.queue.named("notifications.receipts").is_empty());
    }
}
