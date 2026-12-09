//! The `UseCases` harness of the unit tests (RB-7.16): an in-memory repository and fake consumers,
//! a fixed clock, a recording announcer and event publisher. A use case that opens a transaction
//! needs a real connection (`TEST_DATABASE_URL`, a Postgres migrated by `oxb_bin_cli migrate`): the
//! fake repository ignores it, so [`Harness::with_db`] skips when it is unset; [`Harness::pg`]
//! swaps in `PgChats` and the Postgres outbox for the integration tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use oxb_infra_cache::Cache;
use oxb_infra_cache::memory::MemoryCache;
use oxb_infra_events::{EventsError, PostgresOutbox, Publisher};
use oxb_infra_observability::NoopAnalytics;
use oxb_infra_queue::{BoxFuture, QueueService};
use oxb_infra_ratelimit::FixedWindow;
use oxb_kernel_core::{AppError, Clock, ids};
use oxb_kernel_db::{Conn, Db, DbError, DbOptions, Tx};
use oxb_kernel_http::{Guards, MemberPrincipal, MemberValidator};

use super::*;
use crate::domain::{Conversation, ConversationRow, Member, Message, ordered_pair};
use crate::infra::PgChats;

/// The retention job takes every old row of the table, so its tests run one at a time.
pub static RETENTION_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A fresh id.
pub fn new_id() -> String {
    ids::new_string()
}

/// Lets the work a commit spawned (`after_commit`) run.
pub async fn settle() {
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
}

/// A clock that only moves when the test says so.
pub struct FixedClock(pub Mutex<DateTime<Utc>>);

impl FixedClock {
    pub fn at_noon() -> Arc<Self> {
        Arc::new(Self(Mutex::new(
            Utc.with_ymd_and_hms(2026, 11, 8, 12, 0, 0).unwrap(),
        )))
    }
    pub fn advance(&self, by: std::time::Duration) {
        *self.0.lock().unwrap() += chrono::Duration::from_std(by).unwrap();
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// `conversations` and `messages` in memory. The retention, export and count stores are covered on
/// Postgres, so they are a test bug when reached here.
#[derive(Default)]
pub struct FakeRepo {
    pub conversations: Mutex<Vec<ConversationRow>>,
    pub messages: Mutex<Vec<Message>>,
    /// A message that "wins the race": the next `create_message` stores it and answers false.
    pub race: Mutex<Option<Message>>,
}

fn cmp_member(c: &ConversationRow, user: &str) -> bool {
    c.conversation.user_low_id == user || c.conversation.user_high_id == user
}

#[async_trait]
impl Repository for FakeRepo {
    async fn conversation(
        &self,
        _: Conn<'_>,
        id: &str,
    ) -> Result<Option<ConversationRow>, DbError> {
        Ok(self
            .conversations
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.conversation.id == id)
            .cloned())
    }
    async fn conversation_id_of_pair(
        &self,
        _: Conn<'_>,
        low: &str,
        high: &str,
    ) -> Result<Option<String>, DbError> {
        Ok(self
            .conversations
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.conversation.user_low_id == low && c.conversation.user_high_id == high)
            .map(|c| c.conversation.id.clone()))
    }
    async fn list_conversations(
        &self,
        _: Conn<'_>,
        user_id: &str,
        after: Option<(DateTime<Utc>, String)>,
        limit: i64,
    ) -> Result<Vec<ConversationRow>, DbError> {
        let mut rows: Vec<ConversationRow> = self
            .conversations
            .lock()
            .unwrap()
            .iter()
            .filter(|c| {
                cmp_member(c, user_id)
                    && c.conversation.closed_at.is_none()
                    && c.conversation.last_message_at.is_some()
            })
            .filter(|c| match &after {
                None => true,
                Some((at, id)) => {
                    (
                        c.conversation.last_message_at.unwrap(),
                        c.conversation.id.clone(),
                    ) < (*at, id.clone())
                }
            })
            .cloned()
            .collect();
        rows.sort_by(|a, b| {
            (b.conversation.last_message_at, &b.conversation.id)
                .cmp(&(a.conversation.last_message_at, &a.conversation.id))
        });
        rows.truncate(limit as usize);
        Ok(rows)
    }
    async fn messages_by_id(
        &self,
        _: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, Message>, DbError> {
        Ok(self
            .messages
            .lock()
            .unwrap()
            .iter()
            .filter(|m| ids.contains(&m.id) && m.deleted_at.is_none())
            .map(|m| (m.id.clone(), m.clone()))
            .collect())
    }
    async fn unread_rows(
        &self,
        _: Conn<'_>,
        user_id: &str,
        conversation_ids: Option<&[String]>,
    ) -> Result<Vec<UnreadRow>, DbError> {
        let convs = self.conversations.lock().unwrap();
        let msgs = self.messages.lock().unwrap();
        let mut out: Vec<UnreadRow> = Vec::new();
        for c in convs.iter().filter(|c| {
            cmp_member(c, user_id)
                && c.conversation.closed_at.is_none()
                && conversation_ids.is_none_or(|ids| ids.contains(&c.conversation.id))
        }) {
            let read = c
                .members
                .iter()
                .find(|m| m.user_id == user_id)
                .and_then(|m| m.last_read_message_id.clone());
            for m in msgs.iter().filter(|m| {
                m.conversation_id == c.conversation.id
                    && m.sender_id != user_id
                    && m.deleted_at.is_none()
                    && m.unsent_at.is_none()
                    && (m.photo_status.is_none() || m.photo_status.as_deref() == Some("APPROVED"))
                    && read.as_ref().is_none_or(|r| m.id > *r)
            }) {
                match out
                    .iter_mut()
                    .find(|u| u.conversation_id == m.conversation_id && u.sender_id == m.sender_id)
                {
                    Some(u) => u.count += 1,
                    None => out.push(UnreadRow {
                        conversation_id: m.conversation_id.clone(),
                        sender_id: m.sender_id.clone(),
                        count: 1,
                    }),
                }
            }
        }
        Ok(out)
    }
    async fn list_messages(&self, _: Conn<'_>, q: &MessageQuery) -> Result<Vec<Message>, DbError> {
        let mut rows: Vec<Message> = self
            .messages
            .lock()
            .unwrap()
            .iter()
            .filter(|m| {
                m.conversation_id == q.conversation_id
                    && m.deleted_at.is_none()
                    && (m.sender_id == q.viewer_id
                        || m.photo_status.is_none()
                        || m.photo_status.as_deref() == Some("APPROVED"))
                    && match (&q.after, &q.before) {
                        (Some(a), _) => m.id > *a,
                        (None, Some(b)) => m.id < *b,
                        _ => true,
                    }
            })
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        if q.after.is_none() {
            rows.reverse();
        }
        rows.truncate(q.limit as usize);
        Ok(rows)
    }
    async fn message(&self, _: Conn<'_>, id: &str) -> Result<Option<Message>, DbError> {
        Ok(self
            .messages
            .lock()
            .unwrap()
            .iter()
            .find(|m| m.id == id)
            .cloned())
    }
    async fn message_by_client_id(
        &self,
        _: Conn<'_>,
        sender_id: &str,
        client_message_id: &str,
    ) -> Result<Option<Message>, DbError> {
        Ok(self
            .messages
            .lock()
            .unwrap()
            .iter()
            .find(|m| m.sender_id == sender_id && m.client_message_id == client_message_id)
            .cloned())
    }
    async fn create_message(&self, _: Conn<'_>, m: &Message, bump: bool) -> Result<bool, DbError> {
        if let Some(winner) = self.race.lock().unwrap().take() {
            self.messages.lock().unwrap().push(winner);
            return Ok(false);
        }
        let mut msgs = self.messages.lock().unwrap();
        if msgs
            .iter()
            .any(|x| x.sender_id == m.sender_id && x.client_message_id == m.client_message_id)
        {
            return Ok(false);
        }
        msgs.push(m.clone());
        if bump {
            let mut convs = self.conversations.lock().unwrap();
            if let Some(c) = convs
                .iter_mut()
                .find(|c| c.conversation.id == m.conversation_id)
                && c.conversation
                    .last_message_id
                    .as_ref()
                    .is_none_or(|l| *l < m.id)
            {
                c.conversation.last_message_id = Some(m.id.clone());
                c.conversation.last_message_at = Some(m.created_at);
                c.conversation.updated_at = m.created_at;
            }
        }
        Ok(true)
    }
    async fn mark_unsent(
        &self,
        _: Conn<'_>,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Message>, DbError> {
        let mut msgs = self.messages.lock().unwrap();
        Ok(msgs
            .iter_mut()
            .find(|m| m.id == id && m.deleted_at.is_none())
            .map(|m| {
                m.unsent_at.get_or_insert(at);
                m.clone()
            }))
    }
    async fn open_for_pair(
        &self,
        _: Conn<'_>,
        id: &str,
        low: &str,
        high: &str,
        at: DateTime<Utc>,
    ) -> Result<(String, bool), DbError> {
        let mut convs = self.conversations.lock().unwrap();
        if let Some(c) = convs
            .iter()
            .find(|c| c.conversation.user_low_id == low && c.conversation.user_high_id == high)
        {
            return Ok((c.conversation.id.clone(), false));
        }
        let member = |u: &str| Member {
            conversation_id: id.to_owned(),
            user_id: u.to_owned(),
            last_read_message_id: None,
            last_read_at: None,
            created_at: at,
        };
        convs.push(ConversationRow {
            conversation: Conversation {
                id: id.to_owned(),
                user_low_id: low.to_owned(),
                user_high_id: high.to_owned(),
                last_message_at: None,
                last_message_id: None,
                created_at: at,
                closed_at: None,
                updated_at: at,
            },
            members: vec![member(low), member(high)],
        });
        Ok((id.to_owned(), true))
    }
    async fn visible_message(
        &self,
        _: Conn<'_>,
        conversation_id: &str,
        message_id: &str,
        viewer_id: &str,
    ) -> Result<bool, DbError> {
        Ok(self.messages.lock().unwrap().iter().any(|m| {
            m.id == message_id
                && m.conversation_id == conversation_id
                && m.deleted_at.is_none()
                && (m.sender_id == viewer_id
                    || m.photo_status.is_none()
                    || m.photo_status.as_deref() == Some("APPROVED"))
        }))
    }
    async fn advance_read(
        &self,
        _: Conn<'_>,
        conversation_id: &str,
        user_id: &str,
        message_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut convs = self.conversations.lock().unwrap();
        let Some(m) = convs
            .iter_mut()
            .filter(|c| c.conversation.id == conversation_id)
            .flat_map(|c| c.members.iter_mut())
            .find(|m| m.user_id == user_id)
        else {
            return Ok(false);
        };
        if m.last_read_message_id
            .as_deref()
            .is_none_or(|l| l < message_id)
        {
            m.last_read_message_id = Some(message_id.to_owned());
            m.last_read_at = Some(at);
            return Ok(true);
        }
        Ok(false)
    }
    async fn member(
        &self,
        _: Conn<'_>,
        conversation_id: &str,
        user_id: &str,
    ) -> Result<Option<Member>, DbError> {
        Ok(self
            .conversations
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.conversation.id == conversation_id)
            .flat_map(|c| c.members.iter())
            .find(|m| m.user_id == user_id)
            .cloned())
    }
    async fn last_messages(
        &self,
        _: Conn<'_>,
        conversation_id: &str,
        limit: i64,
    ) -> Result<Vec<Message>, DbError> {
        let mut rows: Vec<Message> = self
            .messages
            .lock()
            .unwrap()
            .iter()
            .filter(|m| m.conversation_id == conversation_id)
            .cloned()
            .collect();
        rows.sort_by(|a, b| b.id.cmp(&a.id));
        rows.truncate(limit as usize);
        Ok(rows)
    }
}

#[async_trait]
impl RetentionStore for FakeRepo {
    async fn unsent_to_scrub(
        &self,
        _: Conn<'_>,
        _: DateTime<Utc>,
        _: i64,
    ) -> Result<Vec<Message>, DbError> {
        unimplemented!("retention runs on Postgres")
    }
    async fn scrub_messages(
        &self,
        _: Conn<'_>,
        _: &[String],
        _: DateTime<Utc>,
    ) -> Result<(), DbError> {
        unimplemented!()
    }
    async fn closed_before(
        &self,
        _: Conn<'_>,
        _: DateTime<Utc>,
        _: i64,
    ) -> Result<Vec<String>, DbError> {
        unimplemented!()
    }
    async fn message_files(&self, _: Conn<'_>, _: &[String]) -> Result<Vec<String>, DbError> {
        unimplemented!()
    }
    async fn delete_conversations(&self, _: Conn<'_>, _: &[String]) -> Result<(), DbError> {
        unimplemented!()
    }
}

#[async_trait]
impl ExportStore for FakeRepo {
    async fn export(&self, _: Conn<'_>, _: &str) -> Result<Vec<ExportMessage>, DbError> {
        unimplemented!("export runs on Postgres")
    }
}

#[async_trait]
impl CountsStore for FakeRepo {
    async fn count_messages(
        &self,
        _: Conn<'_>,
        _: DateTime<Utc>,
        _: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        unimplemented!()
    }
    async fn count_first_messages(
        &self,
        _: Conn<'_>,
        _: DateTime<Utc>,
        _: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        unimplemented!()
    }
    async fn chat_stats(&self, _: Conn<'_>, _: &str) -> Result<ChatStats, DbError> {
        unimplemented!()
    }
}

/// The files module: presign requests recorded, confirmations and refusals set by the test.
pub struct FakeFiles {
    pub presigned: Mutex<Vec<(String, UploadRequest)>>,
    pub uploads: Mutex<HashMap<String, UploadedFile>>,
    pub attach_ok: Mutex<bool>,
    pub released: Mutex<Vec<String>>,
    pub attached: Mutex<Vec<String>>,
    pub unreadable: Mutex<HashSet<String>>,
}

impl FakeFiles {
    /// A confirmed chat photo upload the test can send.
    pub fn upload(&self, feature_type: FileFeatureType) -> String {
        let id = ids::new_string();
        self.uploads.lock().unwrap().insert(
            id.clone(),
            UploadedFile {
                id: id.clone(),
                key: format!("chat/{id}.jpg"),
                bucket: "bucket".into(),
                feature_type,
            },
        );
        id
    }
}

#[async_trait]
impl Files for FakeFiles {
    async fn presign(&self, user_id: &str, r: UploadRequest) -> Result<UploadSlot, AppError> {
        self.presigned.lock().unwrap().push((user_id.to_owned(), r));
        Ok(UploadSlot {
            file_id: "11111111-1111-7111-8111-111111111111".into(),
            url: "https://upload.test/put".into(),
            headers: Default::default(),
            expires_at: Utc.with_ymd_and_hms(2026, 11, 8, 12, 15, 0).unwrap(),
        })
    }
    async fn confirm(&self, file_id: &str, _: &str) -> Result<UploadedFile, AppError> {
        self.uploads
            .lock()
            .unwrap()
            .get(file_id)
            .cloned()
            .ok_or_else(|| AppError::not_found("file not found"))
    }
    async fn attach(&self, file_id: &str, _: &str) -> Result<bool, AppError> {
        self.attached.lock().unwrap().push(file_id.to_owned());
        Ok(*self.attach_ok.lock().unwrap())
    }
    async fn release(&self, file_id: &str) -> Result<(), AppError> {
        self.released.lock().unwrap().push(file_id.to_owned());
        Ok(())
    }
    async fn read_url(&self, file_id: &str, _: std::time::Duration) -> Option<String> {
        (!self.unreadable.lock().unwrap().contains(file_id))
            .then(|| format!("https://files.test/{file_id}"))
    }
}

/// Blocks the test declares, in either direction.
#[derive(Default)]
pub struct FakeBlocks(pub Mutex<HashSet<String>>);

#[async_trait]
impl Blocks for FakeBlocks {
    async fn blocked_among(&self, _: &str, ids: &[String]) -> Result<HashSet<String>, AppError> {
        let blocked = self.0.lock().unwrap();
        Ok(ids
            .iter()
            .filter(|i| blocked.contains(*i))
            .cloned()
            .collect())
    }
}

/// The member cards of the users module.
#[derive(Default)]
pub struct FakeMembers(pub Mutex<HashMap<String, Card>>);

#[async_trait]
impl Members for FakeMembers {
    async fn chat_members(&self, ids: &[String]) -> Result<HashMap<String, Card>, AppError> {
        let cards = self.0.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|i| cards.get(i).map(|c| (i.clone(), c.clone())))
            .collect())
    }
}

#[derive(Default)]
pub struct FakePhotos(pub Mutex<HashMap<String, String>>);

#[async_trait]
impl Photos for FakePhotos {
    async fn first_photo_urls(&self, ids: &[String]) -> Result<HashMap<String, String>, AppError> {
        let p = self.0.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|i| p.get(i).map(|u| (i.clone(), u.clone())))
            .collect())
    }
}

/// The conversation gate: open by default, closed when the test says so.
pub struct FakeGate(pub Mutex<bool>);

#[async_trait]
impl Gate for FakeGate {
    async fn can_message(&self, _: &str, _: &str) -> Result<bool, AppError> {
        Ok(*self.0.lock().unwrap())
    }
}

/// What the announcer was asked to push.
#[derive(Debug, Clone, PartialEq)]
pub enum Pushed {
    Added(String, MessageView),
    Unsent(String, MessageView),
    Typing(String, TypingChange),
    Read(String, ReadReceipt),
}

#[derive(Default)]
pub struct RecAnnouncer(pub Mutex<Vec<Pushed>>);

impl RecAnnouncer {
    pub fn all(&self) -> Vec<Pushed> {
        self.0.lock().unwrap().clone()
    }
    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }
}

#[async_trait]
impl Announcer for RecAnnouncer {
    async fn message_added(&self, user_id: &str, m: &MessageView) {
        self.0
            .lock()
            .unwrap()
            .push(Pushed::Added(user_id.into(), m.clone()));
    }
    async fn message_unsent(&self, user_id: &str, m: &MessageView) {
        self.0
            .lock()
            .unwrap()
            .push(Pushed::Unsent(user_id.into(), m.clone()));
    }
    async fn typing_changed(&self, user_id: &str, c: &TypingChange) {
        self.0
            .lock()
            .unwrap()
            .push(Pushed::Typing(user_id.into(), c.clone()));
    }
    async fn conversation_read(&self, user_id: &str, r: &ReadReceipt) {
        self.0
            .lock()
            .unwrap()
            .push(Pushed::Read(user_id.into(), r.clone()));
    }
}

/// An event publisher that records `(topic, payload)` and does not touch the transaction.
#[derive(Default)]
pub struct RecEvents(pub Mutex<Vec<(String, serde_json::Value)>>);

impl RecEvents {
    pub fn topics(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().map(|e| e.0.clone()).collect()
    }
}

impl Publisher for RecEvents {
    fn publish<'a, 'c>(
        &'a self,
        _: &'a mut Tx<'c>,
        topic: &'a str,
        payload: serde_json::Value,
    ) -> BoxFuture<'a, Result<(), EventsError>> {
        self.0.lock().unwrap().push((topic.to_owned(), payload));
        Box::pin(std::future::ready(Ok(())))
    }
}

/// Accepts a bearer token that is the user id.
pub struct TokenIsUser;

impl MemberValidator for TokenIsUser {
    fn validate_member_token<'a>(
        &'a self,
        token: &'a str,
    ) -> oxb_kernel_http::ValidateFuture<'a, MemberPrincipal> {
        Box::pin(std::future::ready(Ok(MemberPrincipal {
            user_id: token.to_owned(),
            session_id: "s".into(),
            status: "ACTIVE".into(),
        })))
    }
}

/// The use cases and the fakes a test reads back.
pub struct Harness {
    pub cases: Arc<UseCases>,
    pub db: Db,
    pub repo: Arc<FakeRepo>,
    pub clock: Arc<FixedClock>,
    pub cache: Arc<MemoryCache>,
    pub files: Arc<FakeFiles>,
    pub blocks: Arc<FakeBlocks>,
    pub members: Arc<FakeMembers>,
    pub photos: Arc<FakePhotos>,
    pub gate: Arc<FakeGate>,
    pub announcer: Arc<RecAnnouncer>,
    pub events: Arc<RecEvents>,
}

/// `TEST_DATABASE_URL`, when set.
pub fn test_db() -> Option<Db> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let mut opts = DbOptions::new(url);
    opts.min_connections = 0;
    opts.max_connections = 5;
    Some(Db::connect_lazy(&opts).expect("TEST_DATABASE_URL"))
}

impl Harness {
    /// Fakes only; a transaction fails (no database), so only paths without one run.
    pub fn new() -> Self {
        let db = test_db().unwrap_or_else(|| {
            Db::connect_lazy(&DbOptions::new("postgres://u:p@127.0.0.1:1/none")).unwrap()
        });
        Self::build(db, None)
    }

    /// Fakes over a real connection for the transaction; none when `TEST_DATABASE_URL` is unset.
    pub fn with_db() -> Option<Self> {
        test_db().map(|db| Self::build(db, None))
    }

    /// The real `PgChats` repository and the Postgres outbox over `TEST_DATABASE_URL`.
    pub fn pg() -> Option<Self> {
        let db = test_db()?;
        let pg: Arc<dyn Repository> = Arc::new(PgChats);
        Some(Self::build(db, Some(pg)))
    }

    fn build(db: Db, pg: Option<Arc<dyn Repository>>) -> Self {
        let repo = Arc::new(FakeRepo::default());
        let clock = FixedClock::at_noon();
        let cache = Arc::new(MemoryCache::new(1000));
        let cache_dyn: Arc<dyn Cache> = cache.clone();
        let files = Arc::new(FakeFiles {
            presigned: Mutex::default(),
            uploads: Mutex::default(),
            attach_ok: Mutex::new(true),
            released: Mutex::default(),
            attached: Mutex::default(),
            unreadable: Mutex::default(),
        });
        let blocks = Arc::new(FakeBlocks::default());
        let members = Arc::new(FakeMembers::default());
        let photos = Arc::new(FakePhotos::default());
        let gate = Arc::new(FakeGate(Mutex::new(true)));
        let announcer = Arc::new(RecAnnouncer::default());
        let events = Arc::new(RecEvents::default());
        let guards = Arc::new(Guards::new());
        guards.bind_member(Arc::new(TokenIsUser)).ok();
        let (repo_dyn, events_dyn): (Arc<dyn Repository>, Arc<dyn Publisher>) = match pg {
            Some(pg) => (
                pg,
                Arc::new(PostgresOutbox::new(
                    db.clone(),
                    Arc::new(QueueService::memory()),
                )),
            ),
            None => (repo.clone(), events.clone()),
        };
        let cases = Arc::new(UseCases::new(Components {
            repo: repo_dyn,
            db: db.clone(),
            clock: clock.clone(),
            cache: cache_dyn.clone(),
            events: events_dyn,
            limiter: Arc::new(FixedWindow::new(cache_dyn, "rl")),
            analytics: Arc::new(NoopAnalytics),
            announcer: announcer.clone(),
            guards,
            consumers: Consumers {
                files: files.clone(),
                blocks: blocks.clone(),
                members: members.clone(),
                photos: photos.clone(),
                gate: gate.clone(),
            },
        }));
        Self {
            cases,
            db,
            repo,
            clock,
            cache,
            files,
            blocks,
            members,
            photos,
            gate,
            announcer,
            events,
        }
    }

    /// The provider the notifications and safety modules read through.
    pub fn provider(&self) -> super::ChatsProvider {
        super::ChatsProvider::new(self.repo.clone(), self.db.clone(), self.cache.clone())
    }

    /// A member with a card of `status`; returns its id.
    pub fn user_with(&self, status: &str) -> String {
        let id = ids::new_string();
        self.members.0.lock().unwrap().insert(
            id.clone(),
            Card {
                status: status.to_owned(),
                first_name: Some(format!("User{}", &id[30..])),
            },
        );
        id
    }

    /// An `ACTIVE` member.
    pub fn user(&self) -> String {
        self.user_with("ACTIVE")
    }

    pub fn set_status(&self, id: &str, status: &str) {
        self.members.0.lock().unwrap().get_mut(id).unwrap().status = status.to_owned();
    }

    pub fn block(&self, id: &str) {
        self.blocks.0.lock().unwrap().insert(id.to_owned());
    }

    /// Two `ACTIVE` members and their open conversation in the fake repository: `(a, b, id)`.
    pub async fn pair(&self) -> (String, String, String) {
        let (a, b) = (self.user(), self.user());
        let cid = self.conversation_of(&a, &b).await;
        (a, b, cid)
    }

    /// Opens the conversation of two members in the fake repository.
    pub async fn conversation_of(&self, a: &str, b: &str) -> String {
        let (low, high) = ordered_pair(a, b);
        self.repo
            .open_for_pair(
                self.db.conn(),
                &ids::new_string(),
                low,
                high,
                self.clock.now(),
            )
            .await
            .unwrap()
            .0
    }

    /// A stored text message of `sender`, created now, bumping the conversation.
    pub async fn say(&self, cid: &str, sender: &str, text: &str) -> Message {
        let m = Message {
            id: ids::new_string(),
            conversation_id: cid.to_owned(),
            sender_id: sender.to_owned(),
            kind: "TEXT".into(),
            text: Some(text.to_owned()),
            photo_file_id: None,
            photo_key: None,
            photo_bucket: None,
            photo_status: None,
            client_message_id: ids::new_string(),
            created_at: self.clock.now(),
            deleted_at: None,
            unsent_at: None,
            scrubbed_at: None,
        };
        assert!(
            self.repo
                .create_message(self.db.conn(), &m, true)
                .await
                .unwrap()
        );
        m
    }

    /// A stored photo message of `sender` with `status`.
    pub async fn photo(&self, cid: &str, sender: &str, status: &str) -> Message {
        let mut m = self.say(cid, sender, "").await;
        let id = ids::new_string();
        let mut msgs = self.repo.messages.lock().unwrap();
        let s = msgs.iter_mut().find(|x| x.id == m.id).unwrap();
        s.kind = "PHOTO".into();
        s.text = None;
        s.photo_file_id = Some(id);
        s.photo_status = Some(status.to_owned());
        m = s.clone();
        m
    }

    /// A conversation of two fresh members on the real repository: `(low, high, id)`.
    pub async fn pg_pair(&self) -> (String, String, String) {
        let (a, b) = (ids::new_string(), ids::new_string());
        let (lo, hi) = ordered_pair(&a, &b);
        let (lo, hi) = (lo.to_owned(), hi.to_owned());
        let (id, _) = PgChats
            .open_for_pair(
                self.db.conn(),
                &ids::new_string(),
                &lo,
                &hi,
                self.clock.now(),
            )
            .await
            .unwrap();
        (lo, hi, id)
    }

    /// A conversation of `me` and a fresh member on the real repository.
    pub async fn pg_pair_with(&self, me: &str) -> (String, String, String) {
        let other = ids::new_string();
        let (lo, hi) = ordered_pair(me, &other);
        let (lo, hi) = (lo.to_owned(), hi.to_owned());
        let (id, _) = PgChats
            .open_for_pair(
                self.db.conn(),
                &ids::new_string(),
                &lo,
                &hi,
                self.clock.now(),
            )
            .await
            .unwrap();
        (lo, hi, id)
    }

    /// The provider over the real repository.
    pub fn provider_pg(&self) -> super::ChatsProvider {
        super::ChatsProvider::new(Arc::new(PgChats), self.db.clone(), self.cache.clone())
    }

    /// A message stored on the real repository, created at `at`.
    pub async fn pg_say(&self, cid: &str, sender: &str, kind: &str, at: DateTime<Utc>) -> Message {
        let mut m = Message {
            id: ids::new_string(),
            conversation_id: cid.to_owned(),
            sender_id: sender.to_owned(),
            kind: kind.to_owned(),
            text: Some("hi".into()),
            photo_file_id: None,
            photo_key: None,
            photo_bucket: None,
            photo_status: None,
            client_message_id: ids::new_string(),
            created_at: at,
            deleted_at: None,
            unsent_at: None,
            scrubbed_at: None,
        };
        if kind == "PHOTO" {
            m.photo_file_id = Some(ids::new_string());
            m.photo_key = Some("k".into());
            m.photo_bucket = Some("b".into());
            m.photo_status = Some("APPROVED".into());
        }
        assert!(
            PgChats
                .create_message(self.db.conn(), &m, true)
                .await
                .unwrap()
        );
        m
    }

    /// Outbox rows of `topic` whose payload has `key` = `value`.
    pub async fn outbox_rows(&self, topic: &str, key: &str, value: &str) -> i64 {
        crate::infra::testsql::outbox_rows(&self.db, topic, key, value).await
    }

    /// Closes the conversation.
    pub fn close(&self, cid: &str) {
        let mut c = self.repo.conversations.lock().unwrap();
        c.iter_mut()
            .find(|c| c.conversation.id == cid)
            .unwrap()
            .conversation
            .closed_at = Some(self.clock.now());
    }
}
