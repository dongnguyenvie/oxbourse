//! `oxb_mod_photos_port`: what other modules may use of the photos module: DTOs only (ENG-583). A
//! consumer (users, admin) never depends on `oxb_mod_photos`; it declares the trait it needs in its
//! own crate, and `oxb_app` adapts `oxb_mod_photos::PhotosProvider` to it in
//! `adapters/<consumer>_photos.rs`.

use chrono::{DateTime, Utc};
use serde::Serialize;

/// A photo of the member's gallery as the console shows it (PHO-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminPhoto {
    pub id: String,
    pub position: i32,
    /// Short-lived signed URL; `None` once removed or when signing failed.
    pub url: Option<String>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// A live photo as moderation reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePhoto {
    pub id: String,
    pub position: i32,
    pub moderation_status: String,
    pub key: String,
    pub bucket: String,
}

/// One photo row of `photos.json` in the data export (ACC-141).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPhoto {
    pub id: String,
    pub position: i32,
    pub width: i32,
    pub height: i32,
    pub content_type: String,
    pub size_bytes: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// An original file of the export, named `photos/photo-NN.<ext>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBody {
    pub name: String,
    pub body: Vec<u8>,
}

/// The photos part of the data export.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Export {
    pub photos: Vec<ExportPhoto>,
    pub bodies: Vec<ExportBody>,
}
