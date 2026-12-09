//! `oxb_infra_imageproc`: processes uploaded photos: decode (JPEG, PNG, WebP), apply the EXIF
//! orientation, bound the size, optionally blur, re-encode. Encoders write no metadata, so every
//! output is free of EXIF (GPS included), XMP and IPTC. The work is CPU-bound and synchronous:
//! callers run it in `tokio::task::spawn_blocking`.

mod processor;

pub use processor::ImageRsProcessor;

/// Largest input read (bytes).
pub const MAX_INPUT_BYTES: usize = 64 << 20;
/// Largest input picture (pixels), refused before a full decode.
pub const MAX_INPUT_PIXELS: u64 = 100_000_000;
/// Encoder quality when `Options::quality` is 0.
pub const DEFAULT_QUALITY: u8 = 90;

/// An output image format.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Format {
    /// JPEG (the default).
    #[default]
    Jpeg,
    /// WebP (lossless: the `image` crate has no lossy WebP encoder; `quality` is ignored).
    Webp,
}

/// One output of [`Processor::process`].
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub format: Format,
    /// 1..=100; 0 means [`DEFAULT_QUALITY`].
    pub quality: u8,
    /// Bounds keeping the aspect ratio, never enlarging (0 = no bound).
    pub max_width: u32,
    pub max_height: u32,
    /// Above 0 blurs the output (blurred copies of photos).
    pub blur_sigma: f32,
}

/// A processed image.
#[derive(Debug, Clone)]
pub struct Image {
    pub data: Vec<u8>,
    pub content_type: &'static str,
    pub width: u32,
    pub height: u32,
}

/// What [`Processor::probe`] reads without decoding the whole image (size before orientation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub content_type: &'static str,
    pub width: u32,
    pub height: u32,
}

/// What image processing refuses with.
#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    /// Not a JPEG, PNG or WebP (HEIC / HEIF is not supported).
    #[error("imageproc: unsupported image")]
    Unsupported,
    /// Over [`MAX_INPUT_BYTES`] or [`MAX_INPUT_PIXELS`].
    #[error("imageproc: image too large")]
    TooLarge,
    /// The encoder failed.
    #[error("imageproc: encode: {0}")]
    Encode(String),
}

/// Reads and rewrites photos; modules see only this trait.
pub trait Processor: Send + Sync {
    /// The format and stored dimensions of `src`.
    fn probe(&self, src: &[u8]) -> Result<Info, ImageError>;
    /// Decodes `src`, orients, bounds and blurs it as asked, and encodes it.
    fn process(&self, src: &[u8], opts: &Options) -> Result<Image, ImageError>;
}
