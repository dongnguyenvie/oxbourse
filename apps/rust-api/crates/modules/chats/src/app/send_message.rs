use oxb_kernel_core::enums::FileFeatureType;
use oxb_kernel_core::{AppError, ids};
use oxb_mod_chats_port::{MessageSent, PhotoPending};

use super::reader::Access;
use super::{MessageView, UseCases};
use crate::domain::errors::{message_empty, message_too_long, not_found, photo_unsupported};
use crate::domain::{Message, TEXT_MAX};

/// What `sendMessage` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendMessageInput {
    pub client_message_id: String,
    pub text: Option<String>,
    pub photo_upload_id: Option<String>,
}

/// Characters of a text kept in the push payload.
const PREVIEW_MAX: usize = 80;

fn preview(text: &str) -> String {
    text.chars().take(PREVIEW_MAX).collect()
}

impl UseCases {
    /// CHA-5..9: sends a text or a photo; idempotent on `clientMessageId`.
    pub async fn send_message(
        &self,
        user_id: &str,
        conversation_id: &str,
        input: SendMessageInput,
    ) -> Result<MessageView, AppError> {
        let access = self.access(conversation_id, user_id).await?;
        if let Some(m) = self
            .repo
            .message_by_client_id(self.db.conn(), user_id, &input.client_message_id)
            .await?
        {
            return self.replay(&access, &m).await;
        }
        let text = input.text.as_deref().unwrap_or("").trim().to_owned();
        let photo_upload = input.photo_upload_id.as_deref().filter(|p| !p.is_empty());
        if !text.is_empty() && photo_upload.is_some() {
            return Err(photo_unsupported());
        }
        let photo = photo_upload.is_some();
        if !photo {
            if text.is_empty() {
                return Err(message_empty());
            }
            if text.chars().count() > TEXT_MAX {
                return Err(message_too_long());
            }
        }
        self.consume_message(user_id, &access.conversation_id, photo)
            .await?;

        let now = self.clock.now();
        let mut m = Message {
            id: ids::new_string(),
            conversation_id: access.conversation_id.clone(),
            sender_id: user_id.to_owned(),
            kind: if photo { "PHOTO" } else { "TEXT" }.to_owned(),
            text: None,
            photo_file_id: None,
            photo_key: None,
            photo_bucket: None,
            photo_status: None,
            client_message_id: input.client_message_id.clone(),
            created_at: now,
            deleted_at: None,
            unsent_at: None,
            scrubbed_at: None,
        };
        if let Some(upload_id) = photo_upload {
            let f = self.consumers.files.confirm(upload_id, user_id).await?;
            if f.feature_type != FileFeatureType::ChatPhoto {
                return Err(photo_unsupported());
            }
            if !self.consumers.files.attach(&f.id, user_id).await? {
                return Err(photo_unsupported());
            }
            m.photo_file_id = Some(f.id);
            m.photo_key = Some(f.key).filter(|k| !k.is_empty());
            m.photo_bucket = Some(f.bucket).filter(|b| !b.is_empty());
            m.photo_status = Some("PENDING".to_owned());
        } else {
            m.text = Some(text.clone());
        }
        let visible = m.photo_status.is_none();
        let first = access.last_message_id.is_none();

        let mut tx = self.db.begin().await?;
        let created = self.repo.create_message(tx.conn(), &m, visible).await?;
        if !created {
            drop(tx);
            if let Some(file_id) = m.photo_file_id.as_deref()
                && let Err(e) = self.consumers.files.release(file_id).await
            {
                tracing::warn!(error = %e, "chats: release of a duplicate photo failed");
            }
            let winner = self
                .repo
                .message_by_client_id(self.db.conn(), user_id, &input.client_message_id)
                .await?
                .ok_or_else(not_found)?;
            return self.replay(&access, &winner).await;
        }
        if visible {
            self.publish_message_sent(
                &mut tx,
                &MessageSent {
                    message_id: m.id.clone(),
                    conversation_id: m.conversation_id.clone(),
                    sender_id: user_id.to_owned(),
                    recipient_id: access.other.clone(),
                    kind: m.kind.clone(),
                    text: m.text.as_deref().map(preview),
                    first,
                    created_at: now,
                },
            )
            .await?;
        }
        if let (Some(key), Some(bucket)) = (m.photo_key.as_ref(), m.photo_bucket.as_ref()) {
            self.publish_photo_pending(
                &mut tx,
                &PhotoPending {
                    message_id: m.id.clone(),
                    sender_id: user_id.to_owned(),
                    storage_key: key.clone(),
                    bucket: bucket.clone(),
                },
            )
            .await?;
        }
        let mine = self
            .message_view(&m, user_id, access.other_last_read.as_deref())
            .await;
        if visible {
            let theirs = self.message_view(&m, &access.other, None).await;
            let announcer = self.announcer.clone();
            let analytics = self.analytics.clone();
            let (sender, recipient, kind) =
                (user_id.to_owned(), access.other.clone(), m.kind.clone());
            let own = mine.clone();
            tx.after_commit(async move {
                announcer.message_added(&sender, &own).await;
                announcer.message_added(&recipient, &theirs).await;
                if first {
                    let mut props = serde_json::Map::new();
                    props.insert(
                        "type".into(),
                        serde_json::Value::String(kind.to_lowercase()),
                    );
                    analytics.capture(&sender, "first_message_sent", props);
                }
            });
        }
        tx.commit().await?;
        Ok(mine)
    }

    /// The message a repeated `clientMessageId` already made; another conversation's is hidden.
    async fn replay(&self, access: &Access, m: &Message) -> Result<MessageView, AppError> {
        if m.conversation_id != access.conversation_id {
            return Err(not_found());
        }
        Ok(self
            .message_view(m, &access.me, access.other_last_read.as_deref())
            .await)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::SendMessageInput;
    use crate::app::testing::{Harness, Pushed, settle};
    use oxb_kernel_core::enums::FileFeatureType;
    use oxb_mod_chats_port::{MESSAGE_SENT, MessageSent, PHOTO_PENDING};

    fn text(client: &str, t: &str) -> SendMessageInput {
        SendMessageInput {
            client_message_id: client.into(),
            text: Some(t.into()),
            photo_upload_id: None,
        }
    }

    fn photo(client: &str, upload: &str) -> SendMessageInput {
        SendMessageInput {
            client_message_id: client.into(),
            text: None,
            photo_upload_id: Some(upload.into()),
        }
    }

    #[tokio::test]
    async fn send_message_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (a, _, cid) = h.pair().await;
        let code = |e: oxb_kernel_core::AppError| (e.status(), e.code());

        // validation: empty, blank, too long, text with a photo
        for t in ["", "   \n"] {
            let e = h
                .cases
                .send_message(&a, &cid, text("c0", t))
                .await
                .unwrap_err();
            assert_eq!(code(e), (400, "MESSAGE_EMPTY"));
        }
        let long = "é".repeat(1001);
        let e = h
            .cases
            .send_message(&a, &cid, text("c0", &long))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "MESSAGE_TOO_LONG"));
        h.cases
            .send_message(&a, &cid, text("c1", &"é".repeat(1000)))
            .await
            .unwrap();
        let up = h.files.upload(FileFeatureType::ChatPhoto);
        let both = SendMessageInput {
            text: Some("hi".into()),
            ..photo("c0", &up)
        };
        let e = h.cases.send_message(&a, &cid, both).await.unwrap_err();
        assert_eq!(code(e), (400, "PHOTO_UNSUPPORTED"));
        // access comes first: a stranger, a blocked pair and a closed conversation are NOT_FOUND
        let e = h
            .cases
            .send_message(&h.user(), &cid, text("c0", ""))
            .await
            .unwrap_err();
        assert_eq!(e.status(), 404);

        // a text goes out: trimmed, SENT, both members pushed, one event with `first` set once
        let h2 = Harness::with_db().unwrap();
        let (a, b, cid) = h2.pair().await;
        let v = h2
            .cases
            .send_message(&a, &cid, text("c1", "  hello  "))
            .await
            .unwrap();
        assert_eq!(
            (v.text.as_deref(), v.status.as_deref(), v.mine),
            (Some("hello"), Some("SENT"), true)
        );
        assert!(v.unsendable_until.is_some());
        settle().await;
        let pushed = h2.announcer.all();
        assert_eq!(pushed.len(), 2);
        assert!(matches!(&pushed[0], Pushed::Added(u, m) if *u == a && m.mine));
        assert!(
            matches!(&pushed[1], Pushed::Added(u, m) if *u == b && !m.mine && m.status.is_none())
        );
        let events = h2.events.0.lock().unwrap().clone();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, MESSAGE_SENT);
        let sent: MessageSent = serde_json::from_value(events[0].1.clone()).unwrap();
        assert_eq!(
            (sent.first, sent.recipient_id.as_str(), sent.text.as_deref()),
            (true, b.as_str(), Some("hello"))
        );
        h2.cases
            .send_message(&a, &cid, text("c2", "again"))
            .await
            .unwrap();
        let second: MessageSent =
            serde_json::from_value(h2.events.0.lock().unwrap()[1].1.clone()).unwrap();
        assert!(!second.first);
        // the push preview keeps 80 characters
        h2.cases
            .send_message(&a, &cid, text("c3", &"x".repeat(200)))
            .await
            .unwrap();
        let third: MessageSent =
            serde_json::from_value(h2.events.0.lock().unwrap()[2].1.clone()).unwrap();
        assert_eq!(third.text.unwrap().chars().count(), 80);

        // a repeated clientMessageId answers the same message, with no second event
        let n = h2.events.0.lock().unwrap().len();
        let again = h2
            .cases
            .send_message(&a, &cid, text("c1", "different"))
            .await
            .unwrap();
        assert_eq!(
            (again.id.as_str(), again.text.as_deref()),
            (v.id.as_str(), Some("hello"))
        );
        assert_eq!(h2.events.0.lock().unwrap().len(), n);
        // ...but never from another conversation
        let other = h2.user();
        let cid2 = h2.conversation_of(&a, &other).await;
        let e = h2
            .cases
            .send_message(&a, &cid2, text("c1", "hello"))
            .await
            .unwrap_err();
        assert_eq!(e.status(), 404);

        // a photo: the wrong kind of file, a refused attach
        let doc = h2.files.upload(FileFeatureType::ProfilePhoto);
        let e = h2
            .cases
            .send_message(&a, &cid, photo("p0", &doc))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "PHOTO_UNSUPPORTED"));
        let up = h2.files.upload(FileFeatureType::ChatPhoto);
        *h2.files.attach_ok.lock().unwrap() = false;
        let e = h2
            .cases
            .send_message(&a, &cid, photo("p0", &up))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "PHOTO_UNSUPPORTED"));
        *h2.files.attach_ok.lock().unwrap() = true;
        // a good photo is SENDING, goes to the check and is not pushed or bumped yet
        let before = h2
            .repo
            .conversations
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.conversation.id == cid)
            .unwrap()
            .conversation
            .last_message_id
            .clone();
        settle().await;
        h2.announcer.clear();
        let n = h2.events.0.lock().unwrap().len();
        let p = h2
            .cases
            .send_message(&a, &cid, photo("p1", &up))
            .await
            .unwrap();
        settle().await;
        assert_eq!(
            (p.kind.as_str(), p.status.as_deref()),
            ("PHOTO", Some("SENDING"))
        );
        assert!(h2.announcer.all().is_empty());
        let events = h2.events.0.lock().unwrap().clone();
        assert_eq!(events.len(), n + 1);
        assert_eq!(events[n].0, PHOTO_PENDING);
        let after = h2
            .repo
            .conversations
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.conversation.id == cid)
            .unwrap()
            .conversation
            .last_message_id
            .clone();
        assert_eq!(before, after);
    }

    #[tokio::test]
    async fn send_message_duplicate_race_releases_the_photo() {
        let Some(h) = Harness::with_db() else { return };
        let (a, _b, cid) = h.pair().await;
        let winner = h.say(&cid, &a, "winner").await;
        // the winner is stored after the first lookup would have missed it
        h.repo
            .messages
            .lock()
            .unwrap()
            .retain(|m| m.id != winner.id);
        *h.repo.race.lock().unwrap() = Some(winner.clone());
        let up = h.files.upload(FileFeatureType::ChatPhoto);
        let v = h
            .cases
            .send_message(
                &a,
                &cid,
                SendMessageInput {
                    client_message_id: winner.client_message_id.clone(),
                    text: None,
                    photo_upload_id: Some(up.clone()),
                },
            )
            .await
            .unwrap();
        assert_eq!(v.id, winner.id);
        assert_eq!(h.files.released.lock().unwrap().as_slice(), [up]);
        assert!(h.events.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn send_message_is_rate_limited_per_conversation() {
        let Some(h) = Harness::with_db() else { return };
        let (a, _b, cid) = h.pair().await;
        for i in 0..20 {
            h.cases
                .send_message(&a, &cid, text(&format!("r{i}"), "x"))
                .await
                .unwrap();
        }
        let e = h
            .cases
            .send_message(&a, &cid, text("r20", "x"))
            .await
            .unwrap_err();
        assert_eq!(e.status(), 429);
        assert!(e.extra().get("retryAfterSeconds").is_some());
    }

    #[tokio::test]
    async fn send_message_transaction() {
        let Some(h) = Harness::pg() else { return };
        let (a, b) = (h.user(), h.user());
        let cid = h.cases.create_conversation(&a, &b).await.unwrap().id;
        let v = h
            .cases
            .send_message(&a, &cid, text("tx-1", "hello"))
            .await
            .unwrap();
        // the message, the bump and the outbox row are all there
        let conv = h.cases.conversation(&a, &cid).await.unwrap();
        assert_eq!(
            conv.last_message.as_ref().map(|m| m.id.as_str()),
            Some(v.id.as_str())
        );
        assert_eq!(h.outbox_rows(MESSAGE_SENT, "messageId", &v.id).await, 1);
        assert_eq!(h.outbox_rows(PHOTO_PENDING, "messageId", &v.id).await, 0);
        // a photo is stored pending, and only the photo check is queued
        let up = h.files.upload(FileFeatureType::ChatPhoto);
        let p = h
            .cases
            .send_message(&a, &cid, photo("tx-2", &up))
            .await
            .unwrap();
        assert_eq!(h.outbox_rows(PHOTO_PENDING, "messageId", &p.id).await, 1);
        assert_eq!(h.outbox_rows(MESSAGE_SENT, "messageId", &p.id).await, 0);
        let conv = h.cases.conversation(&a, &cid).await.unwrap();
        assert_eq!(
            conv.last_message.as_ref().map(|m| m.id.as_str()),
            Some(v.id.as_str()),
            "no bump while pending"
        );
        // a replay writes nothing more
        h.cases
            .send_message(&a, &cid, text("tx-1", "hello"))
            .await
            .unwrap();
        assert_eq!(h.outbox_rows(MESSAGE_SENT, "messageId", &v.id).await, 1);
    }
}
