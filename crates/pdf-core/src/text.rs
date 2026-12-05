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

//! Text extraction (T-CFP-12, M9) — plain text out of a PDF.
//!
//! Text is read from the page's text layer with PDFium, page by
//! page, in document order, and written as one UTF-8 `.txt` file.
//! The output contains the text and nothing else: no formatting, no
//! images, no binary data. Ligatures and special characters are
//! carried over as the characters they represent. Text is extracted
//! exactly as stored; the tool does not re-type, summarise, or alter
//! the words, and it never invents text for pages that have none
//! (a scanned page contributes nothing — OCR is the separate
//! T-OCR-01 tool).
//!
//! Page separators and the reading-order rule for multi-column
//! layouts are UNDETERMINED in the spec (convert-from-pdf.md §16
//! item 15). Team decisions, recorded in CHANGELOG.md: pages are
//! separated by one blank line (`\n\n`); text comes in PDFium's
//! document order, which for ordinary single-column pages is the
//! reading order. No OCR follow-up is offered here.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::document::open_and_validate;
use crate::error::Error;
use crate::pages::PageSelection;

/// Outcome of a successful PDF-to-text run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfToTextOutcome {
    /// Pages that contributed text, in page order.
    pub pages_with_text: Vec<u32>,
    /// Pages with no extractable text (scanned / blank pages), in
    /// page order. The result panel reports these by number.
    pub pages_without_text: Vec<u32>,
}

/// Extract the text of one PDF into a plain-text file (T-CFP-12).
///
/// The text of every selected page is written in document order,
/// pages separated by one blank line. A document with no text on any
/// page still produces its (empty) text file, and the outcome
/// reports every page as textless — never a silent success
/// (convert-from-pdf.md §T-CFP-12 edge cases). A cancelled run
/// writes nothing: the text is assembled in memory and written once
/// at the end.
pub fn pdf_to_text(
    input: &Path,
    selection: &PageSelection,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<PdfToTextOutcome, Error> {
    let info = open_and_validate(input)?;
    let pages = selection.resolve(info.page_count as u32, input)?;
    if pages.is_empty() {
        return Err(Error::Unparseable {
            path: input.to_path_buf(),
            detail: "no pages selected".to_string(),
        });
    }
    let total = pages.len();
    let mut texts: Vec<String> = Vec::with_capacity(total);
    let mut pages_with_text = Vec::new();
    let mut pages_without_text = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let text = crate::render::page_text(input, page - 1)
            .map_err(|e| crate::export::map_render_error(input, e))?;
        // PDFium's bounded text can carry trailing whitespace and
        // line breaks; a page counts as textless only when nothing
        // but whitespace remains.
        if text.trim().is_empty() {
            pages_without_text.push(*page);
            texts.push(String::new());
        } else {
            pages_with_text.push(*page);
            texts.push(text.trim_end().to_string());
        }
        progress(index + 1, total);
    }
    let mut out = String::new();
    for (index, text) in texts.iter().enumerate() {
        if index > 0 {
            out.push_str("\n\n");
        }
        out.push_str(text);
    }
    std::fs::write(output, out.as_bytes()).map_err(Error::Io)?;
    Ok(PdfToTextOutcome {
        pages_with_text,
        pages_without_text,
    })
}