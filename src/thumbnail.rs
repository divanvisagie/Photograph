use std::path::{Path, PathBuf};

use image::{DynamicImage, ImageBuffer};
use rawler::imgop::develop::{Intermediate, ProcessingStep, RawDevelop};

use crate::processing::highlights;

pub const THUMB_SIZE: u32 = 300;

static RAW_EXTS: &[&str] = &["raf", "dng", "nef", "cr2", "cr3", "arw"];
static HEIF_EXTS: &[&str] = &["heic", "heif"];
static SUPPORTED_IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "tiff", "tif", "webp", "bmp", "raf", "dng", "nef", "cr2", "cr3", "arw",
    "heic", "heif", "avif",
];

fn has_extension(path: &Path, exts: &[&str]) -> bool {
    let Some(ext) = path.extension().map(|e| e.to_string_lossy()) else {
        return false;
    };
    exts.iter().any(|known| ext.eq_ignore_ascii_case(known))
}

pub fn is_raw_image(path: &Path) -> bool {
    has_extension(path, RAW_EXTS)
}

fn is_heif_image(path: &Path) -> bool {
    has_extension(path, HEIF_EXTS)
}

/// Decode a HEIC/HEIF still in pure Rust (the `image` crate can't).
fn open_heif(path: &Path) -> anyhow::Result<DynamicImage> {
    use zune_heic::HeifDecoder;
    use zune_heic::zune_core::bytestream::ZCursor;
    use zune_heic::zune_core::colorspace::ColorSpace;

    let data = std::fs::read(path)?;
    let mut decoder = HeifDecoder::new(ZCursor::new(&data));
    let pixels = decoder.decode().map_err(|e| anyhow::anyhow!("heic decode failed: {e:?}"))?;
    let (w, h) = (decoder.width().unwrap_or(0) as u32, decoder.height().unwrap_or(0) as u32);
    let invalid = || anyhow::anyhow!("heic decode produced invalid image");
    match decoder.colorspace() {
        Some(ColorSpace::RGBA) => image::RgbaImage::from_raw(w, h, pixels)
            .map(DynamicImage::ImageRgba8)
            .ok_or_else(invalid),
        Some(ColorSpace::Luma) => image::GrayImage::from_raw(w, h, pixels)
            .map(DynamicImage::ImageLuma8)
            .ok_or_else(invalid),
        _ => image::RgbImage::from_raw(w, h, pixels)
            .map(DynamicImage::ImageRgb8)
            .ok_or_else(invalid),
    }
}

/// Returns `true` if the path has a supported image extension.
pub fn is_supported_image(path: &Path) -> bool {
    has_extension(path, SUPPORTED_IMAGE_EXTS)
}

/// Returns the cached thumbnail path for a given source image.
pub fn cache_path(source: &Path, cache_dir: &Path) -> PathBuf {
    let stem = source.file_name().unwrap_or_default().to_string_lossy();
    cache_dir.join(format!("{}.webp", stem))
}

/// Open an image, falling back to raw decoding for RAW extensions.
pub fn open_image(path: &Path) -> anyhow::Result<DynamicImage> {
    if is_heif_image(path) {
        return open_heif(path);
    }

    // Fast path: try the standard image crate first.
    if let Ok(img) = image::open(path) {
        return Ok(img);
    }

    // Fallback: try raw decode for known raw extensions.
    let is_raw = is_raw_image(path);

    if !is_raw {
        // Re-attempt to get the original error message.
        return Ok(image::open(path)?);
    }

    let raw = rawler::decode_file(path)?;
    develop_raw_with_recovery(&raw)
}

/// Steps shared by the full and preview develops: everything up to, but not
/// including, sRGB gamma (applied after highlight recovery).
fn develop_steps() -> RawDevelop {
    RawDevelop {
        steps: vec![
            ProcessingStep::Rescale,
            ProcessingStep::Demosaic,
            ProcessingStep::CropActiveArea,
            ProcessingStep::WhiteBalance,
            ProcessingStep::Calibrate,
            ProcessingStep::CropDefault,
        ],
    }
}

/// Highlight recovery over all pixels, in parallel chunks (it's per-pixel).
fn recover_highlights(pixels: &mut [[f32; 3]]) {
    use rayon::prelude::*;
    pixels.par_chunks_mut(1 << 16).for_each(highlights::recover);
}

/// Develops a RAW for on-screen preview as RGBA8 fitting within `cap`.
///
/// Same develop and highlight recovery as the full-resolution path, but the
/// image is shrunk to preview size while still linear, and only then gamma
/// encoded and converted to 8-bit. The full path does those steps on every
/// pixel of a 24 MP image single-threaded (~400ms) before the viewer throws
/// ~90% of them away when scaling down; this does them on ~2.5 MP.
pub fn open_raw_for_preview(path: &Path, cap: u32) -> anyhow::Result<DynamicImage> {
    let raw = rawler::decode_file(path)?;
    match develop_steps().develop_intermediate(&raw)? {
        Intermediate::ThreeColor(mut pixels) => {
            recover_highlights(pixels.pixels_mut());
            let (small, w, h) = crate::processing::resize::downscale_linear_rgb(
                &pixels.data,
                pixels.width as u32,
                pixels.height as u32,
                cap,
            );
            let rgba: Vec<u8> = small
                .iter()
                .flat_map(|px| {
                    let [r, g, b] = rawler::imgop::srgb::srgb_apply_gamma_n(*px);
                    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    [to_u8(r), to_u8(g), to_u8(b), 255]
                })
                .collect();
            let img = image::RgbaImage::from_raw(w, h, rgba)
                .ok_or_else(|| anyhow::anyhow!("raw preview produced invalid image"))?;
            Ok(DynamicImage::ImageRgba8(img))
        }
        // Rare layouts: develop fully, then downscale.
        _ => {
            let full = develop_raw_with_recovery(&raw)?;
            Ok(DynamicImage::ImageRgba8(crate::processing::resize::downscale_rgba8(&full, cap)))
        }
    }
}

/// Develop a RAW image with highlight recovery.
///
/// Uses a custom pipeline that skips rawler's sRGB gamma step so we can
/// operate on linear f32 data. After development:
/// 1. Apply highlight reconstruction on the linear RGB channels.
/// 2. Apply sRGB gamma.
/// 3. Convert to a standard `DynamicImage`.
fn develop_raw_with_recovery(raw: &rawler::RawImage) -> anyhow::Result<DynamicImage> {
    let intermediate = develop_steps().develop_intermediate(raw)?;

    match intermediate {
        Intermediate::ThreeColor(mut pixels) => {
            recover_highlights(pixels.pixels_mut());
            pixels.for_each(rawler::imgop::srgb::srgb_apply_gamma_n);
            let w = pixels.width as u32;
            let h = pixels.height as u32;
            let data = rawler::imgop::convert_from_f32_scaled_u16(&pixels.flatten(), 0, u16::MAX);
            ImageBuffer::from_raw(w, h, data)
                .map(DynamicImage::ImageRgb16)
                .ok_or_else(|| anyhow::anyhow!("raw develop produced invalid image"))
        }
        Intermediate::Monochrome(mut pixels) => {
            pixels.for_each(rawler::imgop::srgb::srgb_apply_gamma);
            let w = pixels.width as u32;
            let h = pixels.height as u32;
            let data = rawler::imgop::convert_from_f32_scaled_u16(&pixels.data, 0, u16::MAX);
            ImageBuffer::from_raw(w, h, data)
                .map(DynamicImage::ImageLuma16)
                .ok_or_else(|| anyhow::anyhow!("raw develop produced invalid image"))
        }
        Intermediate::FourColor(mut pixels) => {
            pixels.for_each(rawler::imgop::srgb::srgb_apply_gamma_n);
            let w = pixels.width as u32;
            let h = pixels.height as u32;
            let data = rawler::imgop::convert_from_f32_scaled_u16(&pixels.flatten(), 0, u16::MAX);
            ImageBuffer::from_raw(w, h, data)
                .map(DynamicImage::ImageRgba16)
                .ok_or_else(|| anyhow::anyhow!("raw develop produced invalid image"))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewSource {
    Embedded,
    FullDevelop,
}

fn open_image_full_for_preview(path: &Path) -> anyhow::Result<(DynamicImage, PreviewSource)> {
    Ok((open_image(path)?, PreviewSource::FullDevelop))
}

fn open_image_for_preview_with_hooks<FEmbedded, FFull>(
    path: &Path,
    open_embedded: FEmbedded,
    open_full: FFull,
) -> anyhow::Result<(DynamicImage, PreviewSource)>
where
    FEmbedded: Fn(&Path) -> anyhow::Result<Option<DynamicImage>>,
    FFull: Fn(&Path) -> anyhow::Result<(DynamicImage, PreviewSource)>,
{
    if is_raw_image(path) {
        match open_embedded(path) {
            Ok(Some(img)) => return Ok((img, PreviewSource::Embedded)),
            Ok(None) => {}
            Err(_) => {}
        }
    }
    open_full(path)
}

pub fn open_image_for_preview_with_source(
    path: &Path,
) -> anyhow::Result<(DynamicImage, PreviewSource)> {
    open_image_for_preview_with_hooks(path, open_embedded_raw_preview, open_image_full_for_preview)
}

/// Open an image for interactive preview.
///
/// For RAW files this prefers embedded preview/thumbnail payloads first and
/// falls back to full RAW develop if embedded assets are unavailable.
pub fn open_image_for_preview(path: &Path) -> anyhow::Result<DynamicImage> {
    Ok(open_image_for_preview_with_source(path)?.0)
}

fn open_embedded_raw_preview(path: &Path) -> anyhow::Result<Option<DynamicImage>> {
    let source = rawler::rawsource::RawSource::new(path)?;
    let decoder = rawler::get_decoder(&source)?;
    let params = rawler::decoders::RawDecodeParams::default();

    if let Some(img) = decoder.preview_image(&source, &params)? {
        return Ok(Some(img));
    }
    if let Some(img) = decoder.thumbnail_image(&source, &params)? {
        return Ok(Some(img));
    }
    if let Some(img) = decoder.full_image(&source, &params)? {
        return Ok(Some(img));
    }

    Ok(None)
}

/// Generate a thumbnail for `source` and write it to `dest`.
pub fn generate(source: &Path, dest: &Path) -> anyhow::Result<()> {
    let img = open_image_for_preview(source)?;
    let thumb = DynamicImage::ImageRgba8(crate::processing::resize::downscale_rgba8(&img, THUMB_SIZE));
    std::fs::create_dir_all(dest.parent().unwrap())?;
    thumb.save(dest)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::Path;

    use image::{DynamicImage, ImageBuffer, Rgba};

    use super::{PreviewSource, is_raw_image, is_supported_image, open_image_for_preview_with_hooks};

    #[test]
    fn heif_extensions_are_supported_and_not_raw() {
        for name in ["a.heic", "a.HEIC", "a.heif"] {
            assert!(is_supported_image(Path::new(name)), "{name}");
            assert!(!is_raw_image(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn undecodable_heic_is_an_error_not_a_panic() {
        let dir = std::env::temp_dir().join("photograph-heic-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.heic");
        std::fs::write(&path, b"not a heic").unwrap();
        assert!(super::open_image(&path).is_err());
    }

    fn img(px: [u8; 4]) -> DynamicImage {
        DynamicImage::ImageRgba8(ImageBuffer::from_pixel(1, 1, Rgba(px)))
    }

    #[test]
    fn raw_preview_prefers_embedded_and_skips_full_decode() {
        let embedded_calls = Cell::new(0);
        let full_calls = Cell::new(0);
        let path = Path::new("/tmp/test.raf");

        let out = open_image_for_preview_with_hooks(
            path,
            |_: &Path| {
                embedded_calls.set(embedded_calls.get() + 1);
                Ok(Some(img([1, 2, 3, 255])))
            },
            |_: &Path| {
                full_calls.set(full_calls.get() + 1);
                Ok((img([9, 9, 9, 255]), PreviewSource::FullDevelop))
            },
        )
        .expect("preview open should succeed");

        assert_eq!(embedded_calls.get(), 1);
        assert_eq!(full_calls.get(), 0);
        assert!(matches!(out.1, PreviewSource::Embedded));
        assert_eq!(out.0.to_rgba8().get_pixel(0, 0).0, [1, 2, 3, 255]);
    }

    #[test]
    fn raw_preview_falls_back_to_full_decode_when_embedded_missing() {
        let embedded_calls = Cell::new(0);
        let full_calls = Cell::new(0);
        let path = Path::new("/tmp/test.raf");

        let out = open_image_for_preview_with_hooks(
            path,
            |_: &Path| {
                embedded_calls.set(embedded_calls.get() + 1);
                Ok(None)
            },
            |_: &Path| {
                full_calls.set(full_calls.get() + 1);
                Ok((img([9, 9, 9, 255]), PreviewSource::FullDevelop))
            },
        )
        .expect("preview open should succeed");

        assert_eq!(embedded_calls.get(), 1);
        assert_eq!(full_calls.get(), 1);
        assert!(matches!(out.1, PreviewSource::FullDevelop));
        assert_eq!(out.0.to_rgba8().get_pixel(0, 0).0, [9, 9, 9, 255]);
    }

    #[test]
    fn raw_preview_falls_back_to_full_decode_when_embedded_probe_errors() {
        let embedded_calls = Cell::new(0);
        let full_calls = Cell::new(0);
        let path = Path::new("/tmp/test.raf");

        let out = open_image_for_preview_with_hooks(
            path,
            |_: &Path| {
                embedded_calls.set(embedded_calls.get() + 1);
                anyhow::bail!("embedded decode failed");
            },
            |_: &Path| {
                full_calls.set(full_calls.get() + 1);
                Ok((img([5, 6, 7, 255]), PreviewSource::FullDevelop))
            },
        )
        .expect("preview open should succeed");

        assert_eq!(embedded_calls.get(), 1);
        assert_eq!(full_calls.get(), 1);
        assert!(matches!(out.1, PreviewSource::FullDevelop));
        assert_eq!(out.0.to_rgba8().get_pixel(0, 0).0, [5, 6, 7, 255]);
    }

    #[test]
    fn non_raw_preview_skips_embedded_probe() {
        let embedded_calls = Cell::new(0);
        let full_calls = Cell::new(0);
        let path = Path::new("/tmp/test.jpg");

        let out = open_image_for_preview_with_hooks(
            path,
            |_: &Path| {
                embedded_calls.set(embedded_calls.get() + 1);
                Ok(Some(img([1, 2, 3, 255])))
            },
            |_: &Path| {
                full_calls.set(full_calls.get() + 1);
                Ok((img([8, 8, 8, 255]), PreviewSource::FullDevelop))
            },
        )
        .expect("preview open should succeed");

        assert_eq!(embedded_calls.get(), 0);
        assert_eq!(full_calls.get(), 1);
        assert!(matches!(out.1, PreviewSource::FullDevelop));
        assert_eq!(out.0.to_rgba8().get_pixel(0, 0).0, [8, 8, 8, 255]);
    }

    #[test]
    fn raw_extension_detection_is_case_insensitive() {
        assert!(is_raw_image(Path::new("/tmp/a.raf")));
        assert!(is_raw_image(Path::new("/tmp/a.RAF")));
        assert!(!is_raw_image(Path::new("/tmp/a.jpg")));
    }
}
