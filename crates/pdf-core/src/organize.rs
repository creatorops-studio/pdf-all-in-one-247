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

//! Organize Pages — the working-list run (T-ORG-03/04/05/06/07/08, M9).
//!
//! The UI owns the working page list: reorder, delete, duplicate,
//! rotate, extract, insert blank page, reverse — with undo until the
//! run starts (organize-manage.md §T-ORG-03 rules 1–10, §T-ORG-04
//! rules 1–7). This module owns the run: given the final list, build
//! the output PDF from it. Every operation in the spec reduces to a
//! list of entries:
//!
//! - reorder / reverse: entries in the new order;
//! - delete: the page is absent from the list (deleting every page is
//!   an error here, as the UI disables the run — rule 10);
//! - duplicate: the same page appears twice (each occurrence is a
//!   separate copy, rule T-ORG-04 3);
//! - rotate: an entry carries extra quarter-turns, applied to the
//!   page's stored `/Rotate` at run time (T-ORG-03 rule 5, T-ORG-09
//!   manual rules 1–4);
//! - extract: entries go to a separate output file instead of the
//!   main one (T-ORG-03 rule 6, T-ORG-05);
//! - blank page: an entry with an explicit page size (T-ORG-07).
//!
//! Assembly reuses the merge machinery (`pages::append_part` /
//! `finish_merged`): each page is materialised with its inherited
//! attributes, renumbered into one new document, and keeps its
//! original size, orientation, and content. Rotation is lossless
//! (`/Rotate` only — page content is never re-encoded). A page whose
//! stored `/Rotate` is not a multiple of 90° is left unchanged when
//! an extra rotation is asked for it (the same U-04 policy as
//! `rotate_pdf`: the tool never invents a quarter-turn result).
//!
//! Validation is fail-fast, before anything is written: a bad file
//! index, a page past the end of its file, an empty main list, or a
//! non-positive blank size fails the whole run and no output file is
//! created. A failed or cancelled run deletes any output it already
//! wrote, so no partial output is ever left behind (organize-manage.md
//! §0.3 rule 7).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use lopdf::{Document, Object, ObjectId};

use crate::document::{load_validated_document, open_and_validate, page_size_pt};
use crate::error::Error;
use crate::pages::{append_part, finish_merged, insert_blank_page};

/// One entry of the final working page list.
#[derive(Debug, Clone, PartialEq)]
pub enum OrganizeEntry {
    /// A page of an input file, with extra quarter-turns to add to its
    /// stored `/Rotate` (0 = unchanged; 1 = 90° clockwise; negative
    /// values turn counter-clockwise; normalised mod 4).
    Page {
        /// Index into the `inputs` slice of [`organize_pages`].
        file: usize,
        /// 1-based page number within that file.
        page: u32,
        /// Extra quarter-turns clockwise to add.
        extra_quarter_turns: i16,
    },
    /// A blank page of an explicit size in points (T-ORG-07). The
    /// page has no `/Contents` and an explicit `/Rotate 0`.
    Blank {
        width_pt: f32,
        height_pt: f32,
    },
}

impl OrganizeEntry {
    /// A page entry with no extra rotation.
    pub fn page(file: usize, page: u32) -> Self {
        OrganizeEntry::Page {
            file,
            page,
            extra_quarter_turns: 0,
        }
    }

    /// A page entry with extra quarter-turns clockwise.
    pub fn rotated_page(file: usize, page: u32, extra_quarter_turns: i16) -> Self {
        OrganizeEntry::Page {
            file,
            page,
            extra_quarter_turns,
        }
    }

    /// A blank page the size of `page` of `input` (T-ORG-07 vector 1:
    /// the blank page has the same size as the page it follows).
    pub fn blank_like(input: &Path, page: u32) -> std::result::Result<Self, Error> {
        let (width_pt, height_pt) = page_size_pt(input, page)?;
        Ok(OrganizeEntry::Blank {
            width_pt,
            height_pt,
        })
    }
}

/// One extract output of an organize run (T-ORG-03 rule 6, T-ORG-05):
/// entries that go to a separate file instead of the main output.
#[derive(Debug, Clone, PartialEq)]
pub struct OrganizeExtract {
    /// Entries of the extract, in output order.
    pub entries: Vec<OrganizeEntry>,
    /// Where the extract file is written.
    pub output: PathBuf,
    /// Deduplicate entries by (file, page), keeping the first
    /// occurrence (T-ORG-05 vector 3: a selection naming the same
    /// page twice yields it once; the UI enforces this, and the
    /// engine applies it when the flag is set).
    pub dedupe: bool,
}

impl OrganizeExtract {
    /// An extract with no deduplication.
    pub fn new(entries: Vec<OrganizeEntry>, output: impl Into<PathBuf>) -> Self {
        OrganizeExtract {
            entries,
            output: output.into(),
            dedupe: false,
        }
    }
}

/// The final working list of an organize run.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OrganizePlan {
    /// Entries of the main output, in final order.
    pub main: Vec<OrganizeEntry>,
    /// Extract outputs (each a separate file).
    pub extracts: Vec<OrganizeExtract>,
}

impl OrganizePlan {
    /// The identity plan for `inputs`: every page of every input, in
    /// file order, unchanged. The runner uses this when the UI has not
    /// supplied a plan (no operations applied yet).
    pub fn identity(inputs: &[&Path]) -> std::result::Result<Self, Error> {
        let mut main = Vec::new();
        for (index, input) in inputs.iter().enumerate() {
            let info = open_and_validate(input)?;
            for page in 1..=info.page_count as u32 {
                main.push(OrganizeEntry::page(index, page));
            }
        }
        Ok(OrganizePlan {
            main,
            extracts: Vec::new(),
        })
    }
}

/// Outcome of a successful organize run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizeOutcome {
    /// Number of pages in the main output.
    pub page_count: usize,
    /// Number of pages in each extract output, in plan order.
    pub extract_page_counts: Vec<usize>,
}

/// Build the main output (and any extracts) of an organize run
/// (T-ORG-03/04/05/06/07/08).
///
/// - Every input is validated first and every entry checked against
///   its file's page count, fail-fast, before anything is written.
///   An empty main list is an error (the run action is disabled in
///   the UI when every page is deleted — T-ORG-03 rule 10).
/// - `progress(done, total)` is called after each entry is appended,
///   with `total` counting the main entries plus all extract entries.
/// - `cancel` is checked before each entry. A cancelled run, or any
///   error after assembly starts, deletes every output file the run
///   already wrote and returns without a partial result.
pub fn organize_pages(
    inputs: &[&Path],
    plan: &OrganizePlan,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<OrganizeOutcome, Error> {
    let total = plan.main.len()
        + plan
            .extracts
            .iter()
            .map(|e| e.entries.len())
            .sum::<usize>();
    // Fail fast: validate every input and every entry before writing.
    let _ = validate_plan(inputs, plan, output)?;
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut written: Vec<PathBuf> = Vec::new();
    let mut done = 0usize;
    let build = |entries: &[OrganizeEntry],
                     out: &Path,
                     done: &mut usize,
                     progress: &mut dyn FnMut(usize, usize),
                     cancel: &AtomicBool|
     -> std::result::Result<usize, Error> {
        let count = build_one(inputs, entries, out, *done, total, progress, cancel)?;
        *done += entries.len();
        Ok(count)
    };
    let result = (|| {
        let main_count = build(&plan.main, output, &mut done, progress, cancel)?;
        written.push(output.to_path_buf());
        let mut extract_counts = Vec::with_capacity(plan.extracts.len());
        for extract in &plan.extracts {
            let entries = if extract.dedupe {
                dedupe_entries(&extract.entries)
            } else {
                extract.entries.clone()
            };
            let count = build(&entries, &extract.output, &mut done, progress, cancel)?;
            written.push(extract.output.clone());
            extract_counts.push(count);
        }
        Ok(OrganizeOutcome {
            page_count: main_count,
            extract_page_counts: extract_counts,
        })
    })();
    match result {
        Ok(outcome) => Ok(outcome),
        Err(e) => {
            for path in &written {
                let _ = std::fs::remove_file(path);
            }
            Err(e)
        }
    }
}

/// Validate every input and every entry of the plan, before anything
/// is written. Returns the page count of each input, in order.
fn validate_plan(
    inputs: &[&Path],
    plan: &OrganizePlan,
    output: &Path,
) -> std::result::Result<Vec<u32>, Error> {
    let unparseable = |detail: String| Error::Unparseable {
        path: output.to_path_buf(),
        detail,
    };
    if plan.main.is_empty() {
        return Err(unparseable(
            "no pages left in the working list: deleting every page disables the run".to_string(),
        ));
    }
    let mut page_counts = Vec::with_capacity(inputs.len());
    for input in inputs {
        let info = open_and_validate(input)?;
        page_counts.push(info.page_count as u32);
    }
    let check = |entries: &[OrganizeEntry]| -> std::result::Result<(), Error> {
        for entry in entries {
            match entry {
                OrganizeEntry::Page {
                    file,
                    page,
                    extra_quarter_turns: _,
                } => {
                    let Some(count) = page_counts.get(*file) else {
                        return Err(unparseable(format!(
                            "page entry names input file {file}, but only {} input(s) were given",
                            inputs.len()
                        )));
                    };
                    if *page == 0 || *page > *count {
                        return Err(unparseable(format!(
                            "page {page} is beyond the end of input file {} ({count} pages)",
                            file + 1
                        )));
                    }
                }
                OrganizeEntry::Blank {
                    width_pt,
                    height_pt,
                } => {
                    if !width_pt.is_finite()
                        || !height_pt.is_finite()
                        || *width_pt <= 0.0
                        || *height_pt <= 0.0
                    {
                        return Err(unparseable(format!(
                            "blank page size must be positive, got {width_pt} x {height_pt} pt"
                        )));
                    }
                }
            }
        }
        Ok(())
    };
    check(&plan.main)?;
    for extract in &plan.extracts {
        if extract.entries.is_empty() {
            return Err(unparseable(
                "an extract names no pages".to_string(),
            ));
        }
        check(&extract.entries)?;
    }
    Ok(page_counts)
}

/// Deduplicate entries by (file, page), keeping the first occurrence
/// in listed order (T-ORG-05 vector 3). Blank entries are always
/// kept: each blank page is a distinct page.
fn dedupe_entries(entries: &[OrganizeEntry]) -> Vec<OrganizeEntry> {
    let mut seen: Vec<(usize, u32)> = Vec::new();
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            OrganizeEntry::Page { file, page, .. } => {
                if seen.contains(&(*file, *page)) {
                    continue;
                }
                seen.push((*file, *page));
                out.push(entry.clone());
            }
            OrganizeEntry::Blank { .. } => out.push(entry.clone()),
        }
    }
    out
}

/// Build one output file from an entry list, in listed order.
fn build_one(
    inputs: &[&Path],
    entries: &[OrganizeEntry],
    output: &Path,
    done_before: usize,
    total: usize,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<usize, Error> {
    let mut merged = Document::with_version("1.7");
    let mut max_id: u32 = 1;
    let mut all_pages: Vec<ObjectId> = Vec::new();
    let mut first_catalog: Option<(ObjectId, Object)> = None;
    for (index, entry) in entries.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        match entry {
            OrganizeEntry::Page {
                file,
                page,
                extra_quarter_turns,
            } => {
                let input = inputs[*file];
                let mut doc = load_validated_document(input)?;
                append_part(
                    &mut merged,
                    &mut doc,
                    input,
                    &[*page],
                    &mut max_id,
                    &mut all_pages,
                    &mut first_catalog,
                )?;
                if *extra_quarter_turns != 0 {
                    let pid = *all_pages.last().expect("appended page");
                    apply_extra_rotation(&mut merged, pid, *extra_quarter_turns);
                }
            }
            OrganizeEntry::Blank {
                width_pt,
                height_pt,
            } => {
                let media = Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Real(*width_pt),
                    Object::Real(*height_pt),
                ]);
                insert_blank_page(&mut merged, &mut all_pages, &mut max_id, media)?;
            }
        }
        progress(done_before + index + 1, total);
    }
    finish_merged(&mut merged, &all_pages, first_catalog, output)?;
    let count = all_pages.len();
    merged.save(output).map_err(Error::Io)?;
    Ok(count)
}

/// Add extra quarter-turns to an appended page's stored `/Rotate`
/// (T-ORG-03 rule 5): new = (stored + 90 * turns) mod 360. A page
/// whose stored `/Rotate` is not a multiple of 90° is left unchanged
/// (U-04 policy, same as `rotate_pdf`).
fn apply_extra_rotation(merged: &mut Document, page_id: ObjectId, extra_quarter_turns: i16) {
    let stored = crate::document::page_stored_rotation(merged, page_id).rem_euclid(360);
    if stored % 90 != 0 {
        return;
    }
    let new = (stored + 90 * extra_quarter_turns as i64).rem_euclid(360);
    let _ = crate::document::set_page_rotation(merged, page_id, new);
}