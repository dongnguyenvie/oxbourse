//! The `UseCases` harness of the unit tests (RB-7.15): an in-memory repository, fake consumers, a
//! fixed clock, an in-memory object store and a fake image processor. A use case that opens a
//! transaction needs a real connection (`TEST_DATABASE_URL`, a migrated Postgres): the fake
//! repository ignores it, so [`Harness::with_db`] skips when it is unset; [`Harness::pg`] swaps in
//! `PgPhotos` for the repository tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use oxb_infra_imageproc::{Image, ImageError, Info, Options, Processor};
use oxb_kernel_core::enums::FileFeatureType;
use oxb_kernel_core::{AppError, Clock, ids};
use oxb_kernel_db::{Conn, Db, DbError, DbOptions};
use oxb_kernel_http::{Guards, MemberPrincipal, MemberValidator};
use oxb_kernel_testkit::MemoryStore;

use super::*;
use crate::domain::Photo;
use crate::infra::PgPhotos;

/// A fresh id.
pub fn new_id() -> String {
    ids::new_string()
}

/// A clock that only moves when the test says so.
pub struct FixedClock(pub Mutex<DateTime<Utc>>);

impl FixedClock {
    pub fn at_noon() -> Arc<Self> {
        Arc::new(Self(Mutex::new(
            Utc.with_ymd_and_hms(2026, 11, 8, 12, 0, 0).unwrap(),
        )))
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// `photos` in memory; the lock is a no-op.
#[derive(Default)]
pub struct FakeRepo {
    pub photos: Mutex<Vec<Photo>>,
}

#[async_trait]
impl Repository for FakeRepo {
    async fn lock(&self, _: Conn<'_>, _: &str) -> Result<(), DbError> {
        Ok(())
    }
    async fn active_photos(&self, _: Conn<'_>, user_id: &str) -> Result<Vec<Photo>, DbError> {
        let mut rows: Vec<Photo> = self
            .photos
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.user_id == user_id && p.deleted_at.is_none())
            .cloned()
            .collect();
        rows.sort_by_key(|p| p.position);
        Ok(rows)
    }
    async fn all_photos(&self, _: Conn<'_>, user_id: &str) -> Result<Vec<Photo>, DbError> {
        let mut rows: Vec<Photo> = self
            .photos
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.user_id == user_id)
            .cloned()
            .collect();
        rows.sort_by_key(|p| (p.deleted_at.is_some(), p.position));
        Ok(rows)
    }
    async fn count_active(&self, c: Conn<'_>, user_id: &str) -> Result<i64, DbError> {
        Ok(self.active_photos(c, user_id).await?.len() as i64)
    }
    async fn photo_by_file(
        &self,
        _: Conn<'_>,
        user_id: &str,
        file_id: &str,
    ) -> Result<Option<Photo>, DbError> {
        Ok(self
            .photos
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.user_id == user_id && p.file_id == file_id && p.deleted_at.is_none())
            .cloned())
    }
    async fn live_photo(
        &self,
        _: Conn<'_>,
        user_id: &str,
        photo_id: &str,
    ) -> Result<Option<Photo>, DbError> {
        Ok(self
            .photos
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.user_id == user_id && p.id == photo_id && p.deleted_at.is_none())
            .cloned())
    }
    async fn first_photos(&self, _: Conn<'_>, user_ids: &[String]) -> Result<Vec<Photo>, DbError> {
        Ok(self
            .photos
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.position == 0 && p.deleted_at.is_none() && user_ids.contains(&p.user_id))
            .cloned()
            .collect())
    }
    async fn create_photo(&self, _: Conn<'_>, p: &Photo) -> Result<(), DbError> {
        self.photos.lock().unwrap().push(p.clone());
        Ok(())
    }
    async fn shift_positions(
        &self,
        _: Conn<'_>,
        user_id: &str,
        from: i32,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        for p in self.photos.lock().unwrap().iter_mut() {
            if p.user_id == user_id && p.deleted_at.is_none() && p.position >= from {
                p.position += 1;
                p.updated_at = at;
            }
        }
        Ok(())
    }
    async fn set_position(
        &self,
        _: Conn<'_>,
        photo_id: &str,
        position: i32,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        for p in self.photos.lock().unwrap().iter_mut() {
            if p.id == photo_id {
                p.position = position;
                p.updated_at = at;
            }
        }
        Ok(())
    }
    async fn soft_delete_photo(
        &self,
        _: Conn<'_>,
        photo_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut all = self.photos.lock().unwrap();
        match all
            .iter_mut()
            .find(|p| p.id == photo_id && p.deleted_at.is_none())
        {
            Some(p) => {
                p.deleted_at = Some(at);
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

/// The files module: slots, confirmed uploads and the claim.
pub struct FakeFiles {
    pub presigned: Mutex<Vec<(String, UploadRequest)>>,
    pub uploads: Mutex<HashMap<String, UploadedFile>>,
    pub attach_ok: Mutex<bool>,
    pub released: Mutex<Vec<String>>,
    pub attached: Mutex<Vec<String>>,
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
}

/// Members that are visible unless the test hides them.
#[derive(Default)]
pub struct FakeMembers(pub Mutex<HashSet<String>>);

#[async_trait]
impl Members for FakeMembers {
    async fn visible(&self, user_id: &str) -> Result<bool, AppError> {
        Ok(self.0.lock().unwrap().contains(user_id))
    }
}

/// Pairs in a block (either order).
#[derive(Default)]
pub struct FakeBlocks(pub Mutex<HashSet<(String, String)>>);

#[async_trait]
impl Blocks for FakeBlocks {
    async fn is_blocked(&self, a: &str, b: &str) -> Result<bool, AppError> {
        let s = self.0.lock().unwrap();
        Ok(s.contains(&(a.to_owned(), b.to_owned())) || s.contains(&(b.to_owned(), a.to_owned())))
    }
}

/// The picture is its own description: `"<w>x<h>"` decodes to that size, anything else is not an
/// image.
pub struct FakeImages;

fn dims(src: &[u8]) -> Option<(u32, u32)> {
    let s = std::str::from_utf8(src).ok()?;
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

impl Processor for FakeImages {
    fn probe(&self, src: &[u8]) -> Result<Info, ImageError> {
        let (width, height) = dims(src).ok_or(ImageError::Unsupported)?;
        Ok(Info {
            content_type: "image/jpeg",
            width,
            height,
        })
    }
    fn process(&self, src: &[u8], _: &Options) -> Result<Image, ImageError> {
        let (width, height) = dims(src).ok_or(ImageError::Unsupported)?;
        Ok(Image {
            data: src.to_vec(),
            content_type: "image/jpeg",
            width,
            height,
        })
    }
}

/// Reads the bearer token as the member id.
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

pub struct Harness {
    pub cases: Arc<UseCases>,
    pub db: Db,
    pub repo: Arc<FakeRepo>,
    pub clock: Arc<FixedClock>,
    pub storage: Arc<MemoryStore>,
    pub files: Arc<FakeFiles>,
    pub members: Arc<FakeMembers>,
    pub blocks: Arc<FakeBlocks>,
}

pub fn test_db() -> Option<Db> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let mut opts = DbOptions::new(url);
    opts.min_connections = 0;
    opts.max_connections = 5;
    Some(Db::connect_lazy(&opts).expect("TEST_DATABASE_URL"))
}

impl Harness {
    /// A harness whose transactions never open (the router and plain reads).
    pub fn new() -> Self {
        let db = test_db().unwrap_or_else(|| {
            Db::connect_lazy(&DbOptions::new("postgres://u:p@127.0.0.1:1/none")).unwrap()
        });
        Self::build(db, None, None)
    }

    /// On the fake repository over a real connection; `None` (skipped) without `TEST_DATABASE_URL`.
    pub fn with_db() -> Option<Self> {
        test_db().map(|db| Self::build(db, None, None))
    }

    /// On `PgPhotos`; `None` (skipped) without `TEST_DATABASE_URL`.
    pub fn pg() -> Option<Self> {
        test_db().map(|db| Self::build(db, Some(Arc::new(PgPhotos)), None))
    }

    /// Like [`Harness::with_db`] with a CDN base URL.
    pub fn with_cdn(url: &str) -> Option<Self> {
        test_db().map(|db| Self::build(db, None, Some(url.to_owned())))
    }

    fn build(db: Db, pg: Option<Arc<dyn Repository>>, cdn_url: Option<String>) -> Self {
        let repo = Arc::new(FakeRepo::default());
        let clock = FixedClock::at_noon();
        let storage = Arc::new(MemoryStore::new());
        let files = Arc::new(FakeFiles {
            presigned: Mutex::default(),
            uploads: Mutex::default(),
            attach_ok: Mutex::new(true),
            released: Mutex::default(),
            attached: Mutex::default(),
        });
        let members = Arc::new(FakeMembers::default());
        let blocks = Arc::new(FakeBlocks::default());
        let guards = Arc::new(Guards::new());
        guards.bind_member(Arc::new(TokenIsUser)).ok();
        let repo_dyn: Arc<dyn Repository> = pg.unwrap_or_else(|| repo.clone());
        let cases = Arc::new(UseCases::new(Components {
            repo: repo_dyn,
            db: db.clone(),
            clock: clock.clone(),
            storage: storage.clone(),
            images: Arc::new(FakeImages),
            guards,
            consumers: Consumers {
                files: files.clone(),
                members: members.clone(),
                blocks: blocks.clone(),
            },
            cdn_url,
        }));
        Self {
            cases,
            db,
            repo,
            clock,
            storage,
            files,
            members,
            blocks,
        }
    }

    /// A member that others can see.
    pub fn visible_member(&self) -> String {
        let id = new_id();
        self.members.0.lock().unwrap().insert(id.clone());
        id
    }

    /// A photo row of `user` at `position` in the fake repository.
    pub fn photo(&self, user: &str, position: i32) -> Photo {
        let id = new_id();
        let p = Photo {
            id: id.clone(),
            user_id: user.to_owned(),
            file_id: new_id(),
            storage_key: format!("photos/{id}.jpg"),
            bucket: "test-bucket".into(),
            position,
            width: 800,
            height: 600,
            content_type: "image/jpeg".into(),
            size_bytes: 3,
            created_at: self.clock.now(),
            updated_at: self.clock.now(),
            deleted_at: None,
        };
        self.repo.photos.lock().unwrap().push(p.clone());
        p
    }

    /// An uploaded file of the files module whose object is `"<w>x<h>"` in the store.
    pub fn upload(&self, feature: FileFeatureType, w: u32, h: u32) -> String {
        let id = new_id();
        let key = format!("uploads/{id}.jpg");
        self.storage
            .upload(&key, format!("{w}x{h}").into_bytes(), "image/jpeg");
        self.files.uploads.lock().unwrap().insert(
            id.clone(),
            UploadedFile {
                id: id.clone(),
                key,
                bucket: "test-bucket".into(),
                feature_type: feature,
            },
        );
        id
    }

    /// The live positions of `user` in order, by photo id.
    pub fn positions(&self, user: &str) -> Vec<(String, i32)> {
        let mut v: Vec<(String, i32)> = self
            .repo
            .photos
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.user_id == user && p.deleted_at.is_none())
            .map(|p| (p.id.clone(), p.position))
            .collect();
        v.sort_by_key(|p| p.1);
        v
    }
}
