//! The evidence of a filing (SAF-12, SAF-34): the profile and the last messages, photos copied
//! under `evidence/<uuid>/` so a deletion or a purge cannot remove them; a failed copy keeps the
//! original.

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, ids};
use serde_json::Value;

use super::UseCases;
use crate::domain::ReportSnapshot;
use crate::domain::constants::EVIDENCE_MESSAGES;
use crate::domain::evidence::{
    ChatSnapshot, ChatSnapshotMessage, EvidenceObject, ProfileSnapshot, ProfileSnapshotPhoto,
};

/// What one filing keeps.
pub(super) struct Evidence {
    profile: Option<ProfileSnapshot>,
    chat: Option<ChatSnapshot>,
}

impl Evidence {
    /// The `report_snapshots` row.
    pub(super) fn row(
        &self,
        report_id: &str,
        at: DateTime<Utc>,
    ) -> Result<ReportSnapshot, AppError> {
        let json = |v: Option<Value>| v;
        let profile = match &self.profile {
            Some(p) => json(Some(serde_json::to_value(p).map_err(AppError::internal)?)),
            None => None,
        };
        let chat = match &self.chat {
            Some(c) => json(Some(serde_json::to_value(c).map_err(AppError::internal)?)),
            None => None,
        };
        Ok(ReportSnapshot {
            id: ids::new_string(),
            report_id: report_id.to_owned(),
            profile_snapshot: profile,
            chat_snapshot: chat,
            created_at: at,
        })
    }
}

impl UseCases {
    /// Takes the evidence before the block closes anything.
    pub(super) async fn take_evidence(
        &self,
        reported_id: &str,
        conversation_id: Option<&str>,
    ) -> Result<Evidence, AppError> {
        let folder = format!("evidence/{}", ids::new_string());
        let mut ev = Evidence {
            profile: None,
            chat: None,
        };
        let (text, photos) = self.consumers.snapshots.snapshot(reported_id).await?;
        if let Some(text) = text {
            let mut ps = ProfileSnapshot {
                first_name: text.first_name,
                photos: Vec::new(),
            };
            for p in photos {
                let object = self
                    .keep(&p.key, &p.bucket, &format!("{folder}/profile/{}", p.id))
                    .await;
                ps.photos.push(ProfileSnapshotPhoto {
                    object,
                    photo_id: p.id,
                    position: p.position,
                    moderation_status: p.moderation_status,
                });
            }
            ev.profile = Some(ps);
        }
        if let Some(cid) = conversation_id {
            let (msgs, exists) = self
                .consumers
                .conversations
                .last(cid, EVIDENCE_MESSAGES)
                .await?;
            let mut cs = ChatSnapshot {
                conversation_id: cid.to_owned(),
                purged: !exists && msgs.is_empty(),
                messages: Vec::new(),
            };
            for m in msgs {
                let photo = match (&m.photo_key, &m.photo_bucket) {
                    (Some(k), Some(b)) => {
                        Some(self.keep(k, b, &format!("{folder}/chat/{}", m.id)).await)
                    }
                    _ => None,
                };
                cs.messages.push(ChatSnapshotMessage {
                    id: m.id,
                    sender_id: m.sender_id,
                    kind: m.kind,
                    text: m.text,
                    created_at: m.created_at,
                    photo_status: m.photo_status,
                    photo,
                    unsent_at: m.unsent_at,
                });
            }
            ev.chat = Some(cs);
        }
        Ok(ev)
    }

    async fn keep(&self, key: &str, bucket: &str, dst: &str) -> EvidenceObject {
        match self.consumers.objects.copy(key, dst).await {
            Ok(()) => EvidenceObject {
                key: dst.to_owned(),
                bucket: bucket.to_owned(),
                copied: true,
            },
            Err(e) => {
                tracing::warn!(key, error = %e, "safety: evidence copy failed");
                EvidenceObject {
                    key: key.to_owned(),
                    bucket: bucket.to_owned(),
                    copied: false,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use crate::app::testing::{Harness, new_id};
    use crate::app::{ChatMessage, ProfileText, SourcePhoto};

    fn photo(id: &str, key: &str, position: i32) -> SourcePhoto {
        SourcePhoto {
            id: id.to_owned(),
            position,
            moderation_status: "APPROVED".into(),
            key: key.to_owned(),
            bucket: "bkt".into(),
        }
    }

    fn msg(id: &str, photo_key: Option<&str>) -> ChatMessage {
        ChatMessage {
            id: id.to_owned(),
            sender_id: "s".into(),
            kind: if photo_key.is_some() { "PHOTO" } else { "TEXT" }.into(),
            text: photo_key.is_none().then(|| "hi".to_owned()),
            created_at: chrono::Utc.with_ymd_and_hms(2026, 11, 8, 11, 0, 0).unwrap(),
            photo_status: photo_key.map(|_| "APPROVED".to_owned()),
            photo_key: photo_key.map(str::to_owned),
            photo_bucket: photo_key.map(|_| "bkt".to_owned()),
            unsent_at: None,
        }
    }

    #[tokio::test]
    async fn take_evidence_rules() {
        let h = Harness::new();
        let target = new_id();
        h.snapshots.0.lock().unwrap().insert(
            target.clone(),
            (
                Some(ProfileText {
                    first_name: Some("An".into()),
                }),
                vec![
                    photo("p1", "photos/a.jpg", 0),
                    photo("p2", "photos/b.jpg", 1),
                ],
            ),
        );
        h.objects.fail.lock().unwrap().insert("photos/b.jpg".into());
        let cid = new_id();
        h.conversations.messages.lock().unwrap().insert(
            cid.clone(),
            vec![msg("m1", None), msg("m2", Some("chat/c.jpg"))],
        );

        let ev = h.cases.take_evidence(&target, Some(&cid)).await.unwrap();
        let profile = ev.profile.as_ref().unwrap();
        assert_eq!(profile.first_name.as_deref(), Some("An"));
        assert_eq!(profile.photos.len(), 2);
        // copied under evidence/<uuid>/, one folder per filing
        let first = &profile.photos[0].object;
        assert!(first.copied);
        assert_eq!(first.bucket, "bkt");
        let rest = first.key.strip_prefix("evidence/").unwrap();
        let (folder, tail) = rest.split_once('/').unwrap();
        assert!(oxb_kernel_core::ids::valid(folder));
        assert_eq!(tail, "profile/p1");
        // a failed copy keeps the original
        let second = &profile.photos[1].object;
        assert!(!second.copied);
        assert_eq!(second.key, "photos/b.jpg");
        assert_eq!(profile.photos[1].photo_id, "p2");
        assert_eq!(profile.photos[1].position, 1);
        // chat messages in order, the photo one copied into the same folder
        let chat = ev.chat.as_ref().unwrap();
        assert_eq!(chat.conversation_id, cid);
        assert!(!chat.purged);
        assert_eq!(
            chat.messages
                .iter()
                .map(|m| m.id.as_str())
                .collect::<Vec<_>>(),
            vec!["m1", "m2"]
        );
        assert!(chat.messages[0].photo.is_none());
        let kept = chat.messages[1].photo.as_ref().unwrap();
        assert!(kept.copied);
        assert_eq!(kept.key, format!("evidence/{folder}/chat/m2"));
        let copies = h.objects.copies.lock().unwrap().clone();
        assert_eq!(copies.len(), 2);

        // the row carries both documents
        let row = ev.row("r1", chrono::Utc::now()).unwrap();
        assert_eq!(row.report_id, "r1");
        assert_eq!(row.profile_snapshot.unwrap()["photos"][0]["copied"], true);
        assert_eq!(row.chat_snapshot.unwrap()["messages"][1]["id"], "m2");

        // a conversation that is gone and empty is marked purged; no text, no profile
        let gone = new_id();
        h.conversations.gone.lock().unwrap().insert(gone.clone());
        let ev = h.cases.take_evidence(&new_id(), Some(&gone)).await.unwrap();
        assert!(ev.profile.is_none());
        let chat = ev.chat.unwrap();
        assert!(chat.purged);
        assert!(chat.messages.is_empty());
        // no conversation: no chat document
        let ev = h.cases.take_evidence(&target, None).await.unwrap();
        assert!(ev.chat.is_none());
    }
}
