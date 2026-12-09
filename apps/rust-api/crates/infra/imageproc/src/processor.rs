//! The `image` crate driver.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{ExtendedColorType, ImageDecoder, ImageFormat, ImageReader, Limits};

#[cfg(feature = "heic")]
mod heic;

use crate::{
    DEFAULT_QUALITY, Format, Image, ImageError, Info, MAX_INPUT_BYTES, MAX_INPUT_PIXELS, Options,
    Processor,
};

/// [`Processor`] on the `image` crate; it holds no state.
#[derive(Debug, Default, Clone, Copy)]
pub struct ImageRsProcessor;

impl ImageRsProcessor {
    pub fn new() -> Self {
        Self
    }
}

fn reader(src: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, ImageError> {
    if src.len() > MAX_INPUT_BYTES {
        return Err(ImageError::TooLarge);
    }
    let mut r = ImageReader::new(Cursor::new(src))
        .with_guessed_format()
        .map_err(|_| ImageError::Unsupported)?;
    if !matches!(
        r.format(),
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)
    ) {
        return Err(ImageError::Unsupported);
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_INPUT_PIXELS * 4);
    r.limits(limits);
    Ok(r)
}

/// ISO-BMFF `ftyp` box with a HEIC / HEIF brand (AVIF is not one of them).
fn is_heif(src: &[u8]) -> bool {
    const BRANDS: [&[u8]; 8] = [
        b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1",
    ];
    src.len() >= 12 && &src[4..8] == b"ftyp" && BRANDS.contains(&&src[8..12])
}

#[cfg(feature = "heic")]
fn decode_heif(src: &[u8]) -> Result<image::DynamicImage, ImageError> {
    if src.len() > MAX_INPUT_BYTES {
        return Err(ImageError::TooLarge);
    }
    heic::decode(src)
}

#[cfg(not(feature = "heic"))]
fn decode_heif(_src: &[u8]) -> Result<image::DynamicImage, ImageError> {
    Err(ImageError::Unsupported)
}

#[cfg(feature = "heic")]
fn probe_heif(src: &[u8]) -> Result<Info, ImageError> {
    if src.len() > MAX_INPUT_BYTES {
        return Err(ImageError::TooLarge);
    }
    let (width, height) = heic::dimensions(src)?;
    Ok(Info {
        content_type: "image/heic",
        width,
        height,
    })
}

#[cfg(not(feature = "heic"))]
fn probe_heif(_src: &[u8]) -> Result<Info, ImageError> {
    Err(ImageError::Unsupported)
}

fn content_type(f: ImageFormat) -> &'static str {
    match f {
        ImageFormat::Png => "image/png",
        ImageFormat::WebP => "image/webp",
        _ => "image/jpeg",
    }
}

impl Processor for ImageRsProcessor {
    fn probe(&self, src: &[u8]) -> Result<Info, ImageError> {
        if is_heif(src) {
            return probe_heif(src);
        }
        let r = reader(src)?;
        let format = r.format().unwrap_or(ImageFormat::Jpeg);
        let (width, height) = r.into_dimensions().map_err(|_| ImageError::Unsupported)?;
        Ok(Info {
            content_type: content_type(format),
            width,
            height,
        })
    }

    fn process(&self, src: &[u8], opts: &Options) -> Result<Image, ImageError> {
        let mut img = if is_heif(src) {
            // libheif applies the container's rotation itself.
            decode_heif(src)?
        } else {
            let r = reader(src)?;
            let mut decoder = r.into_decoder().map_err(|_| ImageError::Unsupported)?;
            let (w, h) = decoder.dimensions();
            if u64::from(w) * u64::from(h) > MAX_INPUT_PIXELS {
                return Err(ImageError::TooLarge);
            }
            let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
            let mut img =
                image::DynamicImage::from_decoder(decoder).map_err(|_| ImageError::Unsupported)?;
            img.apply_orientation(orientation);
            img
        };

        let (w, h) = (img.width(), img.height());
        let (mw, mh) = (
            if opts.max_width > 0 {
                opts.max_width
            } else {
                u32::MAX
            },
            if opts.max_height > 0 {
                opts.max_height
            } else {
                u32::MAX
            },
        );
        if w > mw || h > mh {
            img = img.resize(mw, mh, FilterType::Lanczos3);
        }
        if opts.blur_sigma > 0.0 {
            img = img.blur(opts.blur_sigma);
        }

        let quality = if (1..=100).contains(&opts.quality) {
            opts.quality
        } else {
            DEFAULT_QUALITY
        };
        let (width, height) = (img.width(), img.height());
        let mut out = Vec::new();
        let ct = match opts.format {
            Format::Jpeg => {
                // JPEG has no alpha: flatten to RGB8.
                let rgb = img.to_rgb8();
                JpegEncoder::new_with_quality(&mut out, quality)
                    .encode(rgb.as_raw(), width, height, ExtendedColorType::Rgb8)
                    .map_err(|e| ImageError::Encode(e.to_string()))?;
                "image/jpeg"
            }
            Format::Webp => {
                // Lossy (default quality 90).
                let rgba = img.to_rgba8();
                let enc = webp::Encoder::from_rgba(rgba.as_raw(), width, height);
                out.extend_from_slice(&enc.encode(f32::from(quality)));
                "image/webp"
            }
        };
        Ok(Image {
            data: out,
            content_type: ct,
            width,
            height,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use image::codecs::jpeg::JpegEncoder;
    use image::{DynamicImage, ImageEncoder, Rgb, RgbImage};

    use super::*;

    /// A `w` x `h` JPEG: left half red, right half blue.
    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let img = RgbImage::from_fn(w, h, |x, _| {
            if x < w / 2 {
                Rgb([255, 0, 0])
            } else {
                Rgb([0, 0, 255])
            }
        });
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 95)
            .encode(img.as_raw(), w, h, ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    /// Inserts an APP1 EXIF segment (orientation + a GPS tag marker string) after SOI.
    fn with_exif(jpeg: &[u8], orientation: u16) -> Vec<u8> {
        // TIFF big-endian: header, one IFD0 entry (0x0112 Orientation, SHORT, 1, value).
        let mut tiff = b"MM\x00\x2a\x00\x00\x00\x08".to_vec();
        tiff.extend_from_slice(&[0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1]);
        tiff.extend_from_slice(&orientation.to_be_bytes());
        tiff.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        tiff.extend_from_slice(b"GPS-LAT-SECRET");
        let mut seg = b"Exif\0\0".to_vec();
        seg.extend_from_slice(&tiff);
        let len = u16::try_from(seg.len() + 2).unwrap();
        let mut out = vec![0xff, 0xd8, 0xff, 0xe1];
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&seg);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    fn contains(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    fn decode(b: &[u8]) -> DynamicImage {
        image::load_from_memory(b).unwrap()
    }

    #[test]
    fn orientation_applied_and_exif_stripped() {
        let p = ImageRsProcessor::new();
        let src = with_exif(&jpeg(40, 20), 6);
        assert!(contains(&src, b"GPS-LAT-SECRET"));
        // probe reports the stored size, before orientation
        let info = p.probe(&src).unwrap();
        assert_eq!(
            (info.width, info.height, info.content_type),
            (40, 20, "image/jpeg")
        );
        let out = p.process(&src, &Options::default()).unwrap();
        // orientation 6 = rotate 90 CW: 40x20 becomes 20x40, red (left) ends on top
        assert_eq!((out.width, out.height), (20, 40));
        assert_eq!(out.content_type, "image/jpeg");
        let img = decode(&out.data).to_rgb8();
        assert_eq!(img.dimensions(), (20, 40));
        let top = img.get_pixel(10, 5);
        let bottom = img.get_pixel(10, 35);
        assert!(top[0] > 200 && top[2] < 60, "top {top:?}");
        assert!(bottom[2] > 200 && bottom[0] < 60, "bottom {bottom:?}");
        // no EXIF / GPS in the output
        assert!(!contains(&out.data, b"Exif"));
        assert!(!contains(&out.data, b"GPS-LAT-SECRET"));
        // orientation 1 keeps the size
        let same = p
            .process(&with_exif(&jpeg(40, 20), 1), &Options::default())
            .unwrap();
        assert_eq!((same.width, same.height), (40, 20));
    }

    #[test]
    fn bounds_never_enlarge() {
        let p = ImageRsProcessor::new();
        let src = jpeg(400, 200);
        let o = p
            .process(
                &src,
                &Options {
                    max_width: 100,
                    max_height: 100,
                    ..Options::default()
                },
            )
            .unwrap();
        assert_eq!((o.width, o.height), (100, 50));
        let o = p
            .process(
                &src,
                &Options {
                    max_height: 50,
                    ..Options::default()
                },
            )
            .unwrap();
        assert_eq!((o.width, o.height), (100, 50));
        // a bound larger than the picture does not enlarge
        let o = p
            .process(
                &src,
                &Options {
                    max_width: 4000,
                    max_height: 4000,
                    ..Options::default()
                },
            )
            .unwrap();
        assert_eq!((o.width, o.height), (400, 200));
        // no bound
        let o = p.process(&src, &Options::default()).unwrap();
        assert_eq!((o.width, o.height), (400, 200));
    }

    #[test]
    fn blur_softens_the_edge() {
        let p = ImageRsProcessor::new();
        let src = jpeg(60, 20);
        let sharp = decode(&p.process(&src, &Options::default()).unwrap().data).to_rgb8();
        let soft = decode(
            &p.process(
                &src,
                &Options {
                    blur_sigma: 6.0,
                    ..Options::default()
                },
            )
            .unwrap()
            .data,
        )
        .to_rgb8();
        // just right of the red/blue edge: sharp is blue, blurred has red mixed in
        assert!(sharp.get_pixel(32, 10)[0] < 40);
        assert!(
            soft.get_pixel(32, 10)[0] > 40,
            "{:?}",
            soft.get_pixel(32, 10)
        );
    }

    #[test]
    fn webp_is_lossy_and_png_input_works() {
        let p = ImageRsProcessor::new();
        let mut png = Vec::new();
        let img = RgbImage::from_fn(64, 64, |x, y| Rgb([(x * 4) as u8, (y * 4) as u8, 128]));
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(img.as_raw(), 64, 64, ExtendedColorType::Rgb8)
            .unwrap();
        assert_eq!(p.probe(&png).unwrap().content_type, "image/png");
        let o = p
            .process(
                &png,
                &Options {
                    format: Format::Webp,
                    quality: 40,
                    ..Options::default()
                },
            )
            .unwrap();
        assert_eq!(o.content_type, "image/webp");
        assert_eq!(&o.data[0..4], b"RIFF");
        assert_eq!(&o.data[8..12], b"WEBP");
        // lossy bitstream chunk is "VP8 " (lossless would be "VP8L")
        assert_eq!(&o.data[12..16], b"VP8 ");
        assert_eq!(p.probe(&o.data).unwrap().content_type, "image/webp");
        let hi = p
            .process(
                &png,
                &Options {
                    format: Format::Webp,
                    quality: 95,
                    ..Options::default()
                },
            )
            .unwrap();
        assert!(hi.data.len() > o.data.len());
        // a webp input decodes again
        assert_eq!(decode(&o.data).width(), 64);
    }

    #[test]
    fn refuses_unsupported_and_oversize() {
        let p = ImageRsProcessor::new();
        // HEIC ftyp box
        let mut heic = vec![0, 0, 0, 24];
        heic.extend_from_slice(b"ftypheic");
        heic.extend_from_slice(&[0; 16]);
        assert!(matches!(p.probe(&heic), Err(ImageError::Unsupported)));
        assert!(matches!(
            p.process(&heic, &Options::default()),
            Err(ImageError::Unsupported)
        ));
        for junk in [
            &b""[..],
            b"garbage bytes here",
            b"GIF89a....",
            &[0xff, 0xd8, 0xff][..],
        ] {
            assert!(matches!(
                p.process(junk, &Options::default()),
                Err(ImageError::Unsupported)
            ));
            assert!(p.probe(junk).is_err());
        }
        // a truncated jpeg is refused, not a panic
        let j = jpeg(40, 40);
        assert!(p.process(&j[..j.len() / 2], &Options::default()).is_err());
        // oversize input
        let big = vec![0u8; MAX_INPUT_BYTES + 1];
        assert!(matches!(p.probe(&big), Err(ImageError::TooLarge)));
        assert!(matches!(
            p.process(&big, &Options::default()),
            Err(ImageError::TooLarge)
        ));
    }
}
