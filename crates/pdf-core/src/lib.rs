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
pub mod ocr;
pub mod organize;
pub mod pages;
pub mod render;
pub mod security;
pub mod text;

/// M7 public API: document validation, merge, and the typed error.
pub use document::{DocumentInfo, open_and_validate, page_size_pt};
pub use error::Error;
pub use pages::{
    MergeInput, MergeOptions, MergeOutcome, PageSelection, RotateOutcome, Rotation, SplitMode,
    extract_pages, merge_pdfs, merge_pdfs_with_options, rotate_pdf, split_plan,
};

/// M8 public API: Auto-Rotate (T-ORG-09 rules 5–13).
pub use auto_rotate::{
    DetectionMethod, OcrAdapter, PageRotationResult, TesseractCli,
    TESSERACT_MISSING_MESSAGE, auto_rotate, auto_rotate_preflight,
    auto_rotate_with_ocr, resolve_tesseract_binary, tesseract_runs,
};

/// M9 public API: Organize Pages (T-ORG-03/04/05/06/07/08).
pub use organize::{
    OrganizeEntry, OrganizeExtract, OrganizeOutcome, OrganizePlan, organize_pages,
};

/// M9 public API: Images to PDF (T-C2P-04..11).
pub use create::{ImageFailure, ImagesToPdfOutcome, images_to_pdf};

/// M9 public API: PDF to Images (T-CFP-01..05) and PDF to Text (T-CFP-12).
pub use export::{ExportImageFormat, PdfToImagesOptions, MAX_DPI, MIN_DPI, pdf_to_images};
pub use text::{PdfToTextOutcome, pdf_to_text};

/// M9 public API: Compress PDF (T-CMP-01..06).
pub use compress::{
    CompressOptions, CompressOutcome, CompressQuality, compress_pdf, compress_pdf_to_target,
    target_size_for_tool,
};

/// M9 public API: Protect / Unlock PDF (T-SEC-01/02).
pub use security::{
    EncryptionStrength, ProtectOutcome, UnlockOutcome, is_protected, protect_pdf, unlock_pdf,
};

/// M9 public API: OCR PDF (T-OCR-01).
pub use ocr::{OcrOptions, OcrOutcome, available_languages, ocr_pdf};

/// Crate version (matches the workspace version).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
