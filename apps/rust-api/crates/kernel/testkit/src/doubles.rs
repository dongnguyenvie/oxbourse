//! Test doubles of the infra traits (RB-5.7): an in-memory object store, a push sender and a
//! mailer that record what they are given and can be told to fail. Additive: no suite depends on
//! them but the ones that name them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use chrono::Utc;
use oxb_infra_mailer::{BoxFuture as MailFuture, MailError, Mailer, Message as MailMessage};
use oxb_infra_push::{
    BoxFuture as PushFuture, ERROR_DEVICE_NOT_REGISTERED, Message as PushMessage, PushError,
    Receipt, Sender, Ticket,
};
use oxb_infra_storage::{ObjectInfo, ObjectStore, PutRequest, StorageError, StorageResult};

/// An object store in memory (the "fake S3"): `presign_put` hands out a `memory://` URL, a test
/// stores the object with [`MemoryStore::upload`] and `head` reads it back.
#[derive(Default)]
pub struct MemoryStore {
    objects: Mutex<HashMap<String, (Vec<u8>, String)>>,
}

impl MemoryStore {
    /// Creates a new instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// What the client does with the presigned PUT.
    pub fn upload(&self, key: &str, data: Vec<u8>, content_type: &str) {
        self.objects
            .lock()
            .unwrap()
            .insert(key.to_owned(), (data, content_type.to_owned()));
    }

    /// Whether the key is stored.
    pub fn contains(&self, key: &str) -> bool {
        self.objects.lock().unwrap().contains_key(key)
    }

    /// The stored keys.
    pub fn keys(&self) -> Vec<String> {
        let mut k: Vec<String> = self.objects.lock().unwrap().keys().cloned().collect();
        k.sort();
        k
    }
}

#[async_trait]
impl ObjectStore for MemoryStore {
    async fn presign_put(
        &self,
        key: &str,
        content_type: &str,
        _size: u64,
        ttl: Duration,
    ) -> StorageResult<PutRequest> {
        let mut headers = BTreeMap::new();
        headers.insert("content-type".to_owned(), content_type.to_owned());
        Ok(PutRequest {
            url: format!("memory://test-bucket/{key}"),
            method: "PUT".into(),
            headers,
            expires_at: Utc::now() + chrono::Duration::from_std(ttl).unwrap(),
        })
    }

    async fn presign_get(&self, key: &str, _ttl: Duration) -> StorageResult<String> {
        Ok(format!("memory://test-bucket/{key}?get"))
    }

    async fn head(&self, key: &str) -> StorageResult<ObjectInfo> {
        let g = self.objects.lock().unwrap();
        let (data, ct) = g.get(key).ok_or(StorageError::NotFound)?;
        Ok(ObjectInfo {
            size: data.len() as u64,
            content_type: ct.clone(),
            etag: format!("etag-{}", data.len()),
        })
    }

    async fn delete(&self, key: &str) -> StorageResult<()> {
        self.objects.lock().unwrap().remove(key);
        Ok(())
    }

    async fn get(&self, key: &str) -> StorageResult<Vec<u8>> {
        self.objects
            .lock()
            .unwrap()
            .get(key)
            .map(|(d, _)| d.clone())
            .ok_or(StorageError::NotFound)
    }

    async fn put(&self, key: &str, data: Vec<u8>, content_type: &str) -> StorageResult<()> {
        self.upload(key, data, content_type);
        Ok(())
    }

    async fn copy(&self, src_key: &str, dst_key: &str) -> StorageResult<()> {
        let v = self
            .objects
            .lock()
            .unwrap()
            .get(src_key)
            .cloned()
            .ok_or(StorageError::NotFound)?;
        self.objects.lock().unwrap().insert(dst_key.to_owned(), v);
        Ok(())
    }

    fn bucket(&self) -> &str {
        "test-bucket"
    }
}

/// A push sender that records every call. Tickets are ok with id `ticket-<token>` unless the
/// token is in [`FakePush::dead`] (DeviceNotRegistered); receipts are ok unless the ticket id is
/// in [`FakePush::bad_receipts`]. [`FakePush::fail`] makes `send` / `receipts` fail as a whole.
#[derive(Default)]
pub struct FakePush {
    sent: Mutex<Vec<PushMessage>>,
    /// Calls.
    pub calls: AtomicUsize,
    /// Receipt calls.
    pub receipt_calls: AtomicUsize,
    /// Fail.
    pub fail: AtomicBool,
    /// Fail receipts.
    pub fail_receipts: AtomicBool,
    /// Dead.
    pub dead: Mutex<HashSet<String>>,
    /// Bad receipts.
    pub bad_receipts: Mutex<HashSet<String>>,
}

impl FakePush {
    /// Creates a new instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every message handed to `send`, in order.
    pub fn sent(&self) -> Vec<PushMessage> {
        self.sent.lock().unwrap().clone()
    }
}

impl Sender for FakePush {
    fn send<'a>(
        &'a self,
        msgs: &'a [PushMessage],
    ) -> PushFuture<'a, Result<Vec<Ticket>, PushError>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail.load(Ordering::SeqCst) {
                return Err(PushError::Send("fake push down".into()));
            }
            self.sent.lock().unwrap().extend(msgs.iter().cloned());
            let dead = self.dead.lock().unwrap().clone();
            Ok(msgs
                .iter()
                .map(|m| {
                    if dead.contains(&m.to) {
                        Ticket {
                            ok: false,
                            error: ERROR_DEVICE_NOT_REGISTERED.into(),
                            message: "not registered".into(),
                            ..Ticket::default()
                        }
                    } else {
                        Ticket {
                            ok: true,
                            id: format!("ticket-{}", m.to),
                            ..Ticket::default()
                        }
                    }
                })
                .collect())
        })
    }

    fn receipts<'a>(
        &'a self,
        ids: &'a [String],
    ) -> PushFuture<'a, Result<HashMap<String, Receipt>, PushError>> {
        Box::pin(async move {
            self.receipt_calls.fetch_add(1, Ordering::SeqCst);
            if self.fail_receipts.load(Ordering::SeqCst) {
                return Err(PushError::Send("fake receipts down".into()));
            }
            let bad = self.bad_receipts.lock().unwrap().clone();
            Ok(ids
                .iter()
                .map(|id| {
                    let r = if bad.contains(id) {
                        Receipt {
                            ok: false,
                            error: ERROR_DEVICE_NOT_REGISTERED.into(),
                            message: "gone".into(),
                        }
                    } else {
                        Receipt {
                            ok: true,
                            ..Receipt::default()
                        }
                    };
                    (id.clone(), r)
                })
                .collect())
        })
    }
}

/// A mailer that records every message; [`CaptureMailer::fail`] makes `send` fail.
#[derive(Default)]
pub struct CaptureMailer {
    sent: Mutex<Vec<MailMessage>>,
    /// Fail.
    pub fail: AtomicBool,
}

impl CaptureMailer {
    /// Creates a new instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// The messages sent so far.
    pub fn sent(&self) -> Vec<MailMessage> {
        self.sent.lock().unwrap().clone()
    }

    /// The messages sent to `address`.
    pub fn to(&self, address: &str) -> Vec<MailMessage> {
        self.sent()
            .into_iter()
            .filter(|m| m.to.iter().any(|t| t == address))
            .collect()
    }
}

impl Mailer for CaptureMailer {
    fn send<'a>(&'a self, message: &'a MailMessage) -> MailFuture<'a, Result<(), MailError>> {
        Box::pin(async move {
            if self.fail.load(Ordering::SeqCst) {
                return Err(MailError::Send("fake smtp down".into()));
            }
            self.sent.lock().unwrap().push(message.clone());
            Ok(())
        })
    }
}
