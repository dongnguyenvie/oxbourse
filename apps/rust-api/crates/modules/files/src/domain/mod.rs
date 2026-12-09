//! Entities and rules of the files module (no IO).

pub mod errors;
pub mod file;
pub mod jobs;

pub use file::{File, ORPHAN_AGE, PHOTO_MAX_BYTES, SUPPORT_SCREENSHOT_MAX_BYTES, UPLOAD_MAX_BYTES};
