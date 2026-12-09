//! `adminReport` (MOD-14, MOD-27): the case page of a report; opening it logs `evidence.view`.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use serde_json::{Value, json};

use super::audit::Entry;
use super::reports::{AUDIT_EVIDENCE_VIEW, ENTITY_REPORT};
use super::{Meta, ReportItem, UseCases};
use crate::domain::{Action, IMAGE_URL_TTL, SnapshotRow};

/// A signed image of an evidence snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct EvidencePhoto {
    pub photo_id: Option<String>,
    pub url: String,
}

/// One snapshot of a report; the chat part needs `evidence:read` (MOD-34).
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    pub id: String,
    pub profile_snapshot: Option<Value>,
    pub chat_snapshot: Option<Value>,
    pub photos: Vec<EvidencePhoto>,
    pub chat_photos: Vec<EvidencePhoto>,
    pub chat_voices: Vec<EvidencePhoto>,
    pub created_at: DateTime<Utc>,
}

/// A report with its evidence, the target's other reports and sanctions (MOD-14).
#[derive(Debug, Clone, PartialEq)]
pub struct ReportDetail {
    pub report: ReportItem,
    pub reporter_first_name: Option<String>,
    pub evidence: Vec<Evidence>,
    pub target_reports: Vec<ReportItem>,
    pub target_actions: Vec<Action>,
}

const OTHERS_SHOWN: i64 = 50;

/// A string field under any of the spellings the snapshots were written with.
fn text<'a>(v: &'a Value, names: &[&str]) -> Option<&'a str> {
    names
        .iter()
        .find_map(|n| v.get(*n).and_then(Value::as_str))
        .filter(|s| !s.is_empty())
}

fn field<'a>(v: &'a Value, names: &[&str]) -> Option<&'a Value> {
    names
        .iter()
        .find_map(|n| v.get(*n))
        .filter(|x| !x.is_null())
}

impl UseCases {
    /// Reads the case; `can_read_evidence` shows the chat part.
    pub async fn admin_report(
        &self,
        actor_id: &str,
        id: &str,
        can_read_evidence: bool,
        meta: &Meta,
    ) -> Result<ReportDetail, AppError> {
        let reports = &self.consumers.reports;
        let conn = || self.db.conn();
        let r = reports
            .report(conn(), id)
            .await?
            .ok_or_else(|| AppError::not_found(""))?;
        let snaps = reports.snapshots(conn(), &r.id).await?;
        let others = reports
            .reports_of_target(conn(), &r.reported_id, &r.id, OTHERS_SHOWN)
            .await?;
        let actions = self
            .repo
            .actions_of(conn(), &r.reported_id, OTHERS_SHOWN)
            .await?;
        let mut rows = vec![r.clone()];
        rows.extend(others);
        let mut items = self.report_items(&rows).await?;
        let target_reports = items.split_off(1);
        let reporter = self
            .consumers
            .accounts
            .states(std::slice::from_ref(&r.reporter_id))
            .await?;
        let mut evidence = Vec::with_capacity(snaps.len());
        let mut has_chat = false;
        for sn in &snaps {
            let (ev, chat) = self.evidence(sn, can_read_evidence).await;
            has_chat = has_chat || chat;
            evidence.push(ev);
        }
        let detail = ReportDetail {
            report: items.remove(0),
            reporter_first_name: reporter.get(&r.reporter_id).and_then(|s| s.name.clone()),
            evidence,
            target_reports,
            target_actions: actions,
        };
        self.record_quietly(
            meta,
            Entry {
                actor_id: Some(actor_id),
                action: AUDIT_EVIDENCE_VIEW,
                entity: ENTITY_REPORT,
                entity_id: r.id.clone(),
                target_user_id: Some(&r.reported_id),
                before: None,
                after: Some(json!({
                    "reportedId": r.reported_id,
                    "chat": can_read_evidence && has_chat,
                })),
            },
        )
        .await;
        Ok(detail)
    }

    /// Signs the images of one snapshot; the bool is whether its chat part was shown.
    async fn evidence(&self, sn: &SnapshotRow, can_read_evidence: bool) -> (Evidence, bool) {
        let mut ev = Evidence {
            id: sn.id.clone(),
            profile_snapshot: None,
            chat_snapshot: None,
            photos: Vec::new(),
            chat_photos: Vec::new(),
            chat_voices: Vec::new(),
            created_at: sn.created_at,
        };
        if let Some(p) = sn.profile_snapshot.as_ref().filter(|p| !p.is_null()) {
            ev.profile_snapshot = Some(p.clone());
            if let Some(photos) = field(p, &["photos", "Photos"]).and_then(Value::as_array) {
                for ph in photos {
                    let id = text(ph, &["photoId", "PhotoID", "photo_id"]).unwrap_or("");
                    let key = text(ph, &["key", "Key"]).unwrap_or("");
                    self.append_signed(&mut ev.photos, Some(id.to_owned()), key)
                        .await;
                }
            }
        }
        let Some(chat) = sn
            .chat_snapshot
            .as_ref()
            .filter(|c| !c.is_null() && can_read_evidence)
        else {
            return (ev, false);
        };
        ev.chat_snapshot = Some(chat.clone());
        if let Some(msgs) = field(chat, &["messages", "Messages"]).and_then(Value::as_array) {
            for m in msgs {
                let id = text(m, &["id", "ID"]).unwrap_or("").to_owned();
                if let Some(k) =
                    field(m, &["photo", "Photo"]).and_then(|o| text(o, &["key", "Key"]))
                {
                    self.append_signed(&mut ev.chat_photos, Some(id.clone()), k)
                        .await;
                }
                if let Some(k) =
                    field(m, &["voice", "Voice"]).and_then(|o| text(o, &["key", "Key"]))
                {
                    self.append_signed(&mut ev.chat_voices, Some(id.clone()), k)
                        .await;
                }
            }
        }
        (ev, true)
    }

    async fn append_signed(&self, list: &mut Vec<EvidencePhoto>, id: Option<String>, key: &str) {
        match self.storage.presign_get(key, IMAGE_URL_TTL).await {
            Ok(url) => list.push(EvidencePhoto { photo_id: id, url }),
            Err(e) => tracing::warn!(key, error = %e, "moderation: signing evidence failed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::app::Meta;
    use crate::app::testing::{Harness, new_id};
    use crate::domain::SnapshotRow;
    use oxb_kernel_core::enums::ModerationActionType as T;

    #[tokio::test]
    async fn admin_report_rules() {
        let Some(h) = Harness::with_db() else { return };
        let staff = h.staffer("staff@example.test");
        let (reporter, target) = (h.user(), h.user());
        let r = h.report(&reporter, &target, "OPEN", 30);
        let other = h.report(&h.user(), &target, "OPEN", 20);
        h.act(&target, T::Warn, None).await;
        h.reports.snapshots.lock().unwrap().insert(
            r.id.clone(),
            vec![SnapshotRow {
                id: new_id(),
                profile_snapshot: Some(json!({ "name": "Bob", "photos": [
                    { "photoId": "p1", "key": "photos/p1.jpg" },
                    { "PhotoID": "p2", "Key": "photos/p2.jpg" },
                ]})),
                chat_snapshot: Some(json!({ "messages": [
                    { "id": "m1", "photo": { "key": "chat/m1.jpg" } },
                    { "id": "m2", "voice": { "key": "chat/m2.m4a" } },
                    { "id": "m3", "body": "text only" },
                ]})),
                created_at: h.clock.now(),
            }],
        );
        let meta = Meta::default();
        let url = |k: &str| format!("memory://test-bucket/{k}?get");

        let full = h
            .cases
            .admin_report(&staff, &r.id, true, &meta)
            .await
            .unwrap();
        assert_eq!(full.report.id, r.id);
        assert_eq!(full.reporter_first_name.as_deref(), Some("Ann"));
        assert_eq!(full.target_reports.len(), 1);
        assert_eq!(full.target_reports[0].id, other.id);
        assert_eq!(full.target_actions.len(), 1);
        let ev = &full.evidence[0];
        assert!(ev.profile_snapshot.is_some() && ev.chat_snapshot.is_some());
        let photos: Vec<_> = ev
            .photos
            .iter()
            .map(|p| (p.photo_id.clone().unwrap(), p.url.clone()))
            .collect();
        assert_eq!(
            photos,
            vec![
                ("p1".to_owned(), url("photos/p1.jpg")),
                ("p2".to_owned(), url("photos/p2.jpg"))
            ]
        );
        assert_eq!(ev.chat_photos.len(), 1);
        assert_eq!(
            (
                ev.chat_photos[0].photo_id.as_deref(),
                ev.chat_photos[0].url.as_str()
            ),
            (Some("m1"), url("chat/m1.jpg").as_str())
        );
        assert_eq!(
            (
                ev.chat_voices[0].photo_id.as_deref(),
                ev.chat_voices[0].url.as_str()
            ),
            (Some("m2"), url("chat/m2.m4a").as_str())
        );

        // Without evidence:read the chat part is left out; the profile images stay.
        let part = h
            .cases
            .admin_report(&staff, &r.id, false, &meta)
            .await
            .unwrap();
        let ev = &part.evidence[0];
        assert!(
            ev.chat_snapshot.is_none() && ev.chat_photos.is_empty() && ev.chat_voices.is_empty()
        );
        assert_eq!(ev.photos.len(), 2);

        // Each opening logs evidence.view with whether the chat was shown.
        let rows = h.audit_of("evidence.view");
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|e| e.entity_id.as_deref() == Some(r.id.as_str()))
        );
        let chat: Vec<_> = rows
            .iter()
            .map(|e| e.after_state.as_ref().unwrap()["chat"].clone())
            .collect();
        assert_eq!(chat, vec![json!(true), json!(false)]);

        // A report without a snapshot has no evidence; an unknown one is 404 and logs nothing.
        let bare = h.report(&reporter, &h.user(), "OPEN", 1);
        let c = h
            .cases
            .admin_report(&staff, &bare.id, true, &meta)
            .await
            .unwrap();
        assert!(c.evidence.is_empty());
        let e = h
            .cases
            .admin_report(&staff, &new_id(), true, &meta)
            .await
            .unwrap_err();
        assert_eq!(e.status(), 404);
        assert_eq!(h.audit_of("evidence.view").len(), 3);
    }
}
