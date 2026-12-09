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

//! Structural page operations: merge, split, reorder, delete, extract,
//! duplicate, reverse, rotate (including the Auto-Rotate decision —
//! spec/architecture-spec.md §2.7), insert blank pages, divide pages,
//! N-up layout, booklet imposition, posterize, overlay, combine to
//! single page.
//!
//! M7 implements Merge only (T-ORG-01, minimal scope). The merge
//! machinery is the spike B implementation
//! (`spikes/spike-b-lopdf/src/main.rs`, `assemble`): renumber each input
//! document's objects, materialise inherited page attributes onto each
//! page dictionary, rebuild one page tree, and keep the first input's
//! catalog. Spike B proved this merge deterministic (byte-identical
//! across runs) and round-tripping cleanly under lopdf and poppler.
//!
//! Rotation is applied losslessly by setting the page `/Rotate` entry —
//! page content is never re-encoded (spec §1.2 rule 4). Merge preserves
//! each page's stored `/Rotate` as-is and never normalises it. The
//! Auto-Rotate mapping rule is binding: the final `/Rotate` value
//! EQUALS the dominant text angle θ (0→0, 90→90, 180→180, 270→270).
//! The (360−θ) mapping is wrong for 90°/270° and must never be used.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use lopdf::{Dictionary, Document, Object, ObjectId};

use crate::document::{load_validated_document, open_and_validate};
use crate::error::Error;

/// Outcome of a successful merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeOutcome {
    /// Number of pages in the merged output (= sum of the inputs').
    pub page_count: usize,
}

/// A page selection within one document (T-ORG-01, organize-manage.md
/// §0.3 rule 4; M8).
///
/// Page numbers are 1-based as shown to the user, and ranges are
/// inclusive at both ends. A selection is expanded in the order its
/// ranges are listed; a page named twice appears twice (the merge keeps
/// the literal selection order — it never deduplicates).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSelection {
    /// Every page of the document, in the document's own order.
    All,
    /// Inclusive ranges, in listed order, e.g. `[(1, 3), (5, 5)]` for
    /// "1-3, 5".
    Ranges(Vec<(u32, u32)>),
}

impl PageSelection {
    /// Parse the shared page-selection notation (organize-manage.md §0.3
    /// rule 4): individual page numbers and inclusive ranges separated
    /// by commas, e.g. `"1-3, 5"`.
    ///
    /// An empty or whitespace-only string means [`PageSelection::All`].
    /// This syntax is a team design decision (the spec fixes the notation
    /// but not the parser's edge behaviour): surrounding whitespace
    /// around items and around the `-` is ignored; an item that is empty,
    /// names page 0, has its start above its end, or is not a number is
    /// an error. Bounds against a real document (a page past the end of
    /// the file) are NOT checked here — that needs the page count and
    /// happens in [`PageSelection::resolve`].
    pub fn parse(s: &str) -> std::result::Result<PageSelection, String> {
        if s.trim().is_empty() {
            return Ok(PageSelection::All);
        }
        let mut ranges = Vec::new();
        for item in s.split(',') {
            let item = item.trim();
            if item.is_empty() {
                return Err(format!("empty item in page selection {s:?}"));
            }
            let (start, end) = match item.split_once('-') {
                Some((a, b)) => {
                    let start = parse_page_number(a.trim(), s)?;
                    let end = parse_page_number(b.trim(), s)?;
                    (start, end)
                }
                None => {
                    let n = parse_page_number(item, s)?;
                    (n, n)
                }
            };
            if start == 0 {
                return Err(format!("page numbers start at 1 in selection {s:?}"));
            }
            if start > end {
                return Err(format!(
                    "range {start}-{end} is reversed in selection {s:?}"
                ));
            }
            ranges.push((start, end));
        }
        Ok(PageSelection::Ranges(ranges))
    }

    /// Expand this selection against a document with `page_count` pages,
    /// validating every bound. Public since M9c: the app runner needs
    /// the resolved page list to name one output file per page
    /// (PDF to Images, T-CFP-01..05).
    ///
    /// - `All` expands to `1..=page_count`.
    /// - An empty `Ranges` list is an error (an empty selection selects
    ///   nothing; organize-manage.md §0.3 rule 4).
    /// - A range naming a page past the end of the document is an error
    ///   naming that page.
    pub fn resolve(
        &self,
        page_count: u32,
        path: &Path,
    ) -> std::result::Result<Vec<u32>, Error> {
        let unparseable = |detail: String| Error::Unparseable {
            path: path.to_path_buf(),
            detail,
        };
        match self {
            PageSelection::All => Ok((1..=page_count).collect()),
            PageSelection::Ranges(ranges) => {
                if ranges.is_empty() {
                    return Err(unparseable(
                        "empty page selection: no pages selected".to_string(),
                    ));
                }
                let mut pages = Vec::new();
                for (start, end) in ranges {
                    if *start == 0 {
                        return Err(unparseable(
                            "page numbers start at 1".to_string(),
                        ));
                    }
                    if start > end {
                        return Err(unparseable(format!(
                            "range {start}-{end} is reversed"
                        )));
                    }
                    if *end > page_count {
                        return Err(unparseable(format!(
                            "page {end} is beyond the end of the document ({page_count} pages)"
                        )));
                    }
                    pages.extend(*start..=*end);
                }
                Ok(pages)
            }
        }
    }

    /// The pages this selection names, as a set (for "is page N
    /// selected?" checks). `All` against an unknown page count cannot be
    /// expressed as a set; callers that need a set resolve first.
    pub(crate) fn contains(&self, page: u32) -> bool {
        match self {
            PageSelection::All => true,
            PageSelection::Ranges(ranges) => ranges
                .iter()
                .any(|(start, end)| page >= *start && page <= *end),
        }
    }
}

/// Parse one page number in [`PageSelection::parse`].
fn parse_page_number(text: &str, whole: &str) -> std::result::Result<u32, String> {
    text.parse::<u32>().map_err(|_| {
        format!("{text:?} is not a page number in selection {whole:?}")
    })
}

/// One input file of a merge (T-ORG-01, M8): the file plus the pages to
/// take from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeInput {
    /// Path of the input PDF.
    pub path: PathBuf,
    /// Pages to take from it ([`PageSelection::All`] = the whole file).
    pub pages: PageSelection,
    /// Extra quarter-turns clockwise applied to every page taken
    /// from this file (M18: rotate one file inside the merge
    /// screen). 0 = no extra turn; values are taken mod 4.
    pub rotation: u8,
}

impl MergeInput {
    /// An input that takes every page of `path`.
    pub fn all(path: impl Into<PathBuf>) -> Self {
        MergeInput {
            path: path.into(),
            pages: PageSelection::All,
            rotation: 0,
        }
    }

    /// An input that takes `pages` of `path`, rotating each taken
    /// page by `rotation` extra quarter-turns clockwise (M18).
    pub fn with_rotation(
        path: impl Into<PathBuf>,
        pages: PageSelection,
        rotation: u8,
    ) -> Self {
        MergeInput {
            path: path.into(),
            pages,
            rotation: rotation % 4,
        }
    }
}

/// Options for [`merge_pdfs_with_options`] (T-ORG-01, M8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MergeOptions {
    /// Insert one blank page between consecutive input files (never
    /// after the last file). The blank page takes the MediaBox of the
    /// last page of the file standing before it (team design decision;
    /// the spec does not define the separator's size).
    pub blank_separator: bool,
}

/// Merge two or more PDF files into one, in list order (T-ORG-01, M7
/// minimal scope).
///
/// - Every input is validated first with `open_and_validate`, fail-fast,
///   before anything is written: a missing, non-PDF, encrypted,
///   truncated, or zero-page input fails the whole run with the error
///   naming the offending file, and no output file is created.
/// - All pages of all inputs are concatenated in list order (within a
///   file, in the file's own page order). The same file may appear more
///   than once; each occurrence is a separate copy. Each page keeps its
///   original size, orientation, and stored `/Rotate`.
/// - `progress(done, total)` is called after each input file is
///   appended, with `done` counting appended files (1-based) and `total`
///   the number of inputs.
/// - `cancel` is checked BEFORE each input file. If it is set, the run
///   returns `Err(Error::Cancelled)` immediately and writes nothing:
///   the caller (job runner) deletes any partial output file, per
///   organize-manage.md §0.3 rule 7 (a failed run leaves no partial
///   output behind). The same applies to any other error after assembly
///   starts — `merge_pdfs` itself never deletes files, so the caller
///   owns cleanup of a partially-written output.
/// - The output is written to `output` with lopdf (deterministic bytes;
///   see the golden test in `tests/merge_m7.rs`).
///
/// This is the M7 minimal merge kept as a wrapper so the M7 golden hash
/// does not move; the full M8 merge is [`merge_pdfs_with_options`].
pub fn merge_pdfs(
    inputs: &[&Path],
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<MergeOutcome, Error> {
    let owned: Vec<MergeInput> = inputs.iter().map(|p| MergeInput::all(*p)).collect();
    merge_pdfs_with_options(&owned, &MergeOptions::default(), output, progress, cancel)
}

/// Merge PDF files with per-file page selections and options (T-ORG-01,
/// M8).
///
/// Same fail-fast validation, ordering, progress, and cancellation
/// contract as [`merge_pdfs`], plus:
/// - Each input contributes only the pages its [`PageSelection`] names,
///   in the selection's order. A selection naming a page past the end of
///   its file, or an empty selection, fails the whole run before
///   anything is written, with the error naming the offending file.
/// - `options.blank_separator` inserts one blank page between
///   consecutive input files (never after the last file). The blank page
///   has no `/Contents` (a legitimately blank page per `document.rs`
///   `validate_page`) and takes the MediaBox of the last appended page
///   of the file standing before it.
/// - With default options and `All` selections this produces
///   byte-identical output to [`merge_pdfs`] (the M7 golden hash pins
///   it).
///
/// Bookmarks and document metadata are NOT carried over: the spec
/// leaves the output's title/author undetermined (U-01) and
/// bookmark/link/annotation survival undetermined (U-17), so — as in
/// M7 — the output has no Info dictionary and no outlines; the catalog
/// is the first input's, with `Outlines` removed.
pub fn merge_pdfs_with_options(
    inputs: &[MergeInput],
    options: &MergeOptions,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<MergeOutcome, Error> {
    // Fail fast: validate every input and resolve every selection
    // before writing anything.
    let mut resolved: Vec<Vec<u32>> = Vec::with_capacity(inputs.len());
    for input in inputs {
        let info = open_and_validate(&input.path)?;
        resolved.push(input.pages.resolve(info.page_count as u32, &input.path)?);
    }
    if inputs.is_empty() {
        // No input file exists to blame; the would-be output names the
        // empty result. The app layer never calls merge with zero inputs
        // (T-ORG-01 requires at least two files).
        return Err(Error::EmptyDocument {
            path: output.to_path_buf(),
        });
    }
    let total = inputs.len();

    let mut merged = Document::with_version("1.7");
    let mut max_id: u32 = 1;
    let mut all_pages: Vec<ObjectId> = Vec::new();
    let mut first_catalog: Option<(ObjectId, Object)> = None;

    for (index, input) in inputs.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let appended_before = all_pages.len();
        let mut doc = load_validated_document(&input.path)?;
        append_part(
            &mut merged,
            &mut doc,
            &input.path,
            &resolved[index],
            &mut max_id,
            &mut all_pages,
            &mut first_catalog,
        )?;
        // M18: rotate this file's pages inside the merge. The pages
        // were materialised by `append_part`, so each carries its own
        // `/Rotate` (default 0); a stored value that is not a multiple
        // of 90° is left unchanged (U-04 policy, same as `rotate_pdf`
        // and the Organize editor's extra turns).
        let turns = input.rotation % 4;
        if turns != 0 {
            for page_id in &all_pages[appended_before..] {
                apply_extra_rotation(&mut merged, *page_id, turns as i16);
            }
        }
        if options.blank_separator && index + 1 < total {
            insert_blank_separator(&mut merged, &mut all_pages, &mut max_id)?;
        }
        progress(index + 1, total);
    }

    finish_merged(&mut merged, &all_pages, first_catalog, output)?;
    let page_count = all_pages.len();
    // lopdf's `save` reports failures as plain I/O errors.
    merged.save(output).map_err(Error::Io)?;
    Ok(MergeOutcome { page_count })
}

/// Insert one blank separator page after the pages appended so far
/// (M8, T-ORG-01): a page dictionary with no `/Contents`, the MediaBox
/// of the last appended page, and an explicit `/Rotate 0`.
///
/// `max_id` is the merge's renumber counter: `add_object` consumes
/// `merged.max_id + 1`, so the counter is moved past the new blank page
/// to keep the next input's renumbering collision-free.
fn insert_blank_separator(
    merged: &mut Document,
    all_pages: &mut Vec<ObjectId>,
    max_id: &mut u32,
) -> std::result::Result<(), Error> {
    let Some(last_id) = all_pages.last().copied() else {
        return Err(Error::EmptyDocument {
            path: PathBuf::from("<merge in progress>"),
        });
    };
    // The last appended page was materialised by `append_part`, so its
    // MediaBox is on its own dictionary. Fall back to US Letter only if
    // that lookup somehow fails (it cannot for a validated input).
    let media = merged
        .get_dictionary(last_id)
        .and_then(|d| d.get(b"MediaBox"))
        .ok()
        .cloned()
        .unwrap_or_else(|| {
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(612),
                Object::Integer(792),
            ])
        });
    insert_blank_page(merged, all_pages, max_id, media)
}

/// Add extra quarter-turns to an appended page's stored `/Rotate`
/// (M18, T-ORG-01 per-file rotation in the merge screen; same rule
/// as the Organize editor's extra turns in `organize.rs`): new =
/// (stored + 90 * turns) mod 360. A page whose stored `/Rotate` is
/// not a multiple of 90° is left unchanged (U-04 policy, same as
/// `rotate_pdf`).
fn apply_extra_rotation(merged: &mut Document, page_id: ObjectId, extra_quarter_turns: i16) {
    let stored = crate::document::page_stored_rotation(merged, page_id).rem_euclid(360);
    if stored % 90 != 0 {
        return;
    }
    let new = (stored + 90 * extra_quarter_turns as i64).rem_euclid(360);
    let _ = crate::document::set_page_rotation(merged, page_id, new);
}

/// Insert one blank page with an explicit MediaBox (M9, T-ORG-07):
/// a page dictionary with no `/Contents` (a legitimately blank page
/// per `document.rs` `validate_page`) and an explicit `/Rotate 0`.
/// `media` is the page's `/MediaBox` value (usually `[0 0 w h]`).
pub(crate) fn insert_blank_page(
    merged: &mut Document,
    all_pages: &mut Vec<ObjectId>,
    max_id: &mut u32,
    media: Object,
) -> std::result::Result<(), Error> {
    // `add_object` allocates `merged.max_id + 1`; sync the field with
    // the objects actually present first (spike B lesson, same as in
    // `finish_merged`).
    merged.max_id = merged.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let blank_id = merged.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Page".to_vec()));
        d.set(b"MediaBox", media);
        d.set(b"Rotate", Object::Integer(0));
        d
    }));
    *max_id = merged.max_id + 1;
    all_pages.push(blank_id);
    Ok(())
}

/// How to cut one PDF into pieces (T-ORG-02, M8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitMode {
    /// One output file per range, in listed order. Ranges must not
    /// overlap (organize-manage.md §T-ORG-02 behavior 4).
    Ranges(Vec<(u32, u32)>),
    /// One output file holding every range's pages, concatenated in
    /// listed order (M17: the Split panel's "merge all ranges into
    /// one file" toggle). Same validation as [`SplitMode::Ranges`].
    RangesMerged(Vec<(u32, u32)>),
    /// Consecutive chunks of N pages; the last chunk holds the
    /// remainder. N must be >= 1.
    FixedCount(usize),
    /// One output file per page.
    EveryPage,
    /// Greedy chunks by output file size: pages are packed in input
    /// order, and a chunk is closed before adding a page that would
    /// push it over `max_bytes`. A single page larger than the limit
    /// still forms its own chunk — a page cannot be split further
    /// (M17). The limit must be >= 1.
    MaxSizeBytes(u64),
}

/// Plan a split (T-ORG-02, M8): the list of pages (1-based, in output
/// order) for each output file, without writing anything.
///
/// Validation (all fail-fast, before any output is written):
/// - range mode: at least one range; every range has start >= 1,
///   start <= end, end <= page count; no two ranges overlap — an
///   overlap names both ranges in the error detail;
/// - fixed-count mode: N = 0 is an error.
/// - every-page mode always succeeds for a valid (non-empty) document.
/// - max-size mode (M17): the limit must be >= 1. Each page's size
///   is measured by writing it alone to a temporary file, then pages
///   are packed greedily in order. A chunk's measured size is the
///   sum of its pages' single-page sizes: a merged chunk shares one
///   catalog and page tree instead of one per page, so its real file
///   is no larger than that sum (each single-page probe carries its
///   own catalog, page tree and trailer overhead, which the merge
///   pays only once). A single page over the limit still forms its
///   own chunk. The temporary probe files are deleted before this
///   returns, whether planning succeeds or fails.
///
/// A page the plan never names appears in no output file (behavior 6:
/// the tool does not warn about unselected pages — the M17 panel
/// adds that warning in the UI instead).
pub fn split_plan(input: &Path, mode: &SplitMode) -> std::result::Result<Vec<Vec<u32>>, Error> {
    let info = open_and_validate(input)?;
    let page_count = info.page_count as u32;
    let unparseable = |detail: String| Error::Unparseable {
        path: input.to_path_buf(),
        detail,
    };
    match mode {
        SplitMode::Ranges(ranges) | SplitMode::RangesMerged(ranges) => {
            if ranges.is_empty() {
                return Err(unparseable(
                    "no ranges defined: a split needs at least one range".to_string(),
                ));
            }
            // page -> index of the range that first claimed it.
            let mut claimed: std::collections::HashMap<u32, usize> =
                std::collections::HashMap::new();
            let mut plan: Vec<Vec<u32>> = Vec::with_capacity(ranges.len());
            for (index, (start, end)) in ranges.iter().enumerate() {
                if *start == 0 {
                    return Err(unparseable("page numbers start at 1".to_string()));
                }
                if start > end {
                    return Err(unparseable(format!(
                        "range {start}-{end} is reversed"
                    )));
                }
                if *end > page_count {
                    return Err(unparseable(format!(
                        "page {end} is beyond the end of the document ({page_count} pages)"
                    )));
                }
                let pages: Vec<u32> = (*start..=*end).collect();
                for page in &pages {
                    if let Some(other) = claimed.get(page) {
                        let (os, oe) = ranges[*other];
                        return Err(unparseable(format!(
                            "ranges {os}-{oe} and {start}-{end} overlap on page {page}"
                        )));
                    }
                }
                for page in &pages {
                    claimed.insert(*page, index);
                }
                plan.push(pages);
            }
            if matches!(mode, SplitMode::RangesMerged(_)) {
                Ok(vec![plan.into_iter().flatten().collect()])
            } else {
            Ok(plan)
        }
        }
        SplitMode::FixedCount(n) => {
            if *n == 0 {
                return Err(unparseable("pages per file must be at least 1".to_string()));
            }
            let n = (*n).min(page_count as usize);
            let mut plan = Vec::new();
            let mut start: u32 = 1;
            while start <= page_count {
                let end = (start + n as u32 - 1).min(page_count);
                plan.push((start..=end).collect());
                start = end + 1;
            }
            Ok(plan)
        }
        SplitMode::EveryPage => Ok((1..=page_count).map(|p| vec![p]).collect()),
        SplitMode::MaxSizeBytes(max_bytes) => {
            if *max_bytes == 0 {
                return Err(unparseable(
                    "maximum file size must be at least 1 byte".to_string(),
                ));
            }
            split_plan_by_size(input, page_count, *max_bytes)
        }
    }
}

/// Counter for unique max-size planning directories (M17): two
/// concurrent plans must never share a probe directory.
static SIZE_PLAN_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Plan a max-size split (M17, `SplitMode::MaxSizeBytes`): measure
/// each page alone, then pack greedily in input order. The probe
/// directory is removed before returning, on success and on failure.
fn split_plan_by_size(
    input: &Path,
    page_count: u32,
    max_bytes: u64,
) -> std::result::Result<Vec<Vec<u32>>, Error> {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-size-plan-{}-{}",
        std::process::id(),
        SIZE_PLAN_COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let planned = (|| {
        std::fs::create_dir_all(&dir).map_err(Error::Io)?;
        let cancel = AtomicBool::new(false);
        let mut sizes: Vec<u64> = Vec::with_capacity(page_count as usize);
        for page in 1..=page_count {
            let probe = dir.join(format!("page-{page}.pdf"));
            extract_pages(input, &[page], &probe, &cancel)?;
            sizes.push(std::fs::metadata(&probe).map_err(Error::Io)?.len());
        }
        let mut plan: Vec<Vec<u32>> = Vec::new();
        let mut chunk: Vec<u32> = Vec::new();
        let mut chunk_size: u64 = 0;
        for (index, size) in sizes.iter().enumerate() {
            let page = index as u32 + 1;
            // Close the chunk before a page that would push it over
            // the limit — unless the chunk is empty, so a single
            // oversized page still gets its own chunk.
            if !chunk.is_empty() && chunk_size + *size > max_bytes {
                plan.push(std::mem::take(&mut chunk));
                chunk_size = 0;
            }
            chunk.push(page);
            chunk_size += *size;
        }
        if !chunk.is_empty() {
            plan.push(chunk);
        }
        Ok(plan)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    planned
}

/// Pages of `input` that a split plan never names (M17): the pages
/// that will appear in no output file, in input order. Empty for
/// modes that cover every page (fixed-count, every-page, max-size).
/// The caller uses this for the "unselected pages" warning the M17
/// Split panel shows before the run.
pub fn split_unselected_pages(
    input: &Path,
    mode: &SplitMode,
) -> std::result::Result<Vec<u32>, Error> {
    let info = open_and_validate(input)?;
    let page_count = info.page_count as u32;
    let plan = split_plan(input, mode)?;
    let mut selected: HashSet<u32> = HashSet::new();
    for pages in &plan {
        for page in pages {
            selected.insert(*page);
        }
    }
    Ok((1..=page_count)
        .filter(|page| !selected.contains(page))
        .collect())
}

/// Deduplicate a resolved page list into document order, keeping
/// each page once (M19, T-ORG-05 rule 5: overlapping ranges name a
/// page once; the output never contains the same source page twice
/// from a single selection).
pub fn dedupe_pages_sorted(pages: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = pages.to_vec();
    out.sort_unstable();
    out.dedup();
    out
}

/// Write exactly the listed pages of one PDF to a new file, in the
/// order listed (T-ORG-02 / T-ORG-05 primitive, M8).
///
/// Returns the number of pages written. Pages keep their original size,
/// orientation, and stored `/Rotate` (the same `append_part` machinery
/// as merge: materialise + renumber + rebuild the page tree). The same
/// page may be listed twice — it is written twice, in listed order
/// (deduplication, if wanted, is the caller's job; cf. T-ORG-05
/// vector 3, which the UI enforces).
///
/// An empty page list, or a page past the end of the document, is an
/// error and nothing is written. `cancel` is checked before assembly
/// starts; a cancelled run writes nothing.
pub fn extract_pages(
    input: &Path,
    pages: &[u32],
    output: &Path,
    cancel: &AtomicBool,
) -> std::result::Result<usize, Error> {
    let info = open_and_validate(input)?;
    let page_count = info.page_count as u32;
    let unparseable = |detail: String| Error::Unparseable {
        path: input.to_path_buf(),
        detail,
    };
    if pages.is_empty() {
        return Err(unparseable("no pages selected".to_string()));
    }
    for page in pages {
        if *page == 0 || *page > page_count {
            return Err(unparseable(format!(
                "page {page} is beyond the end of the document ({page_count} pages)"
            )));
        }
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    let mut doc = load_validated_document(input)?;
    let mut merged = Document::with_version("1.7");
    let mut max_id: u32 = 1;
    let mut all_pages: Vec<ObjectId> = Vec::new();
    let mut first_catalog: Option<(ObjectId, Object)> = None;
    append_part(
        &mut merged,
        &mut doc,
        input,
        pages,
        &mut max_id,
        &mut all_pages,
        &mut first_catalog,
    )?;
    finish_merged(&mut merged, &all_pages, first_catalog, output)?;
    let count = all_pages.len();
    merged.save(output).map_err(Error::Io)?;
    Ok(count)
}

/// A manual quarter-turn rotation amount (T-ORG-09 manual mode, M8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    /// 90° clockwise.
    Cw90,
    /// 90° counter-clockwise.
    Ccw90,
    /// 180° (half turn).
    HalfTurn,
}

impl Rotation {
    /// The amount in degrees clockwise (90 / 270 / 180).
    pub fn degrees_cw(&self) -> u16 {
        match self {
            Rotation::Cw90 => 90,
            Rotation::Ccw90 => 270,
            Rotation::HalfTurn => 180,
        }
    }
}

/// Which pages a Rotate run applies to (M18, T-ORG-09 bulk
/// choice): every selected page, or only the portrait / landscape
/// ones among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RotatePageFilter {
    /// Every selected page.
    #[default]
    All,
    /// Only selected pages whose effective orientation is portrait.
    PortraitOnly,
    /// Only selected pages whose effective orientation is landscape.
    LandscapeOnly,
}

/// Effective orientation of one page (M18, T-ORG-09): the MediaBox
/// size with the stored `/Rotate` applied, so a portrait page
/// stored rotated 90° reads as landscape. A square page is
/// `Square` — neither bulk filter matches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageOrientation {
    Portrait,
    Landscape,
    Square,
}

/// Effective orientation of every page of one PDF, in document
/// order (M18, T-ORG-09 bulk filter). A page with no readable
/// MediaBox reads as `Square` (never matched by a bulk filter)
/// rather than failing the whole run — the document was already
/// validated, so this cannot happen for a valid input.
pub fn page_orientations(input: &Path) -> std::result::Result<Vec<PageOrientation>, Error> {
    let info = open_and_validate(input)?;
    let doc = load_validated_document(input)?;
    let pages = doc.get_pages();
    let mut out = Vec::with_capacity(info.page_count);
    for number in 1..=info.page_count as u32 {
        let Some(page_id) = pages.get(&number) else {
            out.push(PageOrientation::Square);
            continue;
        };
        let orientation = match page_media_size(&doc, *page_id) {
            Some((w, h)) => {
                let stored = crate::document::page_stored_rotation(&doc, *page_id).rem_euclid(360);
                let (w, h) = if stored == 90 || stored == 270 {
                    (h, w)
                } else {
                    (w, h)
                };
                if w < h {
                    PageOrientation::Portrait
                } else if w > h {
                    PageOrientation::Landscape
                } else {
                    PageOrientation::Square
                }
            }
            None => PageOrientation::Square,
        };
        out.push(orientation);
    }
    Ok(out)
}

/// MediaBox size (width, height) of one page, resolving inheritance
/// (M18 helper for [`page_orientations`]). `None` when the page has
/// no readable four-number MediaBox.
fn page_media_size(doc: &Document, page_id: ObjectId) -> Option<(f32, f32)> {
    let media = inherited_attr(doc, page_id, b"MediaBox")?;
    let (_, obj) = doc.dereference(&media).ok()?;
    let numbers = obj.as_array().ok()?;
    if numbers.len() != 4 {
        return None;
    }
    let value = |o: &Object| match o {
        Object::Integer(n) => Some(*n as f32),
        Object::Real(r) => Some(*r),
        _ => None,
    };
    let x0 = value(&numbers[0])?;
    let y0 = value(&numbers[1])?;
    let x1 = value(&numbers[2])?;
    let y1 = value(&numbers[3])?;
    Some((x1 - x0, y1 - y0))
}

/// Outcome of a manual rotation run (T-ORG-09, M8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotateOutcome {
    /// Number of pages in the output (= input page count).
    pub page_count: usize,
    /// Selected pages that were actually rotated, in page order.
    pub rotated: Vec<u32>,
    /// Selected pages left unchanged because their stored `/Rotate`
    /// is not a multiple of 90 (organize-manage.md §T-ORG-09 edge
    /// cases; U-04 still open — the tool never invents a quarter-turn
    /// result for them).
    pub skipped_non_quarter_turn: Vec<u32>,
}

/// Rotate the selected pages of one PDF by a quarter-turn amount
/// (T-ORG-09 manual mode, rules 1–4, M8).
///
/// - A selected page's stored `/Rotate` becomes
///   `(stored + amount) mod 360`; unselected pages are copied
///   unchanged. A page with no stored `/Rotate` counts as 0.
/// - `filter` (M18) narrows the selected pages further: only the
///   portrait / landscape ones among them turn. A square page
///   matches neither filter.
/// - Only the `/Rotate` entry changes: page content is never
///   re-encoded and no page is re-rendered, so the page count is
///   unchanged and the file size barely moves.
/// - A selected page whose stored `/Rotate` is not a multiple of 90 is
///   left unchanged and listed in
///   [`RotateOutcome::skipped_non_quarter_turn`] (U-04 is still open;
///   the spec's manual-mode edge case leaves the choice to the
///   implementation, and leaving the page untouched is the safe one).
/// - `progress(done, total)` is called after each page is processed.
/// - `cancel` is checked before each page; a cancelled run writes
///   nothing.
pub fn rotate_pdf(
    input: &Path,
    output: &Path,
    amount: Rotation,
    selection: &PageSelection,
    filter: RotatePageFilter,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<RotateOutcome, Error> {
    let info = open_and_validate(input)?;
    let page_count = info.page_count as u32;
    // Fail fast on a bad selection (empty, or a page past the end).
    let _ = selection.resolve(page_count, input)?;
    let orientations = if filter == RotatePageFilter::All {
        Vec::new()
    } else {
        page_orientations(input)?
    };
    let decide = |page: u32, orientation: PageOrientation| -> Option<Rotation> {
        if !selection.contains(page) {
            return None;
        }
        match filter {
            RotatePageFilter::All => Some(amount),
            RotatePageFilter::PortraitOnly => {
                if orientation == PageOrientation::Portrait {
                    Some(amount)
                } else {
                    None
                }
            }
            RotatePageFilter::LandscapeOnly => {
                if orientation == PageOrientation::Landscape {
                    Some(amount)
                } else {
                    None
                }
            }
        }
    };
    rotate_pdf_with(input, page_count, &orientations, &decide, output, progress, cancel)
}

/// Rotate individual pages of one PDF, each by its own quarter-turn
/// amount (M18, T-ORG-09 per-page mode): `angles` maps 1-based page
/// numbers to the amount for that page; a page named twice takes the
/// last amount listed for it; unlisted pages are copied unchanged.
/// A page past the end of the document, or page 0, fails the run
/// before anything is written. The quarter-turn, skip and
/// cancellation contract is the same as [`rotate_pdf`].
pub fn rotate_pdf_per_page(
    input: &Path,
    output: &Path,
    angles: &[(u32, Rotation)],
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<RotateOutcome, Error> {
    let info = open_and_validate(input)?;
    let page_count = info.page_count as u32;
    // Fail fast on a bad page number, before anything is written.
    let mut by_page: std::collections::HashMap<u32, Rotation> = std::collections::HashMap::new();
    for (page, amount) in angles {
        if *page == 0 || *page > page_count {
            return Err(Error::Unparseable {
                path: input.to_path_buf(),
                detail: format!(
                    "page {page} is beyond the end of the document ({page_count} pages)"
                ),
            });
        }
        by_page.insert(*page, *amount);
    }
    let orientations = Vec::new();
    let decide = |page: u32, _orientation: PageOrientation| -> Option<Rotation> {
        by_page.get(&page).copied()
    };
    rotate_pdf_with(input, page_count, &orientations, &decide, output, progress, cancel)
}

/// Shared rotation loop for [`rotate_pdf`] and
/// [`rotate_pdf_per_page`]: `decide` names the amount for a page
/// (or `None` to leave it unchanged). `orientations` is the
/// per-page orientation list when the caller needs it (empty
/// otherwise — indexed by page number only when non-empty).
fn rotate_pdf_with(
    input: &Path,
    page_count: u32,
    orientations: &[PageOrientation],
    decide: &dyn Fn(u32, PageOrientation) -> Option<Rotation>,
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<RotateOutcome, Error> {
    let mut doc = load_validated_document(input)?;
    let pages = doc.get_pages();
    let mut rotated: Vec<u32> = Vec::new();
    let mut skipped: Vec<u32> = Vec::new();
    for (number, page_id) in &pages {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let orientation = orientations
            .get((*number as usize).saturating_sub(1))
            .copied()
            .unwrap_or(PageOrientation::Square);
        if let Some(amount) = decide(*number, orientation) {
            let stored = crate::document::page_stored_rotation(&doc, *page_id);
            let stored = stored.rem_euclid(360);
            if stored % 90 != 0 {
                skipped.push(*number);
            } else {
                let new = (stored + amount.degrees_cw() as i64) % 360;
                crate::document::set_page_rotation(&mut doc, *page_id, new)?;
                rotated.push(*number);
            }
        }
        progress(*number as usize, page_count as usize);
    }
    doc.save(output).map_err(Error::Io)?;
    Ok(RotateOutcome {
        page_count: page_count as usize,
        rotated,
        skipped_non_quarter_turn: skipped,
    })
}

/// Append one validated input document's wanted pages to the merged
/// document under construction (spike B `assemble`, per-part step):
/// materialise inherited page attributes, renumber the part's objects
/// above the ids already used, re-resolve the wanted pages, and move
/// every object except the part's own `Catalog`/`Pages`/outline nodes
/// into the merged document.
pub(crate) fn append_part(
    merged: &mut Document,
    doc: &mut Document,
    source_path: &Path,
    wanted: &[u32],
    max_id: &mut u32,
    all_pages: &mut Vec<ObjectId>,
    first_catalog: &mut Option<(ObjectId, Object)>,
) -> std::result::Result<(), Error> {
    let pages = doc.get_pages();
    for n in wanted {
        if !pages.contains_key(n) {
            return Err(Error::Unparseable {
                path: source_path.to_path_buf(),
                detail: format!("page {n} not found"),
            });
        }
    }
    for pid in doc.get_pages().into_values() {
        materialize_page(doc, pid);
    }
    doc.renumber_objects_with(*max_id);
    *max_id = doc.max_id + 1;
    // Page ids changed under renumbering: re-resolve the wanted pages now.
    let pages_now = doc.get_pages();
    for n in wanted {
        all_pages.push(pages_now[n]);
    }
    for (id, obj) in doc.objects.iter() {
        let t = obj.type_name().unwrap_or(b"");
        match t {
            b"Catalog" => {
                if first_catalog.is_none() {
                    *first_catalog = Some((*id, obj.clone()));
                }
            }
            b"Pages" | b"Outlines" | b"Outline" => {}
            _ => {
                merged.objects.insert(*id, obj.clone());
            }
        }
    }
    Ok(())
}

/// Finish a merged document: build the new page-tree root, re-parent
/// every page under it, and wire the first input's catalog to it
/// (spike B `assemble`, final step).
pub(crate) fn finish_merged(
    merged: &mut Document,
    all_pages: &[ObjectId],
    first_catalog: Option<(ObjectId, Object)>,
    output: &Path,
) -> std::result::Result<(), Error> {
    let Some((catalog_id, catalog_obj)) = first_catalog else {
        return Err(Error::EmptyDocument {
            path: output.to_path_buf(),
        });
    };
    // New Pages root. max_id MUST be set before add_object, otherwise
    // the new object can collide with an id already inserted from a
    // source document (spike B lesson).
    merged.max_id = merged.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = merged.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(
            b"Kids",
            Object::Array(all_pages.iter().map(|id| Object::Reference(*id)).collect()),
        );
        d.set(b"Count", Object::Integer(all_pages.len() as i64));
        d
    }));
    for pid in all_pages {
        if let Ok(page) = merged.get_dictionary_mut(*pid) {
            page.set(b"Parent", Object::Reference(pages_id));
        }
    }
    if let Ok(cat) = catalog_obj.as_dict() {
        let mut cat = cat.clone();
        cat.set(b"Pages", Object::Reference(pages_id));
        cat.remove(b"Outlines");
        cat.remove(b"PageMode");
        merged.objects.insert(catalog_id, Object::Dictionary(cat));
    }
    merged.trailer.set(b"Root", Object::Reference(catalog_id));
    merged.max_id = merged.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    Ok(())
}

/// Resolve an inheritable page attribute (`/MediaBox`, `/CropBox`,
/// `/Resources`, `/Rotate`) by walking up the page tree via `/Parent`.
/// (Spike B `inherited_attr`.)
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

/// Copy each page's inherited attributes onto the page dictionary
/// itself, so the page survives being moved into a new page tree.
/// A page with no stored `/Rotate` gets an explicit `/Rotate 0`
/// (semantically identical to the default, and what spike B's merge
/// does — the golden hash pins this behaviour).
fn materialize_page(doc: &mut Document, page_id: ObjectId) {
    let media = inherited_attr(doc, page_id, b"MediaBox");
    let crop = inherited_attr(doc, page_id, b"CropBox");
    let res = inherited_attr(doc, page_id, b"Resources");
    let rot = inherited_attr(doc, page_id, b"Rotate");
    if let Ok(page) = doc.get_dictionary_mut(page_id) {
        if let Some(m) = media {
            page.set(b"MediaBox", m);
        }
        if let Some(c) = crop {
            page.set(b"CropBox", c);
        }
        if let Some(r) = res {
            page.set(b"Resources", r);
        }
        if let Some(r) = rot {
            page.set(b"Rotate", r);
        } else {
            page.set(b"Rotate", Object::Integer(0));
        }
    }
}
