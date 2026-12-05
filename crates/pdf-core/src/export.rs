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

//! Export PDF pages as images (T-CFP-01..05, M9).
//!
//! Each selected page is rendered with PDFium at the chosen
//! resolution and encoded to one image file. Pages render in
//! document order, one output file per page, each at its own page
//! size at the chosen resolution (convert-from-pdf.md §T-CFP-01
//! rules 1–4). A page with no visible content still produces an
//! image (a blank image at the page size).
//!
//! Backgrounds: JPG is flattened onto white (the spec's default for
//! transparent regions); PNG and WebP keep the transparent
//! background PDFium renders (T-CFP-02 rule: transparent regions
//! stay transparent); BMP and TIFF have no alpha channel in the
//! `image` crate's encoders, so they are flattened onto white.
//!
//! WebP is lossless-only in this build: the `image` crate's WebP
//! encoder writes VP8L lossless, and no lossy WebP encoder is in
//! the stack. The spec leaves the lossy/lossless choice and its
//! default UNDETERMINED (T-CFP-03), so lossless is the safe shipped
//! behaviour — it still produces files smaller than PNG for the same
//! page — and a lossy mode needs a `libwebp` stack decision
//! (recorded in CHANGELOG.md).
//!
//! SVG export (T-CFP-06) is NOT implemented here: writing SVG needs
//! a vector path (architecture-spec §10 U7, still UNDETERMINED).
//! The runner reports it as unsupported rather than producing a
//! raster image with an `.svg` name.
//!
//! DPI: default 150 (the spec's default for every format). The
//! allowed range is UNDETERMINED in the spec (§16 item 2); the team
//! accepts 36–600 dpi (recorded in CHANGELOG.md) — wide enough for
//! thumbnails and print, narrow enough to bound memory (a Letter
//! page at 600 dpi is ~5100×6600 px).

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use image::codecs::bmp::BmpEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder};

use crate::document::open_and_validate;
use crate::error::{Error, PdfCoreError};
use crate::pages::PageSelection;
use crate::render::{render_page_rgba, render_page_rgba_transparent};

/// One image format PDF pages can be exported to (T-CFP-01..05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportImageFormat {
    Jpeg,
    Png,
    WebP,
    Bmp,
    Tiff,
}

impl ExportImageFormat {
    /// The tool id that exports to this format.
    pub fn from_tool_id(tool_id: &str) -> Option<Self> {
        match tool_id {
            "T-CFP-01" => Some(ExportImageFormat::Jpeg),
            "T-CFP-02" => Some(ExportImageFormat::Png),
            "T-CFP-03" => Some(ExportImageFormat::WebP),
            "T-CFP-04" => Some(ExportImageFormat::Bmp),
            "T-CFP-05" => Some(ExportImageFormat::Tiff),
            _ => None,
        }
    }

    /// File extension (no dot) for this format.
    pub fn extension(self) -> &'static str {
        match self {
            ExportImageFormat::Jpeg => "jpg",
            ExportImageFormat::Png => "png",
            ExportImageFormat::WebP => "webp",
            ExportImageFormat::Bmp => "bmp",
            ExportImageFormat::Tiff => "tiff",
        }
    }

    /// Whether the format keeps the page's transparent background.
    fn keeps_transparency(self) -> bool {
        matches!(self, ExportImageFormat::Png | ExportImageFormat::WebP)
    }
}

/// Options for [`pdf_to_images`].
#[derive(Debug, Clone, PartialEq)]
pub struct PdfToImagesOptions {
    /// Render resolution in dots per inch. Default 150.
    pub dpi: f32,
    /// JPEG quality (1–100) for JPG export. Default 85 (mid-to-high,
    /// the spec's default for T-CFP-01).
    pub jpeg_quality: u8,
    /// Pages to export. Default: all pages.
    pub selection: PageSelection,
}

impl Default for PdfToImagesOptions {
    fn default() -> Self {
        PdfToImagesOptions {
            dpi: 150.0,
            jpeg_quality: 85,
            selection: PageSelection::All,
        }
    }
}

/// Smallest and largest accepted DPI (team decision — see the module
/// docs).
pub const MIN_DPI: f32 = 36.0;
pub const MAX_DPI: f32 = 600.0;

/// Export pages of one PDF as image files (T-CFP-01..05).
///
/// `outputs` holds one path per selected page, in page order — the
/// caller (job runner) owns the naming
/// (`<input-name>-<page-number>.<ext>`, zero-padded to the width of
/// the total page count, convert-from-pdf.md §0.7) and collision
/// handling. The engine renders each page and writes its file; on
/// error or cancel it deletes every file it already wrote, so a
/// failed run leaves no partial output behind.
///
/// Returns the number of files written.
pub fn pdf_to_images(
    input: &Path,
    format: ExportImageFormat,
    options: &PdfToImagesOptions,
    outputs: &[PathBuf],
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<usize, Error> {
    if !(MIN_DPI..=MAX_DPI).contains(&options.dpi) {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: format!(
                "resolution must be between {MIN_DPI} and {MAX_DPI} dpi, got {}",
                options.dpi
            ),
        });
    }
    if !(1..=100).contains(&options.jpeg_quality) {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: format!(
                "JPEG quality must be between 1 and 100, got {}",
                options.jpeg_quality
            ),
        });
    }
    let info = open_and_validate(input)?;
    let pages = options
        .selection
        .resolve(info.page_count as u32, input)?;
    if pages.is_empty() {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: "no pages selected".to_string(),
        });
    }
    if outputs.len() != pages.len() {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: format!(
                "internal error: {} output paths for {} selected pages",
                outputs.len(),
                pages.len()
            ),
        });
    }
    let total = pages.len();
    let mut written: Vec<&PathBuf> = Vec::with_capacity(total);
    let result = (|| {
        for (index, page) in pages.iter().enumerate() {
            if cancel.load(Ordering::SeqCst) {
                return Err(Error::Cancelled);
            }
            let bitmap = if format.keeps_transparency() {
                render_page_rgba_transparent(input, page - 1, options.dpi)
            } else {
                render_page_rgba(input, page - 1, options.dpi)
            }
            .map_err(|e| map_render_error(input, e))?;
            let bytes = encode_image(format, &bitmap, options.jpeg_quality)
                .map_err(|detail| Error::Unparseable {
                    path: input.to_path_buf(),
                    detail,
                })?;
            std::fs::write(&outputs[index], &bytes).map_err(Error::Io)?;
            written.push(&outputs[index]);
            progress(index + 1, total);
        }
        Ok(total)
    })();
    match result {
        Ok(count) => Ok(count),
        Err(e) => {
            for path in &written {
                let _ = std::fs::remove_file(path);
            }
            Err(e)
        }
    }
}

/// Encode one rendered RGBA bitmap to the target format's bytes.
fn encode_image(
    format: ExportImageFormat,
    bitmap: &crate::render::PageBitmap,
    jpeg_quality: u8,
) -> std::result::Result<Vec<u8>, String> {
    let (width, height) = (bitmap.width, bitmap.height);
    let mut buf = Cursor::new(Vec::new());
    match format {
        ExportImageFormat::Jpeg => {
            let rgb = flatten_on_white(&bitmap.rgba);
            let mut encoder = JpegEncoder::new_with_quality(&mut buf, jpeg_quality);
            encoder
                .encode(&rgb, width, height, ExtendedColorType::Rgb8)
                .map_err(|e| format!("JPEG encoding failed: {e}"))?;
        }
        ExportImageFormat::Png => {
            let encoder = PngEncoder::new(&mut buf);
            encoder
                .write_image(&bitmap.rgba, width, height, ExtendedColorType::Rgba8)
                .map_err(|e| format!("PNG encoding failed: {e}"))?;
        }
        ExportImageFormat::WebP => {
            // Lossless-only in this build (see the module docs).
            let encoder = WebPEncoder::new_lossless(&mut buf);
            encoder
                .write_image(&bitmap.rgba, width, height, ExtendedColorType::Rgba8)
                .map_err(|e| format!("WebP encoding failed: {e}"))?;
        }
        ExportImageFormat::Bmp => {
            let rgb = flatten_on_white(&bitmap.rgba);
            let encoder = BmpEncoder::new(&mut buf);
            encoder
                .write_image(&rgb, width, height, ExtendedColorType::Rgb8)
                .map_err(|e| format!("BMP encoding failed: {e}"))?;
        }
        ExportImageFormat::Tiff => {
            let rgb = flatten_on_white(&bitmap.rgba);
            return encode_tiff(&rgb, width, height);
        }
    }
    Ok(buf.into_inner())
}

/// Encode RGB bytes as a TIFF file, via the `tiff` crate's encoder
/// (one frame, RGB8).
fn encode_tiff(rgb: &[u8], width: u32, height: u32) -> std::result::Result<Vec<u8>, String> {
    use tiff::encoder::colortype::RGB8;
    let mut buf = Cursor::new(Vec::new());
    {
        let mut encoder =
            tiff::encoder::TiffEncoder::new(&mut buf).map_err(|e| format!("TIFF encoding failed: {e}"))?;
        encoder
            .write_image::<RGB8>(width, height, rgb)
            .map_err(|e| format!("TIFF encoding failed: {e}"))?;
    }
    Ok(buf.into_inner())
}

/// Flatten RGBA bytes onto a white background (JPG/BMP/TIFF have no
/// alpha channel).
fn flatten_on_white(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len() / 4 * 3);
    for px in rgba.chunks_exact(4) {
        let a = px[3] as f32 / 255.0;
        for c in &px[0..3] {
            out.push((*c as f32 * a + 255.0 * (1.0 - a)) as u8);
        }
    }
    out
}

/// Map a render-layer error onto the engine error type. An encrypted
/// input is reported as needing a password; anything else names the
/// input file as unreadable. Shared by the PDFium-backed tools
/// (`export.rs`, `text.rs`).
pub(crate) fn map_render_error(input: &Path, e: PdfCoreError) -> Error {
    match e {
        PdfCoreError::Encrypted => Error::EncryptedNoPassword {
            path: input.to_path_buf(),
        },
        PdfCoreError::WrongPassword => Error::WrongPassword {
            path: input.to_path_buf(),
        },
        PdfCoreError::InvalidPdf(detail) | PdfCoreError::Engine(detail) => Error::Unparseable {
            path: input.to_path_buf(),
            detail,
        },
        PdfCoreError::PageOutOfRange(page, count) => Error::Unparseable {
            path: input.to_path_buf(),
            detail: format!("page {page} is beyond the end of the document ({count} pages)"),
        },
        PdfCoreError::Io(e) => Error::Io(e),
    }
}
