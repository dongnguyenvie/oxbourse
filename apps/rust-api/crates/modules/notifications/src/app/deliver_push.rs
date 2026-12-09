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
