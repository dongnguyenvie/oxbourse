//! Entities and rules of the photos module (no IO).

pub mod errors;
pub mod photo;

pub use photo::{
    ADMIN_PHOTO_URL_TTL, MAX_DIMENSION_PX, ORIGINAL_QUALITY, PHOTO_CONTENT_TYPES, PHOTO_MAX_BYTES,
    PHOTO_MIN_SIDE_PX, PHOTO_UPLOAD_NAME, PHOTO_URL_TTL, PHOTOS_MAX, Photo, extension_of,
};
