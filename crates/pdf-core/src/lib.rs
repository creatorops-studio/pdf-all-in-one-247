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

//! `pdf-core` — the document engine of PDF All in One 247.
//!
//! Layer 3 of the architecture (spec/architecture-spec.md §2.3). It is the
//! only layer that understands PDF structure. It has zero UI dependencies,
//! no network dependency, and no hidden global state. Every operation can
//! run headlessly against fixture files and its output re-parsed and checked.
//!
//! Modules (skeleton — implementations land with the MVP tools):
//! - `document`: open, parse, represent a PDF document.
//! - `pages`: structural page operations (merge, split, reorder, rotate...).
//! - `text`: text and image extraction.
//! - `create`: building new PDFs from images, text, tables.
//! - `security`: password protection, unlocking, permissions, metadata.
//! - `render`: rendering requests — asks the rendering adapter (Layer 4)
//!   for a page bitmap; `pdf-core` never renders pixels itself.
//! - `error`: typed errors — damaged, truncated, encrypted-without-password
//!   input is an error value, never a panic.

pub mod auto_rotate;
pub mod compress;
pub mod create;
pub mod document;
pub mod error;
pub mod export;
pub mod m21;
pub mod m22;
pub mod ocr;
pub mod office;
pub mod organize;
pub mod pages;
pub mod pdfa;
pub mod process;
pub mod render;
pub mod security;
pub mod stamp;
pub mod text;

/// M7 public API: document validation, merge, and the typed error.
pub use document::{DocumentInfo, open_and_validate, page_size_pt};
pub use error::Error;
pub use pages::{
    MergeInput, MergeOptions, MergeOutcome, PageOrientation, PageSelection, RotateOutcome,
    RotatePageFilter, Rotation, SplitMode, dedupe_pages_sorted, extract_pages, merge_pdfs,
    merge_pdfs_with_options, page_orientations, rotate_pdf, rotate_pdf_per_page, split_plan,
    split_unselected_pages,
};

/// M8 public API: Auto-Rotate (T-ORG-09 rules 5–13).
pub use auto_rotate::{
    DetectionMethod, OSD_CONFIDENCE_THRESHOLD, OSD_MAJORITY_MIN_PAGES, OSD_MAJORITY_MIN_SHARE,
    OSD_RENDER_DPI, OSD_RETRY_RENDER_DPI, OcrAdapter, PageRotationResult,
    TESSERACT_MISSING_MESSAGE, TesseractCli,
    apply_rotations, auto_rotate, auto_rotate_preflight, auto_rotate_with_ocr, detect_rotations,
    detect_rotations_with_ocr, resolve_tesseract_binary, tesseract_runs,
};

/// M9 public API: Organize Pages (T-ORG-03/04/05/06/07/08).
pub use organize::{OrganizeEntry, OrganizeExtract, OrganizeOutcome, OrganizePlan, organize_pages};

/// M9 public API: Images to PDF (T-C2P-04..11).
pub use create::{
    ImageFailure, ImagesFit, ImagesMargin, ImagesOrientation, ImagesPageSize,
    ImagesToPdfOptions, ImagesToPdfOutcome, images_to_pdf, images_to_pdf_with_options,
};

/// M9 public API: PDF to Images (T-CFP-01..05) and PDF to Text (T-CFP-12).
pub use export::{
    ExportImageFormat, ExtractImagesOutcome, ExtractedImage, MAX_DPI, MIN_DPI, PdfToImagesMode,
    PdfToImagesOptions, extract_embedded_images, pdf_to_images,
};
pub use text::{PdfToTextOutcome, pdf_to_text};

/// M9 public API: Compress PDF (T-CMP-01..06).
pub use compress::{
    CompressOptions, CompressOutcome, CompressQuality, compress_pdf, compress_pdf_to_target,
    target_size_for_tool,
};

/// M9 public API: Protect / Unlock PDF (T-SEC-01/02).
pub use security::{
    EncryptionStrength, ProtectOutcome, ProtectRestriction, ProtectRestrictions, UnlockOutcome,
    is_protected, protect_pdf, read_protections, unlock_pdf,
};

/// M9 public API: OCR PDF (T-OCR-01).
pub use ocr::{OcrOptions, OcrOutcome, available_languages, ocr_pdf};

/// M19 public API: Watermark (T-EDT-04), Page Numbers (T-ORG-25),
/// Crop (T-EDT-03), Header & Footer (T-EDT-06).
pub use stamp::{
    BaseFont, CropMarginsMm, CropOptions, CropOutcome, HeaderFooterOptions, HeaderFooterOutcome,
    NumberFormat, NumberMargin, PageNumberMode, PageNumberOptions, PageNumberOutcome,
    StampFontSize, StampHAlign, StampVAlign, WatermarkKind, WatermarkLayer, WatermarkOptions,
    WatermarkOutcome, WatermarkPosition, WatermarkScope, base_font_from_name, crop_check,
    crop_pdf, header_footer_pdf, page_numbers_pdf, parse_hex_color, watermark_pdf,
};

/// M21 public API: Redact (T-SEC-11), Compare (T-VEW-02), Repair
/// (T-CMP-13), Edit (T-EDT-01) and Sign (T-EDT-07). Scan to PDF
/// (T-C2P-35) reuses the M18 Images-to-PDF engine, so it has no
/// engine entry of its own here.
pub use m21::{
    CompareChangeKind, CompareMode, CompareOptions, CompareOutcome, EditItem, EditOptions,
    EditOutcome, MM_TO_PT, PageChange, RedactKind, RedactMatch, RedactOptions, RedactOutcome,
    RedactRect, RepairOutcome, SignField, SignFieldKind, SignOptions, SignOutcome, SignatureFont,
    SignatureKind, SignaturePlacement, compare_pdfs, edit_pdf, find_redact_matches,
    list_form_fields, parse_hex_color_m21, redact_pdf, repair_pdf, sign_pdf,
};
/// M22 public API: PDF to SVG (T-CFP-06), X.509 digital signature
/// (T-SEC-08), signature validation (T-SEC-09), redact metadata
/// (T-SEC-11 option), local signature requests, and the Sign drag
/// maths.
pub use m22::{
    DigitalSignOptions, DigitalSignOutcome, PdfToSvgOptions, PdfToSvgOutcome, SignRequest,
    SignRequestOutcome, SignatureCheck, SignatureStatus, VisibleSignature, clamp_signature_rect,
    digital_sign_pdf, mm_to_preview_px, pdf_to_svg, prepare_sign_request, preview_px_to_mm,
    redact_metadata, scrub_document_metadata, validate_signatures,
};
pub use render::{TextChar, page_text_chars};

/// M20 public API: Office conversion via LibreOffice headless
/// (T-CFP-07/08/16, T-C2P-01/02/03, T-C2P-34) and PDF/A (T-CMP-08).
pub use office::{
    ExcelLayout, HtmlMargin, HtmlOrientation, HtmlPageSize, HtmlToPdfOptions, OfficeOutcome,
    OfficeStatus, OFFICE_DOWNLOAD_LICENSES, OFFICE_ENV_OVERRIDE, OFFICE_UPDATE_CHECK_URL,
    PINNED_LIBREOFFICE_VERSION, PINNED_LIBREOFFICE_WINDOWS_FILE_NAME,
    PINNED_LIBREOFFICE_WINDOWS_SHA256,
    PINNED_LIBREOFFICE_WINDOWS_SIZE_BYTES, PINNED_LIBREOFFICE_WINDOWS_URL,
    build_xlsx, download_file, html_to_pdf, inject_page_css, latest_stable_version,
    office_data_dir, office_status, office_to_pdf, office_version, parse_office_version,
    parse_stable_versions, pdf_to_excel, pdf_to_powerpoint, pdf_to_word, resolve_office_binary,
    sha256_hex, write_pasted_html, write_zip_stored, zip_entries, zip_has_entry,
    MAX_LONG_PAGE_HEIGHT_MM,
};
/// M20: the MSI installer only exists on Windows (same gate as the
/// definition in `office.rs` and the call site in `app.rs`); without
/// this re-export the Windows cross-compile fails with E0425 even
/// though the Linux check passes, because the call site is cfg'd out
/// on Linux.
#[cfg(target_os = "windows")]
pub use office::install_office_msi;
pub use pdfa::{
    PdfALevel, PdfAOptions, PdfAOutcome, convert_to_pdfa, unembedded_fonts, winansi_to_unicode,
};

/// Crate version (matches the workspace version).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
