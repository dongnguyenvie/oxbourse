//! HEIC / HEIF input through libheif (cargo feature `heic`).

use image::{DynamicImage, RgbaImage};
use libheif_rs::{ColorSpace, HeifContext, ImageHandle, LibHeif, RgbChroma};

use crate::{ImageError, MAX_INPUT_PIXELS};

fn handle(src: &[u8]) -> Result<ImageHandle, ImageError> {
    let ctx = HeifContext::read_from_bytes(src).map_err(|_| ImageError::Unsupported)?;
    ctx.primary_image_handle()
        .map_err(|_| ImageError::Unsupported)
}

/// Width and height of the primary image, after the container's rotation.
pub fn dimensions(src: &[u8]) -> Result<(u32, u32), ImageError> {
    let h = handle(src)?;
    Ok((h.width(), h.height()))
}

/// Decodes the primary image to RGBA8; libheif applies the container's rotation.
pub fn decode(src: &[u8]) -> Result<DynamicImage, ImageError> {
    let h = handle(src)?;
    let (w, ht) = (h.width(), h.height());
    if u64::from(w) * u64::from(ht) > MAX_INPUT_PIXELS {
        return Err(ImageError::TooLarge);
    }
    let decoded = LibHeif::new()
        .decode(&h, ColorSpace::Rgb(RgbChroma::Rgba), None)
        .map_err(|_| ImageError::Unsupported)?;
    let plane = decoded
        .planes()
        .interleaved
        .ok_or(ImageError::Unsupported)?;
    let row = w as usize * 4;
    let mut buf = Vec::with_capacity(row * ht as usize);
    for y in 0..ht as usize {
        let start = y * plane.stride;
        buf.extend_from_slice(
            plane
                .data
                .get(start..start + row)
                .ok_or(ImageError::Unsupported)?,
        );
    }
    RgbaImage::from_raw(w, ht, buf)
        .map(DynamicImage::ImageRgba8)
        .ok_or(ImageError::Unsupported)
}
