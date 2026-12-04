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

//! Typed errors for `pdf-core`.
//!
//! Every layer returns typed errors. A damaged input file, a missing
//! engine, a failed download, or a wrong password is an error value
//! that becomes a user-visible message — never a panic and never a
//! silent failure (spec/architecture-spec.md §2.6 rule 5).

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
