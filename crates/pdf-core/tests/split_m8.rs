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

//! M8b split tests (T-ORG-02, all 4 vectors).
//!
//! The 10-page fixture is built in-test by merging the spike B base
//! fixtures (3 + 2 + 3 + 2 pages, deterministic — see `merge_m8.rs`):
//! pages 1–3 carry "alpha/beta…", precisely:
//! p1 alpha, p2 bravo, p3 charlie, p4 delta, p5 echo,
//! p6 alpha, p7 bravo, p8 charlie, p9 delta, p10 echo.
//! Fixtures: repo `fixtures/spike-b-*.pdf` (see `fixtures/MANIFEST.md`).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use lopdf::Document;
use pdf_core::error::Error;
use pdf_core::{MergeInput, SplitMode, extract_pages, merge_pdfs_with_options, split_plan};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

/// Build the 10-page fixture (3+2+3+2) in `dir`; returns its path.
fn ten_page_fixture(dir: &Path) -> PathBuf {
    let base3 = fixture("spike-b-base-3page.pdf");
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs = vec![
        MergeInput::all(&base3),
        MergeInput::all(&base2),
        MergeInput::all(&base3),
        MergeInput::all(&base2),
    ];
    let output = dir.join("ten.pdf");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    merge_pdfs_with_options(
        &inputs,
        &pdf_core::MergeOptions::default(),
        &output,
        &mut noop,
        &cancel,
    )
    .expect("build 10-page fixture");
    assert_eq!(
        pdf_core::open_and_validate(&output)
            .expect("validate 10-page fixture")
            .page_count,
        10
    );
    output
}

/// Build a 5-page fixture (3+2) in `dir`; returns its path.
fn five_page_fixture(dir: &Path) -> PathBuf {
    let base3 = fixture("spike-b-base-3page.pdf");
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs = vec![MergeInput::all(&base3), MergeInput::all(&base2)];
    let output = dir.join("five.pdf");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    merge_pdfs_with_options(
        &inputs,
        &pdf_core::MergeOptions::default(),
        &output,
        &mut noop,
        &cancel,
    )
    .expect("build 5-page fixture");
    output
}

/// Re-parse with lopdf: (page count, concatenated text, stored /Rotate
/// per page, MediaBox per page).
fn lopdf_check(path: &Path) -> (usize, String, Vec<i64>, Vec<Vec<i64>>) {
    let doc = Document::load(path).expect("re-parse split output with lopdf");
    let pages = doc.get_pages();
    let count = pages.len();
    let numbers: Vec<u32> = (1..=count as u32).collect();
    let text = doc
        .extract_text(&numbers)
        .expect("extract text from split output");
    let rotations: Vec<i64> = pages
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .and_then(|d| d.get(b"Rotate"))
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
        })
        .collect();
    let mediaboxes: Vec<Vec<i64>> = pages
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .and_then(|d| d.get(b"MediaBox"))
                .and_then(|o| o.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_i64().ok()).collect())
                .unwrap_or_default()
        })
        .collect();
    (count, text, rotations, mediaboxes)
}

fn extract_all(
    input: &Path,
    plan: &[Vec<u32>],
    dir: &Path,
) -> Vec<(PathBuf, usize)> {
    let cancel = AtomicBool::new(false);
    plan.iter()
        .enumerate()
        .map(|(i, pages)| {
            let out = dir.join(format!("part-{}.pdf", i + 1));
            let n = extract_pages(input, pages, &out, &cancel)
                .unwrap_or_else(|e| panic!("extract part {} ({pages:?}): {e:?}", i + 1));
            assert_eq!(n, pages.len());
            (out, n)
        })
        .collect()
}

#[test]
fn split_vector_1_ranges() {
    // T-ORG-02 vector 1: ranges 1–3 and 7–10 on a 10-page PDF → files
    // of 3 and 4 pages; pages 4–6 in neither output.
    let dir = tempfile::tempdir().expect("tempdir");
    let input = ten_page_fixture(dir.path());
    let plan = split_plan(&input, &SplitMode::Ranges(vec![(1, 3), (7, 10)]))
        .expect("plan ranges 1-3, 7-10");
    assert_eq!(plan, vec![vec![1, 2, 3], vec![7, 8, 9, 10]]);
    let parts = extract_all(&input, &plan, dir.path());
    assert_eq!(parts.len(), 2);
    let (c1, t1, _, _) = lopdf_check(&parts[0].0);
    assert_eq!(c1, 3);
    for m in ["alpha", "bravo", "charlie"] {
        assert!(t1.contains(m), "part 1 missing {m:?}: {t1:?}");
    }
    assert!(!t1.contains("delta"), "part 1 must not contain delta");
    let (c2, t2, _, _) = lopdf_check(&parts[1].0);
    assert_eq!(c2, 4);
    for m in ["bravo", "charlie", "delta", "echo"] {
        assert!(t2.contains(m), "part 2 missing {m:?}: {t2:?}");
    }
    // Pages 4–6 (delta, echo, alpha) appear in neither output file.
    assert!(!t1.contains("echo"), "page 5 (echo) must be in neither part");
}

#[test]
fn split_vector_2_fixed_count() {
    // T-ORG-02 vector 2: chunks of 4 on a 10-page PDF → 4, 4, 2 pages.
    let dir = tempfile::tempdir().expect("tempdir");
    let input = ten_page_fixture(dir.path());
    let plan = split_plan(&input, &SplitMode::FixedCount(4)).expect("plan chunks of 4");
    assert_eq!(
        plan,
        vec![vec![1, 2, 3, 4], vec![5, 6, 7, 8], vec![9, 10]]
    );
    let parts = extract_all(&input, &plan, dir.path());
    assert_eq!(
        parts.iter().map(|(_, n)| *n).collect::<Vec<_>>(),
        vec![4, 4, 2]
    );
    let (c3, t3, _, _) = lopdf_check(&parts[2].0);
    assert_eq!(c3, 2);
    assert!(t3.contains("delta") && t3.contains("echo"), "last chunk: {t3:?}");
}

#[test]
fn split_vector_3_every_page() {
    // T-ORG-02 vector 3: every page on a 5-page PDF → five 1-page files.
    let dir = tempfile::tempdir().expect("tempdir");
    let input = five_page_fixture(dir.path());
    let plan = split_plan(&input, &SplitMode::EveryPage).expect("plan every page");
    assert_eq!(plan, vec![vec![1], vec![2], vec![3], vec![4], vec![5]]);
    let parts = extract_all(&input, &plan, dir.path());
    assert_eq!(parts.len(), 5);
    for (out, _) in &parts {
        assert_eq!(lopdf_check(out).0, 1);
    }
    let markers = ["alpha", "bravo", "charlie", "delta", "echo"];
    for (i, (out, _)) in parts.iter().enumerate() {
        let (_, text, _, _) = lopdf_check(out);
        assert!(
            text.contains(markers[i]),
            "part {} must contain {:?}: {text:?}",
            i + 1,
            markers[i]
        );
    }
}

#[test]
fn split_vector_4_overlap_is_error_before_any_output() {
    // T-ORG-02 vector 4: overlapping ranges 1–5 and 4–8 → error before
    // any output is written.
    let dir = tempfile::tempdir().expect("tempdir");
    let input = ten_page_fixture(dir.path());
    let err = split_plan(&input, &SplitMode::Ranges(vec![(1, 5), (4, 8)]))
        .expect_err("overlapping ranges must fail");
    assert!(
        matches!(err, Error::Unparseable { .. }),
        "expected Unparseable, got {err:?}"
    );
    let detail = err.to_string();
    assert!(
        detail.contains("1-5") && detail.contains("4-8"),
        "error must name both overlapping ranges: {detail}"
    );
    assert!(
        detail.contains('4'),
        "error must name the overlapping page: {detail}"
    );
    // Nothing was written: only the input fixture exists in the tempdir.
    let entries: Vec<_> = std::fs::read_dir(dir.path())
        .expect("list tempdir")
        .map(|e| e.expect("dir entry").file_name())
        .collect();
    assert_eq!(entries, vec!["ten.pdf"], "no output files: {entries:?}");
}

#[test]
fn split_plan_validation_errors() {
    let dir = tempfile::tempdir().expect("tempdir");
    let input = ten_page_fixture(dir.path());
    for (mode, why) in [
        (SplitMode::Ranges(vec![]), "no ranges"),
        (SplitMode::Ranges(vec![(0, 3)]), "page 0"),
        (SplitMode::Ranges(vec![(5, 4)]), "reversed range"),
        (SplitMode::Ranges(vec![(1, 11)]), "past end"),
        (SplitMode::FixedCount(0), "N = 0"),
    ] {
        let err = split_plan(&input, &mode).expect_err(&format!("{why} must fail"));
        assert!(
            matches!(err, Error::Unparseable { .. }),
            "{why}: expected Unparseable, got {err:?}"
        );
    }
    // A non-overlapping multi-range plan in listed (not sorted) order.
    let plan = split_plan(&input, &SplitMode::Ranges(vec![(7, 8), (1, 2)]))
        .expect("non-overlapping ranges in listed order");
    assert_eq!(plan, vec![vec![7, 8], vec![1, 2]]);
}

#[test]
fn extract_pages_preserves_rotation_and_size() {
    let rotated = fixture("spike-b-rotated-4page.pdf");
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("extracted.pdf");
    let cancel = AtomicBool::new(false);
    let n = extract_pages(&rotated, &[2, 4], &out, &cancel).expect("extract pages 2, 4");
    assert_eq!(n, 2);
    let (count, _, rotations, mediaboxes) = lopdf_check(&out);
    assert_eq!(count, 2);
    // Original stored /Rotate: 90/180/270/0 → pages 2 and 4 keep 180, 0.
    assert_eq!(rotations, vec![180, 0]);
    // Same MediaBox as the source pages.
    let (src_count, _, _, src_boxes) = lopdf_check(&rotated);
    assert_eq!(src_count, 4);
    assert_eq!(mediaboxes[0], src_boxes[1]);
    assert_eq!(mediaboxes[1], src_boxes[3]);
}

#[test]
fn extract_pages_errors_write_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let input = five_page_fixture(dir.path());
    let cancel = AtomicBool::new(false);
    for pages in [vec![], vec![6], vec![0], vec![1, 99]] {
        let out = dir.path().join("bad.pdf");
        let err = extract_pages(&input, &pages, &out, &cancel)
            .expect_err(&format!("pages {pages:?} must fail"));
        assert!(
            matches!(err, Error::Unparseable { .. }),
            "pages {pages:?}: expected Unparseable, got {err:?}"
        );
        assert!(!out.exists(), "failed extract must write nothing");
    }
    // Pre-cancelled run writes nothing.
    let out = dir.path().join("cancelled.pdf");
    let cancelled = AtomicBool::new(true);
    let err = extract_pages(&input, &[1, 2], &out, &cancelled)
        .expect_err("cancelled extract must fail");
    assert!(matches!(err, Error::Cancelled), "expected Cancelled, got {err:?}");
    assert!(!out.exists());
}
