// Copyright 2026 CreatorOps Studio
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Rendering requests — page bitmaps for thumbnails and previews.
//!
//! Layer 3 of the architecture (spec/architecture-spec.md §2.3): `pdf-core`
//! does not render pixels itself; it asks the rendering adapter (Layer 4,
//! PDFium via `pdfium-render` 0.9.6) for a page bitmap and hands the bitmap
//! back upward. The UI never touches PDF bytes and never calls the adapter
//! directly (§2.6 rules 1–2): it calls these functions only.
//!
//! PROVISIONAL (spike E, 2026-12-04): `page_count` is served here through
//! the rendering adapter because the `document` module (page tree) is still
//! a skeleton with no page-count API. Once the document model lands, page
//! count must move to `document` and this function must be removed.
//!
//! PDFium binary: the `pdfium-render` crate ships no binary (spike D).
//! The binary is located, in order: the `PDFIUM_LIB` environment variable
//! (full path to the library file), a library file next to the executable,
//! `./libpdfium.so` / `./pdfium/lib/libpdfium.so` (development layout).
//! Packaging must ship the binary next to the executable; a missing binary
//! is a typed error, never a crash (§3.5).
//!
//! Threading: PDFium makes no thread-safety guarantees, so all PDFium calls
//! go through one serialised gateway — a single `Mutex<Pdfium>` (§3.5).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use pdfium_render::prelude::*;

use crate::error::{PdfCoreError, Result};

/// A rendered page bitmap: RGBA bytes, row-major, top to bottom.
#[derive(Debug, Clone)]
pub struct PageBitmap {
    /// Bitmap width in pixels.
    pub width: u32,
    /// Bitmap height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes, RGBA, unpremultiplied.
    pub rgba: Vec<u8>,
}

/// Candidate locations for the PDFium library, in search order.
/// The `PDFIUM_LIB` environment variable (full file path) wins.
fn candidate_library_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(env_path) = std::env::var("PDFIUM_LIB") {
        if !env_path.is_empty() {
            let env_path = PathBuf::from(env_path);
            paths.push(env_path.clone());
            // A relative PDFIUM_LIB is documented from the workspace
            // root (CHANGELOG Phase 0 / M7 entries), but a test binary
            // runs with its package directory as the working directory
            // — so also try the same path anchored at the workspace
            // root. Harmless when the anchored file does not exist:
            // the candidate is skipped like any other miss.
            if env_path.is_relative() {
                paths.push(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../")
                        .join(&env_path),
                );
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(Pdfium::pdfium_platform_library_name_at_path(dir));
        }
    }
    // Development layouts: library next to the working directory, or under
    // ./pdfium/lib/ (the layout spike D used for its downloaded binary).
    paths.push(Pdfium::pdfium_platform_library_name_at_path("."));
    paths.push(PathBuf::from("pdfium").join("lib").join(Pdfium::pdfium_platform_library_name()));
    paths
}

/// The single serialised PDFium gateway, plus the bind error if binding failed.
fn pdfium_gateway() -> Result<&'static Mutex<Pdfium>> {
    static GATEWAY: OnceLock<Mutex<Pdfium>> = OnceLock::new();
    static BIND_ERROR: OnceLock<String> = OnceLock::new();

    if let Some(gateway) = GATEWAY.get() {
        return Ok(gateway);
    }
    if let Some(err) = BIND_ERROR.get() {
        return Err(PdfCoreError::Engine(err.clone()));
    }

    let candidates = candidate_library_paths();
    let mut last_error = String::from("PDFium library not found");
    for candidate in &candidates {
        if !candidate.exists() {
            last_error = format!("PDFium library not found at {}", candidate.display());
            continue;
        }
        match Pdfium::bind_to_library(candidate) {
            Ok(bindings) => {
                let pdfium = Pdfium::new(bindings);
                return Ok(GATEWAY.get_or_init(|| Mutex::new(pdfium)));
            }
            Err(e) => {
                last_error = format!("could not load PDFium library at {}: {:?}", candidate.display(), e);
            }
        }
    }
    let message = format!(
        "PDFium rendering engine is missing (tried: {}). {}",
        candidates
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", "),
        last_error
    );
    let _ = BIND_ERROR.set(message.clone());
    Err(PdfCoreError::Engine(message))
}

/// Map a pdfium-render load error onto the typed `pdf-core` error.
/// A password error means the document is encrypted and no (correct)
/// password was supplied; everything else is an invalid/damaged PDF.
fn map_load_error(e: PdfiumError) -> PdfCoreError {
    match e {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            PdfCoreError::Encrypted
        }
        other => PdfCoreError::InvalidPdf(format!("{:?}", other)),
    }
}
///
/// `page_index` is 0-based. `dpi` is the target resolution (72 dpi renders
/// the page at its point size; a thumbnail typically asks for ~36–72 dpi).
pub fn render_page_rgba(pdf: &Path, page_index: u32, dpi: f32) -> Result<PageBitmap> {
    render_page(pdf, page_index, dpi, false)
}

/// Render one page to an RGBA bitmap with a transparent background
/// (M9, T-CFP-02/03): the bitmap is cleared transparent before
/// rendering, so page regions with no content stay transparent in
/// the output (PNG/WebP) instead of being filled white. The default
/// [`render_page_rgba`] clears white.
pub fn render_page_rgba_transparent(pdf: &Path, page_index: u32, dpi: f32) -> Result<PageBitmap> {
    render_page(pdf, page_index, dpi, true)
}

fn render_page(pdf: &Path, page_index: u32, dpi: f32, transparent: bool) -> Result<PageBitmap> {
    let gateway = pdfium_gateway()?;
    let pdfium = gateway.lock().map_err(|_| {
        PdfCoreError::Engine("PDFium gateway lock was poisoned".to_string())
    })?;
    let document = pdfium
        .load_pdf_from_file(pdf, None)
        .map_err(map_load_error)?;
    let page_count = document.pages().len();
    if page_index as i32 >= page_count {
        return Err(PdfCoreError::PageOutOfRange(
            page_index as usize,
            page_count as usize,
        ));
    }
    let page = document
        .pages()
        .get(page_index as i32)
        .map_err(|e| PdfCoreError::Engine(format!("{:?}", e)))?;
    let mut config = PdfRenderConfig::new().scale_page_by_factor(dpi / 72.0);
    if transparent {
        config = config.set_clear_color(PdfColor::new(0, 0, 0, 0));
    }
    let bitmap = page
        .render_with_config(&config)
        .map_err(|e| PdfCoreError::Engine(format!("{:?}", e)))?;
    let image = bitmap
        .as_image()
        .map_err(|e| PdfCoreError::Engine(format!("{:?}", e)))?;
    let rgba_image = image.to_rgba8();
    let (width, height) = rgba_image.dimensions();
    Ok(PageBitmap {
        width,
        height,
        rgba: rgba_image.into_raw(),
    })
}

/// The Unicode text of one page (M9, T-CFP-12), in the order
/// PDFium reports it (document order, via `FPDFText_GetBoundedText`
/// over the whole page). An empty string means the page has no text
/// layer — it never means an error.
///
/// `page_index` is 0-based. Fails when the PDFium library is missing,
/// the file cannot be loaded, or the page does not exist.
pub fn page_text(pdf: &Path, page_index: u32) -> Result<String> {
    let gateway = pdfium_gateway()?;
    let pdfium = gateway.lock().map_err(|_| {
        PdfCoreError::Engine("PDFium gateway lock was poisoned".to_string())
    })?;
    let document = pdfium
        .load_pdf_from_file(pdf, None)
        .map_err(map_load_error)?;
    let count = document.pages().len();
    if page_index as i32 >= count {
        return Err(PdfCoreError::PageOutOfRange(
            page_index as usize,
            count as usize,
        ));
    }
    let page = document
        .pages()
        .get(page_index as i32)
        .map_err(|e| PdfCoreError::Engine(format!("{:?}", e)))?;
    let text = page
        .text()
        .map_err(|e| PdfCoreError::Engine(format!("{:?}", e)))?;
    Ok(text.all())
}

/// Number of pages in a PDF.
///
/// PROVISIONAL: served through the rendering adapter until the document
/// model lands (see the module docs). Returns `Encrypted` for a
/// password-protected document opened without a password.
pub fn page_count(pdf: &Path) -> Result<usize> {
    let gateway = pdfium_gateway()?;
    let pdfium = gateway.lock().map_err(|_| {
        PdfCoreError::Engine("PDFium gateway lock was poisoned".to_string())
    })?;
    let document = pdfium
        .load_pdf_from_file(pdf, None)
        .map_err(map_load_error)?;
    Ok(document.pages().len() as usize)
}

/// The Unicode characters of one page with their baseline angles
/// (M8, T-ORG-09 text-angle vote).
///
/// Returns `(character, angle_degrees)` for every character PDFium
/// reports on the page, in document order. The angle is PDFium's
/// `FPDFText_GetCharAngle`: the character's baseline angle in degrees,
/// measured clockwise as displayed when the page's stored `/Rotate` is
/// 0 — it does NOT include the stored `/Rotate` (verified by probe
/// 2026-12-04: upright text with stored `/Rotate` 90 still reports
/// angle 0). Whitespace and characters without a usable angle are
/// included here as reported; the caller (the text vote) decides what
/// counts as usable text.
///
/// `page_index` is 0-based. Fails when the PDFium library is missing,
/// the file cannot be loaded, or the page does not exist.
pub(crate) fn page_text_char_angles(
    pdf: &Path,
    page_index: u32,
) -> Result<Vec<(char, f32)>> {
    let gateway = pdfium_gateway()?;
    let pdfium = gateway.lock().map_err(|_| {
        PdfCoreError::Engine("PDFium gateway lock was poisoned".to_string())
    })?;
    let document = pdfium
        .load_pdf_from_file(pdf, None)
        .map_err(map_load_error)?;
    let count = document.pages().len();
    if page_index as i32 >= count {
        return Err(PdfCoreError::PageOutOfRange(
            page_index as usize,
            count as usize,
        ));
    }
    let page = document
        .pages()
        .get(page_index as i32)
        .map_err(|e| PdfCoreError::Engine(format!("{:?}", e)))?;
    let text = page
        .text()
        .map_err(|e| PdfCoreError::Engine(format!("{:?}", e)))?;
    let mut out = Vec::new();
    for ch in text.chars().iter() {
        if let (Some(c), Ok(angle)) = (ch.unicode_char(), ch.angle_degrees()) {
            out.push((c, angle));
        }
    }
    Ok(out)
}
