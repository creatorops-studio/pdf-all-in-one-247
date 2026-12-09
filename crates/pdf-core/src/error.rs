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

//! Typed errors for `pdf-core`.
//!
//! Every layer returns typed errors. A damaged input file, a missing
//! engine, a failed download, or a wrong password is an error value
//! that becomes a user-visible message — never a panic and never a
//! silent failure (spec/architecture-spec.md §2.6 rule 5).

use std::path::PathBuf;

use thiserror::Error;

/// Errors returned by `pdf-core` operations.
#[derive(Debug, Error)]
pub enum PdfCoreError {
    /// The file could not be opened or read.
    #[error("could not read file: {0}")]
    Io(#[from] std::io::Error),

    /// The file is not a PDF, or its structure is damaged/truncated.
    #[error("invalid or damaged PDF: {0}")]
    InvalidPdf(String),

    /// The document is encrypted and no (correct) password was supplied.
    #[error("document is encrypted; a password is required")]
    Encrypted,

    /// A password was supplied but it is wrong.
    #[error("incorrect password")]
    WrongPassword,

    /// The requested page does not exist.
    #[error("page {0} out of range (document has {1} pages)")]
    PageOutOfRange(usize, usize),

    /// The underlying PDF library reported an error.
    #[error("pdf engine error: {0}")]
    Engine(String),
}

/// Shorthand result type for `pdf-core`.
pub type Result<T> = std::result::Result<T, PdfCoreError>;

/// Typed errors for `pdf-core` operations (M7).
///
/// This is the error type the document/page operations return. The variants
/// are part of the cross-agent API: other agents match on them, so they must
/// not be renamed. `PdfCoreError` above is kept for the pre-existing
/// `render` module, which uses it; it is not part of the M7 API.
///
/// Display wording here is diagnostic (for logs), not user-facing copy —
/// the app layer maps `kind()` to plain language.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file could not be opened or read (missing file, permission denied,
    /// I/O failure while reading or writing).
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// The file is not a PDF (bad or missing `%PDF-` magic header).
    #[error("not a PDF file: {path}")]
    NotPdf { path: PathBuf },

    /// The file looks like a PDF but cannot be parsed into a usable document
    /// (truncated, damaged, or structurally broken beyond recovery).
    #[error("could not parse PDF {path}: {detail}")]
    Unparseable { path: PathBuf, detail: String },

    /// The document is encrypted and no password was supplied.
    /// (Spike B mandatory rule 2: a plain lopdf load of an encrypted file
    /// succeeds but yields zero objects, so encryption is detected first
    /// and reported here instead of returning an empty document.)
    #[error("PDF is encrypted and no password was supplied: {path}")]
    EncryptedNoPassword { path: PathBuf },

    /// The document is not password-protected (M9e, T-SEC-02): Unlock
    /// refuses an unprotected file rather than producing a pointless
    /// copy.
    #[error("PDF is not password-protected: {path}")]
    NotProtected { path: PathBuf },

    /// An external engine the operation needs is missing or unusable
    /// (M9f, T-OCR-01): tesseract is not installed, or the language
    /// data for a picked language is not installed. The detail is
    /// plain language for the user (no paths, no secrets).
    #[error("OCR engine unavailable: {detail}")]
    EngineUnavailable { detail: String },

    /// A password was supplied but it is wrong.
    #[error("wrong password for PDF: {path}")]
    WrongPassword { path: PathBuf },

    /// The document parsed but has no usable pages (zero-page document, or
    /// no catalog — e.g. a truncated file lopdf "recovered" as an empty
    /// shell). See architecture-spec §9.2 as amended by spike B.
    #[error("PDF has no pages: {path}")]
    EmptyDocument { path: PathBuf },

    /// A download failed (network error, size mismatch, or hash
    /// mismatch — M20, T-C2P-01..03 / T-CMP-08 first-use download).
    /// The detail is plain language for the user; the partial file
    /// is always removed by the downloader.
    #[error("download failed: {detail}")]
    DownloadFailed { detail: String },

    /// The operation was cancelled via the caller's cancellation flag.
    #[error("operation cancelled")]
    Cancelled,

    /// Any other error reported by the underlying PDF engine (lopdf).
    #[error("PDF engine error: {0}")]
    Lopdf(#[from] lopdf::Error),
}

impl Error {
    /// Stable machine-readable kind string for this error, for the app
    /// layer to map to plain-language messages. One string per variant;
    /// these strings are part of the API and must not change.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Io(_) => "io",
            Error::NotPdf { .. } => "not_pdf",
            Error::Unparseable { .. } => "unparseable",
            Error::EncryptedNoPassword { .. } => "encrypted_no_password",
            Error::NotProtected { .. } => "not_protected",
            Error::EngineUnavailable { .. } => "engine_unavailable",
            Error::DownloadFailed { .. } => "download_failed",
            Error::WrongPassword { .. } => "wrong_password",
            Error::EmptyDocument { .. } => "empty_document",
            Error::Cancelled => "cancelled",
            Error::Lopdf(_) => "lopdf",
        }
    }
}
