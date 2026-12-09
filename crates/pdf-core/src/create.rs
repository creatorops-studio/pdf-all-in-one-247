// Copyright (c) 2026 CreatorOps Studio
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Build a PDF from images (T-C2P-04..11, M9).
//!
//! One image becomes one PDF page by default; a multi-page TIFF
//! contributes one page per frame (T-C2P-10). Page size follows the
//! image's aspect ratio: the page is the image's pixel size in points
//! at 72 dpi (1 px = 1 pt), scaled down only to fit the 14,400 pt
//! PDF page limit (team design decision — the spec leaves the page
//! size choice UNDETERMINED, convert-to-pdf.md §6; recorded in
//! CHANGELOG.md). An image is never cropped.
//!
//! M18 options (`ImagesToPdfOptions`): a fixed page size (A4 / US
//! Letter) with portrait/landscape orientation and margins, fit-vs-
//! fill placement (Fill crops the overflow with a clip path), and a
//! manual quarter-turn rotation per input file (applied after the
//! EXIF orientation).
//!
//! Format is detected by content, not by extension (the spec leaves
//! the extension-mismatch behaviour UNDETERMINED; converting by
//! detected content is the safer of the two allowed behaviours —
//! recorded in CHANGELOG.md). A file whose bytes are not a known
//! image format is rejected with a stated reason, never a blank page.
//!
//! - JPEG: embedded as-is (DCTDecode passthrough) when the stored
//!   EXIF orientation is upright; otherwise decoded, rotated per the
//!   EXIF orientation, and re-encoded (T-C2P-04 rule 3).
//! - PNG: decoded, alpha flattened onto white (the spec leaves the
//!   transparency handling UNDETERMINED — recorded in CHANGELOG.md),
//!   stored lossless (FlateDecode) so screenshots and text stay
//!   sharp (T-C2P-05 rule 4).
//! - WebP, BMP, GIF, TIFF frames: decoded and re-encoded as JPEG
//!   quality 90 (DCTDecode). GIF and animated WebP contribute their
//!   first frame only, and the run says so (T-C2P-11 rule 4).
//! - HEIC, SVG: no decoder / renderer for them is in the stack
//!   (architecture-spec §10 U6/U7 still UNDETERMINED). Such files are
//!   reported as unsupported with a plain reason (the
//!   architecture-spec §3.5 E6 fallback for HEIC), never silently
//!   dropped and never a blank page.
//!
//! A corrupt or unsupported file fails by itself and is reported;
//! the other files still convert (convert-to-pdf.md S-2). A run in
//! which every file fails is an error and writes nothing; a run with
//! at least one converted page succeeds and reports the failures.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::error::Error;

/// One image file that could not be converted, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageFailure {
    /// The file that failed.
    pub path: PathBuf,
    /// Plain-language reason (naming the problem, not the format
    /// guesswork — e.g. "empty file", "not a supported image",
    /// "corrupt image data").
    pub reason: String,
}

/// Outcome of a successful images-to-PDF run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagesToPdfOutcome {
    /// Number of pages in the output.
    pub page_count: usize,
    /// Files that failed, in input order, each with its reason.
    pub failed: Vec<ImageFailure>,
    /// Per-file notes the result panel should state (e.g. "first
    /// frame only" for an animated image).
    pub notes: Vec<String>,
}

/// One page of the PDF under construction: an image and its size.
struct BuiltPage {
    /// Full page size in points.
    page_width_pt: f32,
    page_height_pt: f32,
    /// Drawn image rectangle in points (bottom-left origin).
    draw_x_pt: f32,
    draw_y_pt: f32,
    draw_width_pt: f32,
    draw_height_pt: f32,
    /// Clip the drawing to the content box (Fill mode): the image is
    /// drawn larger than the box and must be cropped to it.
    clip_to_content_box: bool,
    /// Content box (x, y, w, h) — only read when clipping.
    content_box: (f32, f32, f32, f32),
    image: BuiltImage,
}

/// Page size for images-to-PDF output (M18, T-C2P-04/11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImagesPageSize {
    /// One page per image, sized to the image (the pre-M18
    /// behaviour).
    #[default]
    Fit,
    /// A4 (595.28 x 841.89 pt).
    A4,
    /// US Letter (612 x 792 pt).
    Letter,
}

/// Page orientation for fixed page sizes (M18). Ignored for `Fit`
/// (the page follows the image).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImagesOrientation {
    #[default]
    Portrait,
    Landscape,
}

/// Page margins for fixed page sizes (M18). Team decision — the
/// survey could not pin the reference values for Small/Big, so
/// Small = 36 pt (12.7 mm) and Big = 72 pt (25.4 mm); recorded in
/// CHANGELOG.md. Ignored for `Fit` (the page is the image, so
/// there is no margin to take).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImagesMargin {
    #[default]
    None,
    Small,
    Big,
}

impl ImagesMargin {
    /// The margin in points.
    fn points(self) -> f32 {
        match self {
            ImagesMargin::None => 0.0,
            ImagesMargin::Small => 36.0,
            ImagesMargin::Big => 72.0,
        }
    }
}

/// How the image fills its page (M18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImagesFit {
    /// The whole image is visible, centred, letterboxed when its
    /// aspect differs from the page's.
    #[default]
    Fit,
    /// The image covers the whole content box, centred, cropped by
    /// a clip path where it overflows.
    Fill,
}

/// Options for [`images_to_pdf_with_options`] (M18, T-C2P-04/11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagesToPdfOptions {
    /// Page size. Default `Fit` (the pre-M18 behaviour).
    pub page_size: ImagesPageSize,
    /// Orientation for fixed page sizes. Default Portrait.
    pub orientation: ImagesOrientation,
    /// Margins for fixed page sizes. Default None.
    pub margin: ImagesMargin,
    /// How the image fills the page. Default Fit.
    pub fit: ImagesFit,
    /// Extra quarter-turns clockwise per input file, in input order
    /// (0..=3 each; a shorter list means 0 for the missing files).
    /// Applied after the EXIF orientation (M18 manual rotation).
    pub rotations: Vec<u8>,
}

impl Default for ImagesToPdfOptions {
    fn default() -> Self {
        ImagesToPdfOptions {
            page_size: ImagesPageSize::Fit,
            orientation: ImagesOrientation::Portrait,
            margin: ImagesMargin::None,
            fit: ImagesFit::Fit,
            rotations: Vec::new(),
        }
    }
}

impl ImagesToPdfOptions {
    /// Fixed page size in points, or `None` for `Fit`.
    fn page_dims(&self) -> Option<(f32, f32)> {
        let (w, h) = match self.page_size {
            ImagesPageSize::Fit => return None,
            ImagesPageSize::A4 => (595.28, 841.89),
            ImagesPageSize::Letter => (612.0, 792.0),
        };
        Some(match self.orientation {
            ImagesOrientation::Portrait => (w, h),
            ImagesOrientation::Landscape => (h, w),
        })
    }

    /// Extra quarter-turns for input `index` (0 when unset).
    fn rotation_for(&self, index: usize) -> u8 {
        self.rotations.get(index).copied().unwrap_or(0) % 4
    }
}

/// An embedded image: pixel size and the stream bytes + filter.
struct BuiltImage {
    width_px: u32,
    height_px: u32,
    /// Stream content bytes.
    data: Vec<u8>,
    /// `/DCTDecode` for JPEG data, `/FlateDecode` for raw RGB data
    /// (already flate-compressed), `None` for raw RGB data that
    /// lopdf left uncompressed.
    filter: Option<&'static str>,
}

/// Maximum page dimension in points (the PDF user-space limit).
const MAX_PAGE_PT: f32 = 14_400.0;

/// JPEG quality for re-encoded images (T-C2P-04: image quality is
/// preserved as far as the PDF format allows; the image is not
/// re-compressed to a lower quality by default — 90 keeps a decoded
/// image visually unchanged while still using JPEG storage).
const JPEG_QUALITY: u8 = 90;

/// Build one PDF from image files (T-C2P-04..11).
///
/// `progress(done, total)` is called after each input file is
/// processed (converted or reported failed), with `total` the number
/// of input files. `cancel` is checked before each file; a cancelled
/// run writes nothing.
///
/// M18 options: fixed page size / orientation / margins / fit-fill
/// and a per-file manual rotation, via
/// [`images_to_pdf_with_options`]; this wrapper keeps the pre-M18
/// defaults (one page per image, sized to the image).
pub fn images_to_pdf(
    inputs: &[&Path],
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<ImagesToPdfOutcome, Error> {
    images_to_pdf_with_options(inputs, &ImagesToPdfOptions::default(), output, progress, cancel)
}

/// Build one PDF from image files with options (M18, T-C2P-04/11).
///
/// Same contract as [`images_to_pdf`], plus the M18 options:
/// fixed page size (A4 / US Letter) with orientation and margins,
/// fit-vs-fill placement, and one manual quarter-turn rotation per
/// input file (applied after the EXIF orientation).
pub fn images_to_pdf_with_options(
    inputs: &[&Path],
    options: &ImagesToPdfOptions,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<ImagesToPdfOutcome, Error> {
    let total = inputs.len();
    let mut pages: Vec<BuiltPage> = Vec::new();
    let mut failed: Vec<ImageFailure> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for (index, input) in inputs.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        match convert_file(input, options, options.rotation_for(index)) {
            Ok((mut converted, note)) => {
                pages.append(&mut converted);
                if let Some(note) = note {
                    notes.push(note);
                }
            }
            Err(reason) => failed.push(ImageFailure {
                path: input.to_path_buf(),
                reason,
            }),
        }
        progress(index + 1, total);
    }
    if pages.is_empty() {
        let detail = if failed.is_empty() {
            "no input files were given".to_string()
        } else {
            let reasons: Vec<String> = failed
                .iter()
                .map(|f| {
                    format!(
                        "{}: {}",
                        f.path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| f.path.display().to_string()),
                        f.reason
                    )
                })
                .collect();
            format!("no image could be converted — {}", reasons.join("; "))
        };
        return Err(Error::Unparseable {
            path: output.to_path_buf(),
            detail,
        });
    }
    write_pdf(&pages, output)?;
    Ok(ImagesToPdfOutcome {
        page_count: pages.len(),
        failed,
        notes,
    })
}

/// Convert one image file to one or more PDF pages. Returns the pages
/// plus an optional note (e.g. "first frame only"). `Err(reason)` is
/// a per-file failure, reported — never a panic, never a blank page.
/// `rotation` is the manual extra quarter-turns clockwise (M18),
/// applied after the EXIF orientation.
fn convert_file(
    input: &Path,
    options: &ImagesToPdfOptions,
    rotation: u8,
) -> std::result::Result<(Vec<BuiltPage>, Option<String>), String> {
    let len = std::fs::metadata(input)
        .map(|m| m.len())
        .map_err(|e| format!("could not be read ({e})"))?;
    if len == 0 {
        return Err("empty file (0 bytes)".to_string());
    }
    let format = ImageReader::open(input)
        .map_err(|e| format!("could not be read ({e})"))?
        .with_guessed_format()
        .map_err(|e| format!("could not be read ({e})"))?
        .format();
    let Some(format) = format else {
        // The `image` crate does not know this format at all. Name
        // the two known-but-unsupported families by their magic bytes
        // (HEIC/SVG) so the report is specific; anything else is a
        // plain "not a supported image".
        return Err(unsupported_reason(input));
    };
    match format {
        ImageFormat::Jpeg => convert_jpeg(input, options, rotation),
        ImageFormat::Png => convert_decoded(input, format, options, rotation).map(|p| (p, None)),
        ImageFormat::WebP => {
            convert_decoded(input, format, options, rotation).map(|p| (p, Some(webp_note(input))))
        }
        ImageFormat::Bmp => convert_decoded(input, format, options, rotation).map(|p| (p, None)),
        ImageFormat::Gif => {
            convert_decoded(input, format, options, rotation).map(|p| (p, Some(gif_note(input))))
        }
        ImageFormat::Tiff => convert_tiff(input, options, rotation),
        // U6 (HEIC) / U7 (SVG): no decoder or renderer for these is in
        // the stack. Report plainly (arch §3.5 E6 fallback), never
        // silently drop the file and never emit a blank page.
        ImageFormat::Avif => Err("HEIC/AVIF photos are not supported in this build (no HEIC decoder bundled — U6)".to_string()),
        _ => Err(format!(
            "{} images are not supported in this build",
            format.extensions_str().first().copied().unwrap_or("this format")
        )),
    }
}

/// Reason for a file the `image` crate could not identify: name the
/// HEIC and SVG families by their magic bytes (U6/U7 — no decoder or
/// renderer bundled), otherwise a plain "not a supported image".
fn unsupported_reason(input: &Path) -> String {
    use std::io::Read;
    let mut head = [0u8; 1024];
    let n = std::fs::File::open(input)
        .and_then(|mut f| f.read(&mut head))
        .unwrap_or(0);
    let head = &head[..n];
    // HEIC/HEIF: `....ftypheic|heix|hevc|hevx|heim|heis|hevm|hevs|mif1|msf1`
    if head.len() >= 12 && &head[4..8] == b"ftyp" {
        let brand = &head[8..12];
        if matches!(
            brand,
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"hevm" | b"hevs"
                | b"mif1" | b"msf1"
        ) {
            return "HEIC photos are not supported in this build (no HEIC decoder bundled — U6)"
                .to_string();
        }
    }
    // SVG: an XML document whose root element is <svg>.
    let text = String::from_utf8_lossy(head);
    let trimmed = text.trim_start();
    if trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && text.contains("<svg")) {
        return "SVG graphics are not supported in this build (no vector renderer bundled — U7)"
            .to_string();
    }
    "not a supported image format".to_string()
}

/// The note for a GIF input: only its first frame is used (T-C2P-11
/// rule 4).
fn gif_note(input: &Path) -> String {
    format!(
        "{}: only the first frame was used",
        input
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| input.display().to_string())
    )
}

/// The note for a WebP input: only its first frame is used
/// (T-C2P-06 edge case: first frame + a statement, never a silent
/// multi-page conversion of every frame).
fn webp_note(input: &Path) -> String {
    format!(
        "{}: only the first frame was used",
        input
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| input.display().to_string())
    )
}

/// Convert a JPEG: passthrough when the stored EXIF orientation is
/// upright and no manual rotation was asked for; otherwise decode +
/// apply the orientation + the manual rotation (M18) + re-encode.
fn convert_jpeg(
    input: &Path,
    options: &ImagesToPdfOptions,
    rotation: u8,
) -> std::result::Result<(Vec<BuiltPage>, Option<String>), String> {
    let reader = ImageReader::open(input)
        .map_err(|e| format!("could not be read ({e})"))?
        .with_guessed_format()
        .map_err(|e| format!("could not be read ({e})"))?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("could not be decoded ({e})"))?;
    let (width_px, height_px) = decoder.dimensions();
    let orientation = decoder
        .orientation()
        .unwrap_or(Orientation::NoTransforms);
    if orientation == Orientation::NoTransforms && rotation % 4 == 0 {
        let bytes = std::fs::read(input).map_err(|e| format!("could not be read ({e})"))?;
        let page = page_for(width_px, height_px, options, BuiltImage {
            width_px,
            height_px,
            data: bytes,
            filter: Some("DCTDecode"),
        });
        return Ok((vec![page], None));
    }
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("could not be decoded ({e})"))?;
    image.apply_orientation(orientation);
    image = rotate_quarter_turns(image, rotation);
    Ok((vec![page_from_rgb(&image, options)], None))
}

/// Apply `turns` extra quarter-turns clockwise to a decoded image
/// (M18 manual rotation). 0 is a no-op.
fn rotate_quarter_turns(image: DynamicImage, turns: u8) -> DynamicImage {
    match turns % 4 {
        0 => image,
        1 => image.rotate90(),
        2 => image.rotate180(),
        _ => image.rotate270(),
    }
}

/// Convert a single-frame raster image (PNG/WebP/BMP/GIF) by decoding
/// it. PNG is stored lossless (FlateDecode, alpha flattened onto
/// white); the others are re-encoded as JPEG quality 90.
fn convert_decoded(
    input: &Path,
    format: ImageFormat,
    options: &ImagesToPdfOptions,
    rotation: u8,
) -> std::result::Result<Vec<BuiltPage>, String> {
    let reader = ImageReader::open(input)
        .map_err(|e| format!("could not be read ({e})"))?
        .with_guessed_format()
        .map_err(|e| format!("could not be read ({e})"))?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("could not be decoded ({e})"))?;
    let orientation = decoder
        .orientation()
        .unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("could not be decoded ({e})"))?;
    image.apply_orientation(orientation);
    image = rotate_quarter_turns(image, rotation);
    if format == ImageFormat::Png {
        Ok(vec![page_from_rgb_lossless(&image, options)])
    } else {
        Ok(vec![page_from_rgb(&image, options)])
    }
}

/// Convert a TIFF: one page per frame (T-C2P-10), via the `tiff`
/// crate's frame iteration (the `image` crate's TIFF decoder exposes
/// only the first frame).
fn convert_tiff(
    input: &Path,
    options: &ImagesToPdfOptions,
    rotation: u8,
) -> std::result::Result<(Vec<BuiltPage>, Option<String>), String> {
    let file = std::fs::File::open(input).map_err(|e| format!("could not be read ({e})"))?;
    let mut decoder = tiff::decoder::Decoder::new(file)
        .map_err(|e| format!("could not be decoded ({e})"))?;
    let mut pages = Vec::new();
    loop {
        let (width_px, height_px) = decoder
            .dimensions()
            .map_err(|e| format!("could not be decoded ({e})"))?;
        let color_type = decoder
            .colortype()
            .map_err(|e| format!("could not be decoded ({e})"))?;
        let decoded = decoder
            .read_image()
            .map_err(|e| format!("could not be decoded ({e})"))?;
        let rgb = tiff_frame_to_rgb(decoded, color_type, width_px, height_px)?;
        let orientation = decoder
            .find_tag_unsigned::<u16>(tiff::tags::Tag::Orientation)
            .ok()
            .flatten()
            .and_then(|v| Orientation::from_exif(v.min(255) as u8))
            .unwrap_or(Orientation::NoTransforms);
        let mut image = DynamicImage::ImageRgb8(
            image::RgbImage::from_raw(width_px, height_px, rgb)
                .ok_or_else(|| "decoded TIFF has the wrong size".to_string())?,
        );
        image.apply_orientation(orientation);
        image = rotate_quarter_turns(image, rotation);
        pages.push(page_from_rgb(&image, options));
        match decoder.next_image() {
            Ok(()) => {}
            Err(_) => break,
        }
    }
    if pages.is_empty() {
        return Err("TIFF file contains no readable frame".to_string());
    }
    Ok((pages, None))
}

/// Convert one decoded TIFF frame to RGB8 bytes.
fn tiff_frame_to_rgb(
    decoded: tiff::decoder::DecodingResult,
    color_type: tiff::ColorType,
    width: u32,
    height: u32,
) -> std::result::Result<Vec<u8>, String> {
    use tiff::ColorType;
    use tiff::decoder::DecodingResult;
    let pixels = (width as usize) * (height as usize);
    // 16-bit samples are reduced to 8 bits (high byte).
    let down16 = |v: Vec<u16>| v.iter().map(|s| (s >> 8) as u8).collect::<Vec<u8>>();
    match (decoded, color_type) {
        (DecodingResult::U8(v), ColorType::Gray(_)) => {
            if v.len() != pixels {
                return Err("unexpected TIFF frame size".to_string());
            }
            Ok(v.iter().flat_map(|g| [*g, *g, *g]).collect())
        }
        (DecodingResult::U16(v), ColorType::Gray(_)) => {
            let v = down16(v);
            if v.len() != pixels {
                return Err("unexpected TIFF frame size".to_string());
            }
            Ok(v.iter().flat_map(|g| [*g, *g, *g]).collect())
        }
        (DecodingResult::U8(v), ColorType::RGB(_)) => {
            if v.len() != pixels * 3 {
                return Err("unexpected TIFF frame size".to_string());
            }
            Ok(v)
        }
        (DecodingResult::U16(v), ColorType::RGB(_)) => {
            let v = down16(v);
            if v.len() != pixels * 3 {
                return Err("unexpected TIFF frame size".to_string());
            }
            Ok(v)
        }
        (DecodingResult::U8(v), ColorType::RGBA(_)) => {
            if v.len() != pixels * 4 {
                return Err("unexpected TIFF frame size".to_string());
            }
            Ok(flatten_rgba(&v))
        }
        (DecodingResult::U16(v), ColorType::RGBA(_)) => {
            let v = down16(v);
            if v.len() != pixels * 4 {
                return Err("unexpected TIFF frame size".to_string());
            }
            Ok(flatten_rgba(&v))
        }
        (DecodingResult::U8(v), ColorType::GrayA(_)) => {
            if v.len() != pixels * 2 {
                return Err("unexpected TIFF frame size".to_string());
            }
            Ok(v
                .chunks_exact(2)
                .flat_map(|ga| {
                    let a = ga[1] as f32 / 255.0;
                    let g = (ga[0] as f32 * a + 255.0 * (1.0 - a)) as u8;
                    [g, g, g]
                })
                .collect())
        }
        (DecodingResult::U8(v), ColorType::CMYK(_)) => {
            if v.len() != pixels * 4 {
                return Err("unexpected TIFF frame size".to_string());
            }
            Ok(v
                .chunks_exact(4)
                .flat_map(|c| {
                    let (c, m, y, k) = (
                        c[0] as f32 / 255.0,
                        c[1] as f32 / 255.0,
                        c[2] as f32 / 255.0,
                        c[3] as f32 / 255.0,
                    );
                    [
                        (255.0 * (1.0 - c) * (1.0 - k)) as u8,
                        (255.0 * (1.0 - m) * (1.0 - k)) as u8,
                        (255.0 * (1.0 - y) * (1.0 - k)) as u8,
                    ]
                })
                .collect())
        }
        (DecodingResult::U8(v), ColorType::Palette(_)) => {
            // The tiff crate expands palettes to RGB on read; a
            // buffer of one byte per pixel means it did not.
            if v.len() == pixels * 3 {
                Ok(v)
            } else {
                Err("palette TIFF frames are not supported in this build".to_string())
            }
        }
        (_, color) => Err(format!("TIFF color type {color:?} is not supported in this build")),
    }
}

/// Flatten RGBA bytes onto a white background (PNG transparency
/// handling: the image content stays fully visible).
fn flatten_rgba(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len() / 4 * 3);
    for px in rgba.chunks_exact(4) {
        let a = px[3] as f32 / 255.0;
        for c in &px[0..3] {
            out.push((*c as f32 * a + 255.0 * (1.0 - a)) as u8);
        }
    }
    out
}

/// One PDF page from a decoded image, re-encoded as JPEG quality 90.
fn page_from_rgb(image: &DynamicImage, options: &ImagesToPdfOptions) -> BuiltPage {
    let rgb = image.to_rgb8();
    let (width_px, height_px) = rgb.dimensions();
    let mut buf = Cursor::new(Vec::new());
    let mut encoder = JpegEncoder::new_with_quality(&mut buf, JPEG_QUALITY);
    encoder
        .encode(
            rgb.as_raw(),
            width_px,
            height_px,
            image::ExtendedColorType::Rgb8,
        )
        .expect("JPEG encode of decoded pixels cannot fail");
    page_for(
        width_px,
        height_px,
        options,
        BuiltImage {
            width_px,
            height_px,
            data: buf.into_inner(),
            filter: Some("DCTDecode"),
        },
    )
}

/// One PDF page from a decoded image, stored lossless (FlateDecode
/// RGB): the PNG path, so screenshots and text stay sharp.
fn page_from_rgb_lossless(image: &DynamicImage, options: &ImagesToPdfOptions) -> BuiltPage {
    // Flatten alpha onto white first: RGB8 alone drops the alpha
    // channel and transparent pixels would come out black.
    let rgba = image.to_rgba8();
    let rgb = flatten_rgba(rgba.as_raw());
    let (width_px, height_px) = rgba.dimensions();
    page_for(
        width_px,
        height_px,
        options,
        BuiltImage {
            width_px,
            height_px,
            data: rgb,
            filter: Some("FlateDecode"),
        },
    )
}

/// Page geometry for an image (M18): where the image sits on its
/// page, and how big the page is.
///
/// - `Fit` page size: the page is the image's pixel size in points
///   at 72 dpi, scaled down only to fit the 14,400 pt PDF page limit;
///   the image fills the page.
/// - Fixed page size (A4 / US Letter): the page is that size (swapped
///   for landscape); the image is placed inside the content box (the
///   page minus the margins), centred. `Fit` scales it to fit inside
///   the box (letterboxed); `Fill` scales it to cover the box and the
///   page clips the overflow.
fn page_for(
    width_px: u32,
    height_px: u32,
    options: &ImagesToPdfOptions,
    image: BuiltImage,
) -> BuiltPage {
    let Some((page_w, page_h)) = options.page_dims() else {
        // Fit page size (pre-M18 behaviour): the image is the page.
        let scale = (MAX_PAGE_PT / width_px.max(height_px) as f32).min(1.0);
        let (w, h) = (width_px as f32 * scale, height_px as f32 * scale);
        return BuiltPage {
            page_width_pt: w,
            page_height_pt: h,
            draw_x_pt: 0.0,
            draw_y_pt: 0.0,
            draw_width_pt: w,
            draw_height_pt: h,
            clip_to_content_box: false,
            content_box: (0.0, 0.0, w, h),
            image,
        };
    };
    let margin = options.margin.points();
    let (box_x, box_y) = (margin, margin);
    let (box_w, box_h) = ((page_w - 2.0 * margin).max(1.0), (page_h - 2.0 * margin).max(1.0));
    let image_w = width_px as f32;
    let image_h = height_px as f32;
    let scale = match options.fit {
        ImagesFit::Fit => (box_w / image_w).min(box_h / image_h),
        ImagesFit::Fill => (box_w / image_w).max(box_h / image_h),
    };
    let (draw_w, draw_h) = (image_w * scale, image_h * scale);
    BuiltPage {
        page_width_pt: page_w,
        page_height_pt: page_h,
        draw_x_pt: box_x + (box_w - draw_w) / 2.0,
        draw_y_pt: box_y + (box_h - draw_h) / 2.0,
        draw_width_pt: draw_w,
        draw_height_pt: draw_h,
        clip_to_content_box: matches!(options.fit, ImagesFit::Fill),
        content_box: (box_x, box_y, box_w, box_h),
        image,
    }
}

/// Write the built pages as a PDF: one page per image, the image
/// drawn at its computed rectangle (`q w 0 0 h x y cm /Im0 Do Q`).
/// In Fill mode the drawing is clipped to the content box first
/// (`x y w h re W n`), so the overflowing part of the image is
/// cropped instead of spilling onto the margins.
fn write_pdf(pages: &[BuiltPage], output: &Path) -> std::result::Result<(), Error> {
    let mut doc = Document::with_version("1.7");
    let mut page_ids: Vec<ObjectId> = Vec::with_capacity(pages.len());
    for page in pages {
        let image_id = add_image(&mut doc, &page.image)?;
        let content = if page.clip_to_content_box {
            let (bx, by, bw, bh) = page.content_box;
            format!(
                "q {} {} {} {} re W n {} 0 0 {} {} {} cm /Im0 Do Q",
                fmt_num(bx),
                fmt_num(by),
                fmt_num(bw),
                fmt_num(bh),
                fmt_num(page.draw_width_pt),
                fmt_num(page.draw_height_pt),
                fmt_num(page.draw_x_pt),
                fmt_num(page.draw_y_pt)
            )
        } else {
            format!(
                "q {} 0 0 {} {} {} cm /Im0 Do Q",
                fmt_num(page.draw_width_pt),
                fmt_num(page.draw_height_pt),
                fmt_num(page.draw_x_pt),
                fmt_num(page.draw_y_pt)
            )
        };
        let mut content_stream = Stream::new(Dictionary::new(), content.into_bytes());
        let _ = content_stream.compress();
        let content_id = doc.add_object(content_stream);
        let page_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Page".to_vec()));
            d.set(
                b"MediaBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Real(page.page_width_pt),
                    Object::Real(page.page_height_pt),
                ]),
            );
            d.set(
                b"Resources",
                Object::Dictionary({
                    let mut r = Dictionary::new();
                    r.set(
                        b"XObject",
                        Object::Dictionary({
                            let mut x = Dictionary::new();
                            x.set(b"Im0", Object::Reference(image_id));
                            x
                        }),
                    );
                    r
                }),
            );
            d.set(b"Contents", Object::Reference(content_id));
            d
        }));
        page_ids.push(page_id);
    }
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(
            b"Kids",
            Object::Array(page_ids.iter().map(|id| Object::Reference(*id)).collect()),
        );
        d.set(b"Count", Object::Integer(page_ids.len() as i64));
        d
    }));
    for pid in &page_ids {
        if let Ok(page) = doc.get_dictionary_mut(*pid) {
            page.set(b"Parent", Object::Reference(pages_id));
        }
    }
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    doc.save(output).map_err(Error::Io)?;
    Ok(())
}

/// Add one image XObject to the document.
fn add_image(doc: &mut Document, image: &BuiltImage) -> std::result::Result<ObjectId, Error> {
    let mut dict = Dictionary::new();
    dict.set(b"Type", Object::Name(b"XObject".to_vec()));
    dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
    dict.set(b"Width", Object::Integer(image.width_px as i64));
    dict.set(b"Height", Object::Integer(image.height_px as i64));
    dict.set(b"ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    dict.set(b"BitsPerComponent", Object::Integer(8));
    let mut stream = Stream::new(dict, image.data.clone());
    match image.filter {
        Some("DCTDecode") => {
            stream.dict.set(b"Filter", Object::Name(b"DCTDecode".to_vec()));
        }
        Some("FlateDecode") => {
            // Flate-compress the raw RGB bytes; when compression does
            // not pay (tiny images) lopdf leaves the stream raw and
            // sets no filter — both forms are valid, and the dict
            // records whichever happened.
            let _ = stream.compress();
        }
        _ => {}
    }
    Ok(doc.add_object(stream))
}

/// Format a point value for a content stream: whole numbers without a
/// decimal point, others with up to 3 decimals.
fn fmt_num(value: f32) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        format!("{value:.3}")
    }
}
