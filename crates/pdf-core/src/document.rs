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

//! Document model — open, parse, and represent a PDF document.
//!
//! Opening a file is never just "lopdf loaded it": lopdf recovers what it
//! can and returns `Ok` with a gutted document when it cannot (spike B
//! §3, §6.4). So every load goes through post-load validation
//! (architecture-spec §9.2 as amended by spike B): the catalog must be
//! present, the page count must be >= 1, and every page must have a
//! readable page dictionary, an inherited `/MediaBox`, and — when it
//! declares `/Contents` — a readable content stream. A truncated file
//! that lopdf "recovers" as page shells with no content is rejected with
//! a typed error, never passed on as a valid document.
//!
//! Encryption (spike B mandatory rule 2): a plain lopdf load of an
//! encrypted file succeeds but loads zero objects. `open_and_validate`
//! therefore checks `is_encrypted()` right after loading and reports
//! `Error::EncryptedNoPassword` when no password was supplied, instead
//! of returning an empty document. There is no password path yet —
//! `open_and_validate` takes no password; the Unlock/Protect tools
//! (T-SEC-01/02) will add a `load_with_password` path later.

use std::collections::HashSet;
use std::path::Path;

use lopdf::{Document, Object, ObjectId};

use crate::error::Error;

/// Summary of a validated PDF document.
///
/// `encrypted` is always `false` for documents opened by
/// `open_and_validate` (encrypted files are rejected before this point);
/// the field exists so a future password path can report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentInfo {
    /// Number of pages (>= 1; a zero-page file is an error).
    pub page_count: usize,
    /// Whether the document is encrypted.
    pub encrypted: bool,
}

/// Open a PDF file (no password) and validate it.
///
/// Checks, in order:
/// 1. The file can be opened and read — otherwise `Error::Io`.
/// 2. The first bytes are the `%PDF-` magic header — otherwise
///    `Error::NotPdf` (this covers empty files and plain-text files).
/// 3. lopdf can load it — load failures are mapped (`InvalidPassword`
///    without a password supplied means the file is encrypted, see
///    below; other parse failures become `Error::Unparseable`).
/// 4. The document is not encrypted — encrypted files are rejected with
///    `Error::EncryptedNoPassword` (spike B mandatory rule 2).
/// 5. Post-load validation (arch §9.2): catalog present and page count
///    >= 1, else `Error::EmptyDocument`; every page must have a readable
///    page dictionary, an inherited `/MediaBox`, and readable content
///    when it declares `/Contents`, else `Error::Unparseable`.
///
/// Never panics on hostile input: every lopdf failure is mapped to a
/// typed `Error`.
pub fn open_and_validate(path: &Path) -> std::result::Result<DocumentInfo, Error> {
    let doc = load_validated_document(path)?;
    Ok(DocumentInfo {
        page_count: doc.get_pages().len(),
        encrypted: doc.is_encrypted(),
    })
}

/// Load and validate a document, returning the live `lopdf::Document`.
///
/// Same checks as `open_and_validate`, for operations (e.g. merge) that
/// need the parsed document after validation. Internal to `pdf-core`.
pub(crate) fn load_validated_document(path: &Path) -> std::result::Result<Document, Error> {
    check_pdf_magic(path)?;
    let doc = Document::load(path).map_err(|e| map_load_error(path, e))?;
    if doc.is_encrypted() {
        return Err(Error::EncryptedNoPassword {
            path: path.to_path_buf(),
        });
    }
    validate_document(&doc, path)?;
    Ok(doc)
}

/// Reject anything that does not start with the `%PDF-` magic header.
///
/// A file shorter than 5 bytes (including an empty file) has no magic
/// header and is `NotPdf`. The file is only opened for reading here;
/// lopdf re-opens it for the real load.
///
/// `pub(crate)`: the security tools (M9e) need the same check before
/// they decide whether a file is protected.
pub(crate) fn check_pdf_magic(path: &Path) -> std::result::Result<(), Error> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(Error::Io)?;
    let mut header = [0u8; 5];
    match file.read_exact(&mut header) {
        Ok(()) => {}
        // Too short to hold a header (empty file, 1–4 bytes).
        Err(_) => {
            return Err(Error::NotPdf {
                path: path.to_path_buf(),
            });
        }
    }
    if &header != b"%PDF-" {
        return Err(Error::NotPdf {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

/// Map a lopdf load failure onto the typed `pdf-core` error.
fn map_load_error(path: &Path, err: lopdf::Error) -> Error {
    match err {
        // No password was supplied on this path, so a password failure
        // means "encrypted, password required" rather than "wrong
        // password" (that variant is for the future password path).
        lopdf::Error::InvalidPassword => Error::EncryptedNoPassword {
            path: path.to_path_buf(),
        },
        lopdf::Error::IO(io_err) => Error::Io(io_err),
        lopdf::Error::Parse(lopdf::ParseError::InvalidFileHeader) => Error::NotPdf {
            path: path.to_path_buf(),
        },
        lopdf::Error::Parse(other) => Error::Unparseable {
            path: path.to_path_buf(),
            detail: format!("parse error: {other}"),
        },
        other => Error::Lopdf(other),
    }
}

/// Post-load validation (arch §9.2): catalog present, >= 1 page, and
/// every page structurally sound. See `validate_page` for the per-page
/// checks.
///
/// `pub(crate)`: the security tools (M9e) load encrypted documents
/// themselves (plain load + `decrypt`) and run the same validation
/// after the password opens the file.
pub(crate) fn validate_document(doc: &Document, path: &Path) -> std::result::Result<(), Error> {
    // A deeply-nested catalog fails to parse and is dropped by lopdf,
    // which then loads Ok with no catalog (spike B hostile inputs).
    // That is an empty document, not a usable one.
    if doc.catalog().is_err() {
        return Err(Error::EmptyDocument {
            path: path.to_path_buf(),
        });
    }
    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err(Error::EmptyDocument {
            path: path.to_path_buf(),
        });
    }
    for (number, page_id) in &pages {
        validate_page(doc, path, *number, *page_id)?;
    }
    Ok(())
}

/// Validate one page of an already-loaded document.
///
/// A page is sound when:
/// - its page dictionary can be read (a truncated file leaves page
///   numbers in the `/Kids` list whose dictionaries are gone — lopdf
///   still lists them, so the dictionary lookup is the check that
///   catches them);
/// - a `/MediaBox` resolves for it (own or inherited from the page
///   tree — every renderable page must have one);
/// - when it declares `/Contents`, the content stream actually reads
///   back non-empty (a truncated file leaves dangling content
///   references that read back as nothing).
///
/// A page with no `/Contents` entry at all is a legitimately blank page
/// and passes: the absence of content is only damage when content was
/// declared and cannot be read.
fn validate_page(
    doc: &Document,
    path: &Path,
    number: u32,
    page_id: ObjectId,
) -> std::result::Result<(), Error> {
    let unparseable = |detail: String| Error::Unparseable {
        path: path.to_path_buf(),
        detail,
    };
    let dict = match doc.get_dictionary(page_id) {
        Ok(dict) => dict,
        Err(_) => {
            return Err(unparseable(format!(
                "page {number} has no readable page dictionary (file may be truncated)"
            )));
        }
    };
    if inherited_attr(doc, page_id, b"MediaBox").is_none() {
        return Err(unparseable(format!(
            "page {number} has no MediaBox (file may be truncated)"
        )));
    }
    let declares_contents = dict.get(b"Contents").is_ok();
    if declares_contents && doc.get_page_content(page_id).is_empty() {
        return Err(unparseable(format!(
            "page {number} declares content but no content stream could be read (file may be truncated)"
        )));
    }
    Ok(())
}

/// Size of one page in points (M9, T-ORG-07): the width and height of
/// the page's inherited `/MediaBox`, `(x1 - x0, y1 - y0)`. The page
/// number is 1-based. Fails when the file cannot be validated or the
/// page does not exist.
pub fn page_size_pt(path: &Path, page: u32) -> std::result::Result<(f32, f32), Error> {
    let doc = load_validated_document(path)?;
    let pages = doc.get_pages();
    let Some(page_id) = pages.get(&page) else {
        return Err(Error::Unparseable {
            path: path.to_path_buf(),
            detail: format!(
                "page {page} is beyond the end of the document ({} pages)",
                pages.len()
            ),
        });
    };
    let media = inherited_attr(&doc, *page_id, b"MediaBox").ok_or_else(|| Error::Unparseable {
        path: path.to_path_buf(),
        detail: format!("page {page} has no MediaBox"),
    })?;
    let numbers = match media {
        Object::Array(items) => items,
        other => {
            return Err(Error::Unparseable {
                path: path.to_path_buf(),
                detail: format!("page {page} has a non-array MediaBox: {other:?}"),
            });
        }
    };
    if numbers.len() != 4 {
        return Err(Error::Unparseable {
            path: path.to_path_buf(),
            detail: format!("page {page} has a {}-element MediaBox", numbers.len()),
        });
    }
    let mut values = [0f32; 4];
    for (i, item) in numbers.iter().enumerate() {
        values[i] = match item {
            Object::Integer(n) => *n as f32,
            Object::Real(r) => *r,
            _ => {
                return Err(Error::Unparseable {
                    path: path.to_path_buf(),
                    detail: format!("page {page} has a non-numeric MediaBox entry"),
                });
            }
        };
    }
    Ok((values[2] - values[0], values[3] - values[1]))
}

/// Stored `/Rotate` of one page, resolving the inherited value up the
/// page tree (M8, T-ORG-09). Absent means 0 (the PDF default). The
/// value is returned as stored; callers normalise it (mod 360) as
/// needed.
pub(crate) fn page_stored_rotation(doc: &Document, page_id: ObjectId) -> i64 {
    let Some(raw) = inherited_attr(doc, page_id, b"Rotate") else {
        return 0;
    };
    let Ok((_, obj)) = doc.dereference(&raw) else {
        return 0;
    };
    obj.as_i64().unwrap_or(0)
}

/// Set a page dictionary's own `/Rotate` entry (M8, T-ORG-09).
/// Writing it on the page dictionary overrides any value inherited
/// from the page tree, and touches nothing else: the content stream is
/// never rewritten (spec §1.2 rule 4).
pub(crate) fn set_page_rotation(
    doc: &mut Document,
    page_id: ObjectId,
    rotation: i64,
) -> std::result::Result<(), Error> {
    let dict = doc.get_dictionary_mut(page_id).map_err(Error::Lopdf)?;
    dict.set(b"Rotate", Object::Integer(rotation));
    Ok(())
}

/// Resolve an inheritable page attribute (`/MediaBox`, `/CropBox`,
/// `/Resources`, `/Rotate`) by walking up the page tree via `/Parent`.
///
/// Ported from the spike B merge implementation
/// (`spikes/spike-b-lopdf/src/main.rs`, `inherited_attr`), which proved
/// this walk against the fixtures. Returns the raw (possibly indirect)
/// object value; `None` when the attribute is absent on the whole chain
/// or a cycle / broken reference stops the walk.
fn inherited_attr(doc: &Document, page_id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut current = page_id;
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(current) {
            return None;
        }
        let node = doc.get_dictionary(current).ok()?;
        if let Ok(value) = node.get(key) {
            match doc.dereference(value) {
                Ok((_, Object::Null)) => {}
                Ok(_) => return Some(value.clone()),
                Err(_) => {}
            }
        }
        match node.get(b"Parent") {
            Ok(parent) => match parent.as_reference() {
                Ok(id) => current = id,
                Err(_) => return None,
            },
            Err(_) => return None,
        }
    }
}
