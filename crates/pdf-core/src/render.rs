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
//! Integrity (M11b, 2026-12-05): before binding, a Windows `pdfium.dll`
//! candidate is checked against `EXPECTED_PDFIUM_SHA256` /
//! `EXPECTED_PDFIUM_LEN` (spike D measurement). A truncated DLL — the
//! smoke-test failure of 2026-12-05, where Velopack reported success
//! while writing only 73.4% of the file — is reported as `corrupt`,
//! not as "missing" and not as a bare load failure. Non-DLL candidates
//! (Linux `.so`, macOS `.dylib`) are different binaries with different
//! hashes, so they skip the check. When the PDFium binary is replaced,
//! update both constants, `docs/packaging.md`, and CHANGELOG.md.
//!
//! Threading: PDFium makes no thread-safety guarantees, so all PDFium calls
//! go through one serialised gateway — a single `Mutex<Pdfium>` (§3.5).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use pdfium_render::prelude::*;
use sha2::{Digest, Sha256};

use crate::error::{PdfCoreError, Result};

/// Expected SHA-256 of the shipped Windows `pdfium.dll`
/// (chromium/8125 build from `bblanchon/pdfium-binaries`, measured in
/// spike D, `docs/spike-d-pdfium.md`). Full 64 hex characters.
/// Verified at startup before binding (M11b) and after `vpk pack`
/// in `scripts/build-windows-installer.sh`.
pub const EXPECTED_PDFIUM_SHA256: &str =
    "4b0dec92555d69437bef0df37be630181ab3e83a6823ca264ede355a4f2ef994";

/// Expected byte length of the shipped Windows `pdfium.dll`
/// (same spike D binary as `EXPECTED_PDFIUM_SHA256`).
pub const EXPECTED_PDFIUM_LEN: u64 = 7_586_816;

/// Check a PDFium library file against the expected size and SHA-256
/// (M11b). This is the hash half of the startup check; it does NOT
/// bind the library, so it runs on any platform (including this Linux
/// VM, where the Windows DLL cannot be loaded).
///
/// Distinguishes the three failure states the gateway used to collapse
/// into one misleading "missing" message:
/// - file absent/unreadable → error containing `missing`;
/// - file present but wrong size/hash → error containing `corrupt`
///   with expected vs. actual hash and sizes, plus the repair hint;
/// - file present with the right hash → `Ok(())` (a later `bind_to_library`
///   failure is then reported as `could not load`, never as `missing`).
pub fn verify_pdfium_library(path: &Path) -> Result<()> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => {
            return Err(PdfCoreError::Engine(format!(
                "PDFium library missing at {}: {}",
                path.display(),
                e
            )));
        }
    };
    let actual_len = bytes.len() as u64;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let actual_sha256 = format!("{:x}", hasher.finalize());
    if actual_len != EXPECTED_PDFIUM_LEN || actual_sha256 != EXPECTED_PDFIUM_SHA256 {
        return Err(PdfCoreError::Engine(format!(
            "PDFium library is corrupt at {}: expected sha256 {} ({} B), got {} ({} B) — reinstall/repair the app (reinstall or repair via the installer)",
            path.display(),
            EXPECTED_PDFIUM_SHA256,
            EXPECTED_PDFIUM_LEN,
            actual_sha256,
            actual_len
        )));
    }
    Ok(())
}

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
    // Three distinct failure states (M11b) — never collapse them into
    // one "missing" message: (1) no candidate file exists at all,
    // (2) a file exists but fails the size/hash check (`corrupt`),
    // (3) the hash is right but binding fails (`could not load`).
    // `last_error` keeps the most informative failure seen; a later
    // candidate may still bind, so the loop always tries them all.
    let mut saw_existing_file = false;
    let mut last_error = String::from("PDFium library not found");
    for candidate in &candidates {
        if !candidate.exists() {
            if !saw_existing_file {
                last_error = format!("PDFium library not found at {}", candidate.display());
            }
            continue;
        }
        saw_existing_file = true;
        // M11b: verify the Windows DLL before binding. A truncated DLL
        // otherwise fails inside LoadLibrary as ERROR_BAD_EXE_FORMAT
        // with no indication that the file itself is short. Only `.dll`
        // candidates are checked — the Linux `.so` / macOS `.dylib`
        // are different binaries with different hashes.
        if candidate
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
        {
            match verify_pdfium_library(candidate) {
                Ok(()) => {}
                // `verify` only ever returns `Engine`, whose Display
                // adds a "pdf engine error: " prefix — unwrap the inner
                // detail so the gateway message reads cleanly.
                Err(PdfCoreError::Engine(detail)) => {
                    last_error = detail;
                    continue;
                }
                Err(other) => {
                    last_error = format!("{other}");
                    continue;
                }
            }
        }
        match Pdfium::bind_to_library(candidate) {
            Ok(bindings) => {
                let pdfium = Pdfium::new(bindings);
                return Ok(GATEWAY.get_or_init(|| Mutex::new(pdfium)));
            }
            Err(e) => {
                last_error = format!(
                    "could not load PDFium library at {}: {:?}",
                    candidate.display(),
                    e
                );
            }
        }
    }
    // "missing" is only truthful when no candidate file existed at
    // all; otherwise the last recorded failure (corrupt / could not
    // load) already names the problem.
    let tried = candidates
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let message = if saw_existing_file {
        format!(
            "PDFium rendering engine could not be loaded (tried: {}). {}",
            tried, last_error
        )
    } else {
        format!(
            "PDFium rendering engine is missing (tried: {}). {}",
            tried, last_error
        )
    };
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
    render_loaded_page(&document, page_index, dpi, transparent)
}

/// Render one page of an already-loaded document. Shared by the
/// single-page [`render_page`] and the batch
/// [`render_all_pages_rgba`] so both paths render identically.
fn render_loaded_page(
    document: &PdfDocument,
    page_index: u32,
    dpi: f32,
    transparent: bool,
) -> Result<PageBitmap> {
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

/// Render EVERY page of a PDF to RGBA bitmaps at `dpi`, calling
/// `on_page(page_index, bitmap)` after each page, in page order
/// (M16, thumbnail speed).
///
/// The old thumbnail path re-loaded the document (and re-locked the
/// PDFium gateway) for every page — 201 loads for a 200-page file
/// (465 ms on this VM, bench_m16). One load here, one lock, and the
/// callback keeps the progressive UI: each thumbnail appears as
/// soon as it renders. A render failure on one page stops the batch
/// with that page's error; pages already delivered stay delivered.
/// Returns the number of pages rendered.
pub fn render_all_pages_rgba<F>(pdf: &Path, dpi: f32, mut on_page: F) -> Result<usize>
where
    F: FnMut(u32, PageBitmap),
{
    let gateway = pdfium_gateway()?;
    let pdfium = gateway.lock().map_err(|_| {
        PdfCoreError::Engine("PDFium gateway lock was poisoned".to_string())
    })?;
    let document = pdfium
        .load_pdf_from_file(pdf, None)
        .map_err(map_load_error)?;
    let count = document.pages().len();
    for page_index in 0..count {
        let bitmap = render_loaded_page(&document, page_index as u32, dpi, false)?;
        on_page(page_index as u32, bitmap);
    }
    Ok(count as usize)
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

/// One Unicode character on a page with its tight bounding box in
/// PDF points (M21, Redact): origin bottom-left, as PDFium reports
/// it for the page's unrotated coordinate space. `None` characters
/// (no Unicode mapping) are skipped by the caller-facing helper —
/// see [`page_text_chars`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextChar {
    /// The character PDFium reports.
    pub ch: char,
    /// Tight bounding box, points, bottom-left origin.
    pub left: f32,
    /// Tight bounding box, points, bottom-left origin.
    pub bottom: f32,
    /// Tight bounding box, points, bottom-left origin.
    pub right: f32,
    /// Tight bounding box, points, bottom-left origin.
    pub top: f32,
}

/// The Unicode text of one page together with one [`TextChar`] per
/// character, in document order (M21, Redact).
///
/// The text is built from exactly the characters returned here, so
/// a character index into the string is the same index into the
/// bounds list — the caller can map a text match to its rectangle
/// without re-aligning two different text sources. Characters with
/// no Unicode mapping are omitted from both.
///
/// `page_index` is 0-based. Fails when the PDFium library is missing,
/// the file cannot be loaded, or the page does not exist.
pub fn page_text_chars(pdf: &Path, page_index: u32) -> Result<(String, Vec<TextChar>)> {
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
    let mut out_text = String::new();
    let mut out_chars = Vec::new();
    for ch in text.chars().iter() {
        let Some(c) = ch.unicode_char() else {
            continue;
        };
        let Ok(rect) = ch.tight_bounds() else {
            continue;
        };
        out_text.push(c);
        out_chars.push(TextChar {
            ch: c,
            left: rect.left().value,
            bottom: rect.bottom().value,
            right: rect.right().value,
            top: rect.top().value,
        });
    }
    Ok((out_text, out_chars))
}
