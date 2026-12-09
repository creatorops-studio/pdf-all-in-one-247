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

//! M8a merge tests (T-ORG-01 completion: page ranges + blank separator).
//!
//! The M7 tests (`tests/merge_m7.rs`) are untouched and their golden
//! hash must keep passing: the M8 merge with default options and `All`
//! selections is byte-identical to the M7 merge.
//!
//! Fixtures are the repo `fixtures/spike-b-*.pdf` files (see
//! `fixtures/MANIFEST.md`). All outputs go to a fresh tempdir.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use lopdf::Document;
use pdf_core::error::Error;
use pdf_core::{MergeInput, MergeOptions, PageSelection, merge_pdfs_with_options};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

/// Re-parse with lopdf: (page count, concatenated text, stored /Rotate
/// per page, whether each page declares /Contents, MediaBox per page).
fn lopdf_check(path: &Path) -> (usize, String, Vec<i64>, Vec<bool>, Vec<Vec<i64>>) {
    let doc = Document::load(path).expect("re-parse merged output with lopdf");
    let pages = doc.get_pages();
    let count = pages.len();
    let numbers: Vec<u32> = (1..=count as u32).collect();
    let text = doc
        .extract_text(&numbers)
        .expect("extract text from merged output");
    let rotations: Vec<i64> = pages
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .and_then(|d| d.get(b"Rotate"))
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
        })
        .collect();
    let has_contents: Vec<bool> = pages
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .map(|d| d.get(b"Contents").is_ok())
                .unwrap_or(false)
        })
        .collect();
    let mediaboxes: Vec<Vec<i64>> = pages
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .and_then(|d| d.get(b"MediaBox"))
                .and_then(|o| o.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_i64().ok())
                        .collect::<Vec<i64>>()
                })
                .unwrap_or_default()
        })
        .collect();
    (count, text, rotations, has_contents, mediaboxes)
}

fn run_merge(
    inputs: &[MergeInput],
    options: &MergeOptions,
) -> (tempfile::TempDir, PathBuf, std::result::Result<pdf_core::MergeOutcome, Error>) {
    let dir = tempfile::tempdir().expect("create tempdir");
    let output = dir.path().join("merged.pdf");
    let cancel = AtomicBool::new(false);
    let mut calls = Vec::new();
    let result = {
        let mut progress = |done: usize, total: usize| calls.push((done, total));
        merge_pdfs_with_options(inputs, options, &output, &mut progress, &cancel)
    };
    if result.is_ok() {
        assert_eq!(
            calls,
            (1..=inputs.len()).map(|i| (i, inputs.len())).collect::<Vec<_>>(),
            "progress must report after each input file"
        );
    } else {
        assert!(
            calls.is_empty(),
            "a fail-fast error must report no progress, got {calls:?}"
        );
    }
    (dir, output, result)
}

#[test]
fn page_selection_parse() {
    assert_eq!(
        PageSelection::parse("1-3, 5").expect("parse 1-3, 5"),
        PageSelection::Ranges(vec![(1, 3), (5, 5)])
    );
    assert_eq!(
        PageSelection::parse("2").expect("parse 2"),
        PageSelection::Ranges(vec![(2, 2)])
    );
    assert_eq!(
        PageSelection::parse(" 1 - 3 , 5 ").expect("parse with spaces"),
        PageSelection::Ranges(vec![(1, 3), (5, 5)])
    );
    assert_eq!(PageSelection::parse("").expect("empty"), PageSelection::All);
    assert_eq!(
        PageSelection::parse("   ").expect("whitespace"),
        PageSelection::All
    );
    for bad in ["0", "3-2", "a", "1-", "-3", "1,,2", "1-3,", "1 - x", "99999999999999999999"] {
        assert!(
            PageSelection::parse(bad).is_err(),
            "selection {bad:?} must fail to parse"
        );
    }
}

#[test]
fn merge_with_page_ranges() {
    let base3 = fixture("spike-b-base-3page.pdf");
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs = vec![
        MergeInput {
            path: base3,
            pages: PageSelection::parse("1-2").unwrap(),
            rotation: 0,
        },
        MergeInput {
            path: base2,
            pages: PageSelection::parse("2").unwrap(),
            rotation: 0,
        },
    ];
    let (_dir, output, result) = run_merge(&inputs, &MergeOptions::default());
    let outcome = result.expect("merge with ranges should succeed");
    assert_eq!(outcome.page_count, 3);
    let (count, text, rotations, _, _) = lopdf_check(&output);
    assert_eq!(count, 3);
    assert_eq!(rotations, vec![0, 0, 0]);
    // alpha (base3 p1), bravo (base3 p2), echo (base2 p2) — in that order.
    for marker in ["alpha", "bravo", "echo"] {
        assert!(text.contains(marker), "missing marker {marker:?}: {text:?}");
    }
    assert!(!text.contains("charlie"), "unselected page 3 must be absent");
    assert!(!text.contains("delta"), "unselected page 1 of file 2 must be absent");
    assert!(
        text.find("alpha").unwrap() < text.find("bravo").unwrap(),
        "order: {text:?}"
    );
    assert!(
        text.find("bravo").unwrap() < text.find("echo").unwrap(),
        "order: {text:?}"
    );
    // Round-trip validation: the ranged merge is a valid document.
    assert_eq!(
        pdf_core::open_and_validate(&output)
            .expect("validate ranged merge")
            .page_count,
        3
    );
}

#[test]
fn merge_blank_separator_on_and_off() {
    let base3 = fixture("spike-b-base-3page.pdf");
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs = vec![MergeInput::all(&base3), MergeInput::all(&base2)];

    // Separator ON: 3 + 1 blank + 2 = 6 pages; page 4 is blank.
    let (_dir, output, result) = run_merge(
        &inputs,
        &MergeOptions {
            blank_separator: true,
        },
    );
    let outcome = result.expect("merge with separator should succeed");
    assert_eq!(outcome.page_count, 6);
    let (count, text, rotations, has_contents, mediaboxes) = lopdf_check(&output);
    assert_eq!(count, 6);
    assert_eq!(rotations, vec![0, 0, 0, 0, 0, 0]);
    assert_eq!(
        has_contents,
        vec![true, true, true, false, true, true],
        "only page 4 (the separator) must have no /Contents"
    );
    // The blank page takes the MediaBox of the page before it (base3 p3).
    assert_eq!(
        mediaboxes[3], mediaboxes[2],
        "separator MediaBox must equal the preceding page's MediaBox"
    );
    assert!(!mediaboxes[3].is_empty(), "separator must have a MediaBox");
    for marker in ["alpha", "bravo", "charlie", "delta", "echo"] {
        assert!(text.contains(marker), "missing marker {marker:?}: {text:?}");
    }
    assert_eq!(
        pdf_core::open_and_validate(&output)
            .expect("validate merge with separator")
            .page_count,
        6
    );

    // Separator OFF: 5 pages, no blank page.
    let (_dir, output, result) = run_merge(&inputs, &MergeOptions::default());
    result.expect("merge without separator should succeed");
    let (count, _, _, has_contents, _) = lopdf_check(&output);
    assert_eq!(count, 5);
    assert_eq!(has_contents, vec![true; 5]);
}

#[test]
fn merge_blank_separator_between_three_files_no_trailing_blank() {
    let base3 = fixture("spike-b-base-3page.pdf");
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs = vec![
        MergeInput::all(&base3),
        MergeInput::all(&base2),
        MergeInput::all(&base3),
    ];
    let (_dir, output, result) = run_merge(
        &inputs,
        &MergeOptions {
            blank_separator: true,
        },
    );
    let outcome = result.expect("merge 3 files with separator should succeed");
    // 3 + 1 + 2 + 1 + 3 = 10; blanks at positions 4 and 7, none after last.
    assert_eq!(outcome.page_count, 10);
    let (count, _, _, has_contents, mediaboxes) = lopdf_check(&output);
    assert_eq!(count, 10);
    assert_eq!(
        has_contents,
        vec![true, true, true, false, true, true, false, true, true, true],
        "blanks must sit between files only"
    );
    // Second separator takes the MediaBox of base2's last page (page 6).
    assert_eq!(mediaboxes[6], mediaboxes[5]);
}

#[test]
fn merge_same_file_twice_with_different_ranges() {
    let base3 = fixture("spike-b-base-3page.pdf");
    let inputs = vec![
        MergeInput {
            path: base3.clone(),
            pages: PageSelection::parse("1").unwrap(),
            rotation: 0,
        },
        MergeInput {
            path: base3,
            pages: PageSelection::parse("3").unwrap(),
            rotation: 0,
        },
    ];
    let (_dir, output, result) = run_merge(&inputs, &MergeOptions::default());
    let outcome = result.expect("merge same file twice with ranges");
    assert_eq!(outcome.page_count, 2);
    let (count, text, _, _, _) = lopdf_check(&output);
    assert_eq!(count, 2);
    assert!(text.contains("alpha"), "first page must be alpha: {text:?}");
    assert!(text.contains("charlie"), "second page must be charlie: {text:?}");
    assert!(!text.contains("bravo"), "middle page must be absent: {text:?}");
}

#[test]
fn merge_range_past_end_is_error_and_writes_nothing() {
    let base3 = fixture("spike-b-base-3page.pdf");
    let base2 = fixture("spike-b-base-2page.pdf");
    let inputs = vec![
        MergeInput::all(&base3),
        MergeInput {
            path: base2,
            pages: PageSelection::parse("1-9").unwrap(),
            rotation: 0,
        },
    ];
    let (_dir, output, result) = run_merge(&inputs, &MergeOptions::default());
    let err = result.expect_err("range past end of file must fail");
    assert!(
        matches!(err, Error::Unparseable { .. }),
        "expected Unparseable, got {err:?}"
    );
    assert!(
        err.to_string().contains('9'),
        "error must name the offending page: {err}"
    );
    assert!(!output.exists(), "failed merge must write nothing");
}

#[test]
fn merge_empty_range_selection_is_error_and_writes_nothing() {
    let base3 = fixture("spike-b-base-3page.pdf");
    let inputs = vec![MergeInput {
        path: base3,
        pages: PageSelection::Ranges(vec![]),
            rotation: 0,
    }];
    let (_dir, output, result) = run_merge(&inputs, &MergeOptions::default());
    let err = result.expect_err("empty range selection must fail");
    assert!(
        matches!(err, Error::Unparseable { .. }),
        "expected Unparseable, got {err:?}"
    );
    assert!(!output.exists(), "failed merge must write nothing");
}

#[test]
fn merge_with_options_matches_m7_without_options() {
    // M8 with default options + All selections must be byte-identical to
    // the M7 merge (golden hash in merge_m7.rs pins it); check
    // determinism of the new path as well.
    let base2 = fixture("spike-b-base-2page.pdf");
    let base3 = fixture("spike-b-base-3page.pdf");
    let inputs = vec![MergeInput::all(&base2), MergeInput::all(&base3)];
    let (_d1, out1, r1) = run_merge(&inputs, &MergeOptions::default());
    let (_d2, out2, r2) = run_merge(&inputs, &MergeOptions::default());
    r1.expect("first merge");
    r2.expect("second merge");
    let b1 = std::fs::read(&out1).expect("read first");
    let b2 = std::fs::read(&out2).expect("read second");
    assert_eq!(b1, b2, "M8 merge must stay deterministic");

    // And identical to the M7 wrapper's bytes.
    let dir = tempfile::tempdir().expect("tempdir");
    let m7out = dir.path().join("m7.pdf");
    let cancel = AtomicBool::new(false);
    let mut calls = Vec::new();
    let paths: Vec<&Path> = vec![base2.as_path(), base3.as_path()];
    pdf_core::merge_pdfs(&paths, &m7out, &mut |d, t| calls.push((d, t)), &cancel)
        .expect("M7 wrapper merge");
    let b7 = std::fs::read(&m7out).expect("read M7 output");
    assert_eq!(b1, b7, "M8 default merge must equal M7 merge bytes");
}
