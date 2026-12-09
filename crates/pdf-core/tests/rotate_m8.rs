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

//! M8c manual rotate tests (T-ORG-09 vectors 1–2 + edge cases).
//!
//! Fixtures: repo `fixtures/spike-b-base-3page.pdf` (upright, stored
//! `/Rotate` 0) and `fixtures/spike-b-rotated-4page.pdf` (stored
//! `/Rotate` 90/180/270/0). See `fixtures/MANIFEST.md`.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use lopdf::{Document, Object};
use pdf_core::error::Error;
use pdf_core::{PageSelection, Rotation, rotate_pdf};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

/// Stored /Rotate per page, in page order (0 when absent).
fn rotations_of(path: &Path) -> Vec<i64> {
    let doc = Document::load(path).expect("re-parse rotated output");
    let pages = doc.get_pages();
    pages
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .and_then(|d| d.get(b"Rotate"))
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
        })
        .collect()
}

fn run_rotate(
    input: &Path,
    amount: Rotation,
    selection: &PageSelection,
) -> (tempfile::TempDir, PathBuf, std::result::Result<pdf_core::RotateOutcome, Error>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("rotated.pdf");
    let cancel = AtomicBool::new(false);
    let mut calls = Vec::new();
    let result = {
        let mut progress = |done: usize, total: usize| calls.push((done, total));
        rotate_pdf(input, &output, amount, selection, pdf_core::RotatePageFilter::All, &mut progress, &cancel)
    };
    if result.is_ok() {
        let total = pdf_core::open_and_validate(input)
            .expect("validate input")
            .page_count;
        assert_eq!(
            calls,
            (1..=total).map(|i| (i, total)).collect::<Vec<_>>(),
            "progress must report after each page"
        );
    }
    (dir, output, result)
}

#[test]
fn rotate_vector_1_all_pages_90_cw() {
    // T-ORG-09 vector 1: rotate all pages of a 3-page upright PDF by
    // 90° clockwise → every page stores /Rotate 90; page count
    // unchanged; file size nearly unchanged.
    let input = fixture("spike-b-base-3page.pdf");
    let in_size = std::fs::metadata(&input).expect("input size").len();
    let (_dir, output, result) = run_rotate(&input, Rotation::Cw90, &PageSelection::All);
    let outcome = result.expect("rotate all pages 90 CW");
    assert_eq!(outcome.page_count, 3);
    assert_eq!(outcome.rotated, vec![1, 2, 3]);
    assert!(outcome.skipped_non_quarter_turn.is_empty());
    assert_eq!(rotations_of(&output), vec![90, 90, 90]);
    let out_size = std::fs::metadata(&output).expect("output size").len();
    assert!(
        out_size < in_size * 2 && out_size * 2 > in_size,
        "file size nearly unchanged: in {in_size} B, out {out_size} B"
    );
    // Text survives (content not re-encoded).
    let doc = Document::load(&output).expect("re-parse");
    let text = doc.extract_text(&[1, 2, 3]).expect("extract text");
    for m in ["alpha", "bravo", "charlie"] {
        assert!(text.contains(m), "missing marker {m:?}: {text:?}");
    }
}

#[test]
fn rotate_vector_2_already_90_plus_90_is_180() {
    // T-ORG-09 vector 2: a page storing /Rotate 90 rotated a further
    // 90° clockwise stores 180.
    let input = fixture("spike-b-rotated-4page.pdf");
    assert_eq!(rotations_of(&input), vec![90, 180, 270, 0]);
    let (_dir, output, result) = run_rotate(
        &input,
        Rotation::Cw90,
        &PageSelection::parse("1").unwrap(),
    );
    let outcome = result.expect("rotate page 1 by 90 CW");
    assert_eq!(outcome.page_count, 4);
    assert_eq!(outcome.rotated, vec![1]);
    assert_eq!(rotations_of(&output), vec![180, 180, 270, 0]);
}

#[test]
fn rotate_ccw_and_half_turn_accumulate() {
    let input = fixture("spike-b-rotated-4page.pdf");
    // Page 1 (90) CCW 90 → 0; page 3 (270) half turn → 90.
    let (_dir, output, result) = run_rotate(
        &input,
        Rotation::Ccw90,
        &PageSelection::parse("1").unwrap(),
    );
    result.expect("rotate page 1 CCW");
    assert_eq!(rotations_of(&output), vec![0, 180, 270, 0]);

    let (_dir, output, result) = run_rotate(
        &input,
        Rotation::HalfTurn,
        &PageSelection::parse("3").unwrap(),
    );
    result.expect("rotate page 3 half turn");
    assert_eq!(rotations_of(&output), vec![90, 180, 90, 0]);

    // 270 + 90 CW wraps to 0.
    let (_dir, output, result) = run_rotate(
        &input,
        Rotation::Cw90,
        &PageSelection::parse("3").unwrap(),
    );
    result.expect("rotate page 3 CW");
    assert_eq!(rotations_of(&output), vec![90, 180, 0, 0]);
}

#[test]
fn rotate_selection_only_touches_selected_pages() {
    let input = fixture("spike-b-base-3page.pdf");
    let (_dir, output, result) = run_rotate(
        &input,
        Rotation::Cw90,
        &PageSelection::parse("2").unwrap(),
    );
    let outcome = result.expect("rotate page 2 only");
    assert_eq!(outcome.rotated, vec![2]);
    assert_eq!(rotations_of(&output), vec![0, 90, 0]);
}

#[test]
fn rotate_skips_non_quarter_turn_stored_rotation() {
    // Page 2 stores /Rotate 45 (not a multiple of 90): left unchanged,
    // reported in skipped_non_quarter_turn (U-04).
    let dir = tempfile::tempdir().expect("tempdir");
    let src = fixture("spike-b-base-3page.pdf");
    let input = dir.path().join("odd45.pdf");
    {
        let mut doc = Document::load(&src).expect("load base3");
        let pages = doc.get_pages();
        let p2 = pages[&2];
        doc.get_dictionary_mut(p2)
            .expect("page 2 dict")
            .set(b"Rotate", Object::Integer(45));
        doc.save(&input).expect("save odd45");
    }
    let (_dir, output, result) = run_rotate(&input, Rotation::Cw90, &PageSelection::All);
    let outcome = result.expect("rotate with a 45-degree page");
    assert_eq!(outcome.rotated, vec![1, 3]);
    assert_eq!(outcome.skipped_non_quarter_turn, vec![2]);
    assert_eq!(rotations_of(&output), vec![90, 45, 90]);
}

#[test]
fn rotate_errors_and_cancel() {
    let input = fixture("spike-b-base-3page.pdf");
    // Empty selection: fail-fast, nothing written.
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("bad.pdf");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    let err = rotate_pdf(
        &input,
        &output,
        Rotation::Cw90,
        &PageSelection::Ranges(vec![]),
        pdf_core::RotatePageFilter::All,
        &mut noop,
        &cancel,
    )
    .expect_err("empty selection must fail");
    assert!(
        matches!(err, Error::Unparseable { .. }),
        "expected Unparseable, got {err:?}"
    );
    assert!(!output.exists());

    // Selection past the end: fail-fast, nothing written.
    let err = rotate_pdf(
        &input,
        &output,
        Rotation::Cw90,
        &PageSelection::parse("1-9").unwrap(),
        pdf_core::RotatePageFilter::All,
        &mut noop,
        &cancel,
    )
    .expect_err("selection past end must fail");
    assert!(matches!(err, Error::Unparseable { .. }));
    assert!(!output.exists());

    // Pre-cancelled: nothing written.
    let cancelled = AtomicBool::new(true);
    let err = rotate_pdf(
        &input,
        &output,
        Rotation::Cw90,
        &PageSelection::All,
        pdf_core::RotatePageFilter::All,
        &mut noop,
        &cancelled,
    )
    .expect_err("cancelled rotate must fail");
    assert!(matches!(err, Error::Cancelled), "expected Cancelled, got {err:?}");
    assert!(!output.exists());
}

#[test]
fn rotation_degrees_cw() {
    assert_eq!(Rotation::Cw90.degrees_cw(), 90);
    assert_eq!(Rotation::Ccw90.degrees_cw(), 270);
    assert_eq!(Rotation::HalfTurn.degrees_cw(), 180);
}
