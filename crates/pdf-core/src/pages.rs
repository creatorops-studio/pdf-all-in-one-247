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
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use lopdf::{Dictionary, Document, Object, ObjectId};

use crate::document::{load_validated_document, open_and_validate};
use crate::error::Error;

/// Outcome of a successful merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeOutcome {
    /// Number of pages in the merged output (= sum of the inputs').
    pub page_count: usize,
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
/// M7 scope is minimal merge only: NO blank-separator option, NO
/// per-file page ranges, NO bookmark/metadata promises (M8 completes
/// Merge per T-ORG-01).
pub fn merge_pdfs(
    inputs: &[&Path],
    output: &Path,
    progress: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> std::result::Result<MergeOutcome, Error> {
    // Fail fast: validate every input before writing anything.
    for path in inputs {
        open_and_validate(path)?;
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

    for (index, path) in inputs.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled);
        }
        let mut doc = load_validated_document(path)?;
        let page_count = doc.get_pages().len() as u32;
        let wanted: Vec<u32> = (1..=page_count).collect();
        append_part(
            &mut merged,
            &mut doc,
            path,
            &wanted,
            &mut max_id,
            &mut all_pages,
            &mut first_catalog,
        )?;
        progress(index + 1, total);
    }

    finish_merged(&mut merged, &all_pages, first_catalog, output)?;
    let page_count = all_pages.len();
    // lopdf's `save` reports failures as plain I/O errors.
    merged.save(output).map_err(Error::Io)?;
    Ok(MergeOutcome { page_count })
}

/// Append one validated input document's wanted pages to the merged
/// document under construction (spike B `assemble`, per-part step):
/// materialise inherited page attributes, renumber the part's objects
/// above the ids already used, re-resolve the wanted pages, and move
/// every object except the part's own `Catalog`/`Pages`/outline nodes
/// into the merged document.
fn append_part(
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
fn finish_merged(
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
