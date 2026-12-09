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

// Merge / Rotate tests (M18, T-ORG-01/09): per-file page selections
// and rotations in Merge, per-page angles and the All / Portrait /
// Landscape bulk filter in Rotate.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use lopdf::{Dictionary, Document, Object};
use pdf_core::{
    MergeInput, MergeOptions, PageOrientation, PageSelection, RotatePageFilter, Rotation,
    merge_pdfs_with_options, open_and_validate, page_orientations, rotate_pdf,
    rotate_pdf_per_page,
};

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-pages-m18-{}-{}-{}",
        tag,
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn no_progress() -> impl FnMut(usize, usize) {
    |_done: usize, _total: usize| {}
}

/// Stored `/Rotate` values of a file's pages, in document order
/// (a missing entry reads as 0).
fn page_rotations(path: &Path) -> Vec<i64> {
    let doc = Document::load(path).expect("load output");
    doc.get_pages()
        .iter()
        .map(|(_, id)| {
            doc.get_dictionary(*id)
                .ok()
                .and_then(|d| d.get(b"Rotate").ok())
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0)
        })
        .collect()
}

/// Build a blank PDF whose pages have the given MediaBox sizes, in
/// order (used for the mixed-orientation Rotate tests).
fn make_sized_pdf(path: &Path, sizes: &[(i64, i64)]) {
    let mut doc = Document::with_version("1.7");
    let mut page_ids = Vec::new();
    for (w, h) in sizes {
        let page_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Page".to_vec()));
            d.set(
                b"MediaBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(*w),
                    Object::Integer(*h),
                ]),
            );
            d.set(b"Rotate", Object::Integer(0));
            d
        }));
        page_ids.push(page_id);
    }
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(
            b"Kids",
            Object::Array(page_ids.iter().map(|id| Object::Reference(*id)).collect()),
        );
        d.set(b"Count", Object::Integer(page_ids.len() as i64));
        d
    }));
    for pid in &page_ids {
        if let Ok(page) = doc.get_dictionary_mut(*pid) {
            page.set(b"Parent", Object::Reference(pages_id));
        }
    }
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    doc.save(path).expect("save sized pdf");
}

/// Merge takes only the pages each input names: pages 1–2 of file A
/// plus page 3 of file B (both 3-page fixtures) merge into 3 pages.
#[test]
fn merge_per_file_page_selection() {
    let dir = unique_temp_dir("merge-pages");
    let a = fixture("spike-b-base-3page.pdf");
    let b = fixture("spike-b-base-3page.pdf");
    let out = dir.join("merged.pdf");
    let cancel = AtomicBool::new(false);
    let inputs = vec![
        MergeInput::with_rotation(&a, PageSelection::Ranges(vec![(1, 2)]), 0),
        MergeInput::with_rotation(&b, PageSelection::Ranges(vec![(3, 3)]), 0),
    ];
    let outcome = merge_pdfs_with_options(
        &inputs,
        &MergeOptions::default(),
        &out,
        &mut no_progress(),
        &cancel,
    )
    .expect("merge run");
    assert_eq!(outcome.page_count, 3);
    assert_eq!(open_and_validate(&out).unwrap().page_count, 3);
    std::fs::remove_dir_all(&dir).ok();
}

/// Merge rotates one file's pages inside the merge: file A turned
/// 90° clockwise, file B untouched.
#[test]
fn merge_per_file_rotation() {
    let dir = unique_temp_dir("merge-rotate");
    let a = fixture("spike-b-base-3page.pdf");
    let b = fixture("spike-b-base-3page.pdf");
    let out = dir.join("merged.pdf");
    let cancel = AtomicBool::new(false);
    let inputs = vec![
        MergeInput::with_rotation(&a, PageSelection::All, 1),
        MergeInput::with_rotation(&b, PageSelection::All, 0),
    ];
    let outcome = merge_pdfs_with_options(
        &inputs,
        &MergeOptions::default(),
        &out,
        &mut no_progress(),
        &cancel,
    )
    .expect("merge run");
    assert_eq!(outcome.page_count, 6);
    assert_eq!(page_rotations(&out), vec![90, 90, 90, 0, 0, 0]);
    std::fs::remove_dir_all(&dir).ok();
}

/// A page selection naming a page past the end of its file fails
/// the merge before anything is written.
#[test]
fn merge_bad_page_selection_fails_without_output() {
    let dir = unique_temp_dir("merge-bad");
    let a = fixture("spike-b-base-3page.pdf");
    let out = dir.join("merged.pdf");
    let cancel = AtomicBool::new(false);
    let inputs = vec![
        MergeInput::with_rotation(&a, PageSelection::Ranges(vec![(1, 9)]), 0),
        MergeInput::all(&a),
    ];
    let err = merge_pdfs_with_options(
        &inputs,
        &MergeOptions::default(),
        &out,
        &mut no_progress(),
        &cancel,
    )
    .expect_err("page past the end must fail");
    assert!(!out.exists(), "failed merge must write nothing: {err:?}");
    std::fs::remove_dir_all(&dir).ok();
}

/// Orientations read off the MediaBox: portrait, landscape, square.
#[test]
fn page_orientations_mixed_file() {
    let dir = unique_temp_dir("orient");
    let input = dir.join("mixed.pdf");
    make_sized_pdf(&input, &[(612, 792), (792, 612), (612, 612)]);
    assert_eq!(
        page_orientations(&input).expect("orientations"),
        vec![
            PageOrientation::Portrait,
            PageOrientation::Landscape,
            PageOrientation::Square
        ]
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Per-page angles: each listed page turns by its own amount,
/// unlisted pages stay put.
#[test]
fn rotate_per_page_angles() {
    let dir = unique_temp_dir("per-page");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("rotated.pdf");
    let cancel = AtomicBool::new(false);
    let outcome = rotate_pdf_per_page(
        &input,
        &out,
        &[(1, Rotation::Cw90), (3, Rotation::HalfTurn)],
        &mut no_progress(),
        &cancel,
    )
    .expect("rotate run");
    assert_eq!(outcome.page_count, 3);
    assert_eq!(outcome.rotated, vec![1, 3]);
    assert_eq!(page_rotations(&out), vec![90, 0, 180]);
    std::fs::remove_dir_all(&dir).ok();
}

/// A per-page angle naming a page past the end fails before
/// anything is written.
#[test]
fn rotate_per_page_bad_page_fails_without_output() {
    let dir = unique_temp_dir("per-page-bad");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("rotated.pdf");
    let cancel = AtomicBool::new(false);
    let err = rotate_pdf_per_page(
        &input,
        &out,
        &[(4, Rotation::Cw90)],
        &mut no_progress(),
        &cancel,
    )
    .expect_err("page past the end must fail");
    assert!(!out.exists(), "failed rotate must write nothing: {err:?}");
    std::fs::remove_dir_all(&dir).ok();
}

/// Bulk filter: Portrait-only turns the portrait page alone (the
/// square page matches neither filter); Landscape-only turns the
/// landscape page alone; All turns every selected page.
#[test]
fn rotate_bulk_filter_portrait_landscape_all() {
    let dir = unique_temp_dir("filter");
    let input = dir.join("mixed.pdf");
    make_sized_pdf(&input, &[(612, 792), (792, 612), (612, 612)]);
    let cancel = AtomicBool::new(false);
    for (filter, expected) in [
        (RotatePageFilter::PortraitOnly, vec![90, 0, 0]),
        (RotatePageFilter::LandscapeOnly, vec![0, 90, 0]),
        (RotatePageFilter::All, vec![90, 90, 90]),
    ] {
        let out = dir.join(format!("rotated-{filter:?}.pdf"));
        let outcome = rotate_pdf(
            &input,
            &out,
            Rotation::Cw90,
            &PageSelection::All,
            filter,
            &mut no_progress(),
            &cancel,
        )
        .expect("rotate run");
        assert_eq!(outcome.page_count, 3);
        assert_eq!(
            page_rotations(&out),
            expected,
            "{filter:?} must rotate exactly the matching pages"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// The bulk filter composes with a page selection: only the
/// selected portrait page turns.
#[test]
fn rotate_filter_with_selection() {
    let dir = unique_temp_dir("filter-sel");
    let input = dir.join("mixed.pdf");
    make_sized_pdf(&input, &[(612, 792), (792, 612), (612, 792)]);
    let out = dir.join("rotated.pdf");
    let cancel = AtomicBool::new(false);
    let outcome = rotate_pdf(
        &input,
        &out,
        Rotation::HalfTurn,
        &PageSelection::Ranges(vec![(2, 3)]),
        RotatePageFilter::PortraitOnly,
        &mut no_progress(),
        &cancel,
    )
    .expect("rotate run");
    assert_eq!(outcome.rotated, vec![3]);
    assert_eq!(page_rotations(&out), vec![0, 0, 180]);
    std::fs::remove_dir_all(&dir).ok();
}
