use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Write};

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use oxb_infra_mailer::Data;
use oxb_infra_queue::{EnqueueOptions, JobError, JobResult, QueueExt};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::DataExportStatus;
use serde_json::{Map, Value, json};
use zip::write::SimpleFileOptions;

use super::UseCases;
use super::exports::{ExportContent, ExportFile, ExportRecord};
use crate::domain::jobs::{
    BUILD_DATA_EXPORT, BuildDataExportPayload, EXPORT_TRIES, EXPORT_TTL_DAYS,
};
use crate::domain::{User, contact_email};

/// `README.txt` of the archive, word for word (a client and support rely on it).
const EXPORT_README: &str = "Boilerplate: a copy of your personal data

account.json                 your account and linked sign-in methods
photos/                      your photos (originals) and photos.json
messages.json                the messages you sent
blocks_reports_made.json     blocks you made and reports you filed
consents.json                the documents you accepted
subscriptions.json           your store purchases and entitlements

Not included: messages you received, reports about you, moderation notes and
internal flags, and other members' personal data beyond a first name.
";

impl UseCases {
    /// Enqueues `users.build-data-export`; a second enqueue with the same id while the first waits
    /// is a no-op (ENG-484).
    pub async fn enqueue_build_data_export(
        &self,
        payload: &BuildDataExportPayload,
    ) -> Result<String, AppError> {
        self.jobs
            .enqueue_json(
                BUILD_DATA_EXPORT,
                payload,
                EnqueueOptions::new()
                    .dedupe_id(format!("{BUILD_DATA_EXPORT}:{}", payload.export_id)),
            )
            .await
            .map_err(AppError::internal)
    }

    /// The run of `users.build-data-export`: builds the ZIP, stores it, marks the row ready and
    /// mails the link (ACC-141, ACC-142). When the last attempt fails the member can ask again at
    /// once (ACC-144). Idempotent: delivery is at least once (ENG-485).
    pub async fn run_build_data_export(
        &self,
        payload: BuildDataExportPayload,
        attempt: u32,
    ) -> JobResult {
        let result = self.build_data_export(&payload.export_id).await;
        if let Err(e) = &result
            && (attempt >= EXPORT_TRIES || e.is_permanent())
            && let Err(fe) = self
                .exports_repo
                .mark_export_failed(self.db.conn(), &payload.export_id)
                .await
        {
            tracing::warn!(export_id = %payload.export_id, error = %fe, "users: export not marked failed");
        }
        result
    }

    async fn build_data_export(&self, export_id: &str) -> JobResult {
        let retry = |e: AppError| JobError::retry(e.to_string());
        let Some(row) = self
            .exports_repo
            .find_export(self.db.conn(), export_id)
            .await
            .map_err(|e| retry(e.into()))?
        else {
            return Ok(());
        };
        // Already done (retry after the mail step), or gone (account purged): nothing to build.
        if row.status != DataExportStatus::Pending.as_str() {
            return Ok(());
        }
        let member = self
            .repo
            .find_user(self.db.conn(), &row.user_id)
            .await
            .map_err(|e| retry(e.into()))?
            .ok_or_else(|| JobError::permanent("not found"))?;
        let files = self.member_files(&member).await.map_err(retry)?;
        let body = zip_archive(&files).map_err(retry)?;
        let key = format!("exports/{}/{export_id}.zip", row.user_id);
        self.storage
            .put(&key, body.clone(), "application/zip")
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let ready_at = self.clock.now();
        let expires_at = ready_at + TimeDelta::days(EXPORT_TTL_DAYS);
        self.exports_repo
            .mark_export_ready(
                self.db.conn(),
                export_id,
                ready_at,
                expires_at,
                &key,
                self.storage.bucket(),
                i32::try_from(body.len()).unwrap_or(i32::MAX),
            )
            .await
            .map_err(|e| retry(e.into()))?;
        self.notify_export_ready(&member, expires_at).await;
        tracing::info!(export_id, bytes = body.len(), "data_export_ready");
        Ok(())
    }

    /// Mails the link; the file is stored, so a mail failure never fails the export.
    async fn notify_export_ready(&self, member: &User, expires_at: DateTime<Utc>) {
        let Some(to) = contact_email(member) else {
            return;
        };
        let locale = if member.locale == "vi" { "vi" } else { "en" };
        let mut data = Data::new();
        data.insert(
            "downloadUrl".into(),
            json!(format!("{}/app/settings/data", self.public_web_url)),
        );
        data.insert(
            "expiresAt".into(),
            json!(expires_at.to_rfc3339_opts(SecondsFormat::Secs, true)),
        );
        data.insert("locale".into(), json!(locale));
        if let Err(e) = self.mail.send("data-export-ready", to, &data).await {
            tracing::warn!(user_id = %member.id, error = %e, "data_export_mail_failed");
        }
    }

    /// Every file of a member: `account.json`, `consents.json` and the modules'.
    async fn member_files(&self, m: &User) -> Result<Vec<ExportFile>, AppError> {
        let mut files = self.own_files(m).await?;
        files.extend(self.module_files(&m.id).await?);
        Ok(files)
    }

    /// `account.json` and `consents.json`.
    async fn own_files(&self, m: &User) -> Result<Vec<ExportFile>, AppError> {
        let identities = self
            .exports_repo
            .identities_of(self.db.conn(), &m.id)
            .await?;
        let consents = self.exports_repo.consents_of(self.db.conn(), &m.id).await?;
        let methods: Vec<Value> = identities
            .iter()
            .map(|i| {
                json!({
                    "email": i.email,
                    "linkedAt": go_time(i.created_at),
                    "provider": i.provider,
                })
            })
            .collect();
        let account = json!({
            "createdAt": go_time(m.created_at),
            "email": m.email,
            "firstName": m.first_name,
            "id": m.id,
            "locale": m.locale,
            "onboardingCompletedAt": m.onboarding_completed_at.map(go_time),
            "phone": m.phone,
            "signInMethods": methods,
            "status": m.status,
            "timeZone": m.time_zone,
        });
        let accepted: Vec<Value> = consents
            .iter()
            .map(|c| {
                json!({
                    "acceptedAt": go_time(c.accepted_at),
                    "appVersion": c.app_version,
                    "document": c.document,
                    "platform": c.platform,
                    "version": c.version,
                })
            })
            .collect();
        Ok(vec![
            ExportFile::json("account.json", account),
            ExportFile::json("consents.json", Value::Array(accepted)),
        ])
    }

    /// The files of the other modules, each other member named by first name (ACC-141).
    async fn module_files(&self, user_id: &str) -> Result<Vec<ExportFile>, AppError> {
        let x = &self.consumers.exports;
        let pics = x.photos(user_id).await?;
        let messages = x.messages(user_id).await?;
        let made = x.safety(user_id).await?;
        let subs = x.subscriptions(user_id).await?;

        let others: Vec<String> = made
            .blocks
            .iter()
            .chain(&made.reports)
            .map(|r| r.ref_id.clone())
            .collect();
        let names = self.first_names(&others).await?;

        let mut files = vec![ExportFile::json("photos/photos.json", pics.photos)];
        files.extend(pics.bodies);
        files.push(ExportFile::json(
            "messages.json",
            Value::Array(messages.into_iter().map(|r| r.row).collect()),
        ));
        let blocks = with_names(made.blocks, "firstName", &names);
        let reports = with_names(made.reports, "aboutFirstName", &names);
        files.push(ExportFile::json(
            "blocks_reports_made.json",
            json!({ "blocks": blocks, "reports": reports }),
        ));
        files.push(ExportFile::json("subscriptions.json", subs));
        Ok(files)
    }

    /// The first names of the members among `ids` that still exist (`None` when unset).
    async fn first_names(
        &self,
        ids: &[String],
    ) -> Result<HashMap<String, Option<String>>, AppError> {
        let mut seen = HashSet::new();
        let uniq: Vec<String> = ids
            .iter()
            .filter(|i| seen.insert(i.as_str()))
            .cloned()
            .collect();
        if uniq.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = self.repo.find_users(self.db.conn(), &uniq).await?;
        Ok(rows.into_iter().map(|u| (u.id, u.first_name)).collect())
    }
}

/// Each row as an object with the first name of its member next to it.
fn with_names(
    rows: Vec<ExportRecord>,
    field: &str,
    names: &HashMap<String, Option<String>>,
) -> Vec<Value> {
    rows.into_iter()
        .map(|r| {
            let mut obj = match r.row {
                Value::Object(m) => m,
                _ => Map::new(),
            };
            let name = names.get(&r.ref_id).cloned().flatten();
            obj.insert(field.to_owned(), json!(name));
            Value::Object(obj)
        })
        .collect()
}

/// `README.txt` then every file, JSON indented by two spaces.
fn zip_archive(files: &[ExportFile]) -> Result<Vec<u8>, AppError> {
    let mut zw = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default();
    let mut write = |name: &str, data: &[u8]| -> Result<(), AppError> {
        zw.start_file(name, opts).map_err(AppError::internal)?;
        zw.write_all(data).map_err(AppError::internal)
    };
    write("README.txt", EXPORT_README.as_bytes())?;
    for f in files {
        match &f.content {
            ExportContent::Json(v) => write(
                &f.name,
                &serde_json::to_vec_pretty(v).map_err(AppError::internal)?,
            )?,
            ExportContent::Body(b) => write(&f.name, b)?,
        }
    }
    Ok(zw.finish().map_err(AppError::internal)?.into_inner())
}

/// A time as RFC 3339 UTC, fractional seconds without trailing zeros.
fn go_time(t: DateTime<Utc>) -> String {
    let base = t.format("%Y-%m-%dT%H:%M:%S").to_string();
    let frac = format!("{:09}", t.timestamp_subsec_nanos());
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        format!("{base}Z")
    } else {
        format!("{base}.{frac}Z")
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;
    #[tokio::test]
    async fn build_data_export_job() {
        use crate::app::{DataExportRepository, Repository};
        use crate::domain::jobs::BuildDataExportPayload;
        use crate::infra::PgDataExports;
        use oxb_infra_storage::ObjectStore;
        use std::io::Read;
        let Some((h, db)) = Harness::pg() else { return };
        let member = seed_member(&db, "ACTIVE").await;
        let other = seed_member(&db, "ACTIVE").await;
        *h.module_exports.blocked.lock().unwrap() = Some(other);
        oxb_kernel_testkit::exec(
            &db,
            "INSERT INTO consents (id, user_id, document, version) VALUES ($1::uuid, $2::uuid, 'TERMS', 'v1')",
            &[oxb_kernel_core::ids::new_string().as_str().into(), (&member).into()],
        )
        .await;
        let eid = oxb_kernel_core::ids::new_string();
        PgDataExports
            .create_export(db.conn(), &eid, &member, h.clock.now())
            .await
            .unwrap();
        let job = || BuildDataExportPayload {
            export_id: eid.clone(),
        };

        h.cases.run_build_data_export(job(), 1).await.unwrap();
        let row = PgDataExports
            .find_export(db.conn(), &eid)
            .await
            .unwrap()
            .unwrap();
        let key = format!("exports/{member}/{eid}.zip");
        assert_eq!(row.status, "READY");
        assert_eq!(row.storage_key.as_deref(), Some(key.as_str()));
        assert_eq!(row.ready_at, Some(h.clock.now()));
        assert_eq!(
            row.expires_at,
            Some(h.clock.now() + chrono::TimeDelta::days(7))
        );
        let body = h.storage.get(&key).await.unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(body)).unwrap();
        let mut names: Vec<String> = zip.file_names().map(str::to_owned).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "README.txt",
                "account.json",
                "blocks_reports_made.json",
                "consents.json",
                "messages.json",
                "photos/p1.jpg",
                "photos/photos.json",
                "subscriptions.json",
            ]
        );
        let mut blocks = String::new();
        zip.by_name("blocks_reports_made.json")
            .unwrap()
            .read_to_string(&mut blocks)
            .unwrap();
        assert!(blocks.contains("\"firstName\": \"Lan\""), "{blocks}");
        let mut consents = String::new();
        zip.by_name("consents.json")
            .unwrap()
            .read_to_string(&mut consents)
            .unwrap();
        assert!(consents.contains("\"document\": \"TERMS\""), "{consents}");
        let email = crate::infra::PgStore
            .find_user(db.conn(), &member)
            .await
            .unwrap()
            .unwrap()
            .email;
        assert_eq!(h.mail.to(&email).len(), 1, "data-export-ready mailed");

        // Not PENDING any more (a redelivery) and no such row: no-ops, no second mail.
        h.cases.run_build_data_export(job(), 2).await.unwrap();
        h.cases
            .run_build_data_export(
                BuildDataExportPayload {
                    export_id: oxb_kernel_core::ids::new_string(),
                },
                1,
            )
            .await
            .unwrap();
        assert_eq!(h.mail.sent().len(), 1);

        // A failing build retries until the last attempt, which marks the export FAILED.
        let eid2 = oxb_kernel_core::ids::new_string();
        PgDataExports
            .create_export(db.conn(), &eid2, &member, h.clock.now())
            .await
            .unwrap();
        h.module_exports
            .fail
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let again = |n| {
            h.cases.run_build_data_export(
                BuildDataExportPayload {
                    export_id: eid2.clone(),
                },
                n,
            )
        };
        assert!(again(1).await.is_err());
        assert_eq!(
            PgDataExports
                .find_export(db.conn(), &eid2)
                .await
                .unwrap()
                .unwrap()
                .status,
            "PENDING"
        );
        assert!(again(3).await.is_err());
        assert_eq!(
            PgDataExports
                .find_export(db.conn(), &eid2)
                .await
                .unwrap()
                .unwrap()
                .status,
            "FAILED"
        );
    }

    #[tokio::test]
    async fn enqueue_build_data_export_dedupe() {
        use crate::domain::jobs::BuildDataExportPayload;
        let h = Harness::new();
        let id = h
            .cases
            .enqueue_build_data_export(&BuildDataExportPayload {
                export_id: "e1".into(),
            })
            .await
            .unwrap();
        assert_eq!(id, "users.build-data-export:e1");
        let jobs = h.queue.jobs.lock().unwrap();
        assert_eq!(jobs[0].name, "users.build-data-export");
        assert_eq!(
            jobs[0].dedupe_id.as_deref(),
            Some("users.build-data-export:e1")
        );
        assert_eq!(jobs[0].payload, serde_json::json!({"exportId": "e1"}));
    }

    #[test]
    fn go_time_format() {
        use chrono::{TimeZone, Utc};
        let at = |n| {
            Utc.with_ymd_and_hms(2026, 11, 8, 6, 5, 4).unwrap() + chrono::TimeDelta::nanoseconds(n)
        };
        assert_eq!(super::go_time(at(0)), "2026-11-08T06:05:04Z");
        assert_eq!(super::go_time(at(500_000_000)), "2026-11-08T06:05:04.5Z");
        assert_eq!(super::go_time(at(120_000_000)), "2026-11-08T06:05:04.12Z");
        assert_eq!(
            super::go_time(at(123_456_789)),
            "2026-11-08T06:05:04.123456789Z"
        );
        assert_eq!(super::go_time(at(1_000)), "2026-11-08T06:05:04.000001Z");
    }
}
