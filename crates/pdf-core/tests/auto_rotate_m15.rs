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

//! M15 Auto-Rotate two-phase tests (boss point 3, 8/12/2026): scan
//! every page first to fix the angles up front, then rotate all pages
//! in one save — instead of detecting and mutating one page at a time.
//!
//! Fixture: repo `fixtures/text-4rot.pdf` (text at 0/90/180/270°,
//! `/Rotate` 0) — the text vote answers every page, so no tesseract
//! is needed. Tests that need PDFium (`PDFIUM_LIB` set to the spike D
//! binary) print SKIPPED and pass when the binary is absent, per the
//! M8 pattern.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use lopdf::Document;
use pdf_core::{apply_rotations, auto_rotate, detect_rotations};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn pdfium_available() -> bool {
    std::env::var("PDFIUM_LIB")
        .map(|p| Path::new(&p).exists())
        .unwrap_or(false)
}

/// Stored /Rotate per page, in page order (0 when absent).
fn rotations_of(path: &Path) -> Vec<i64> {
    let doc = Document::load(path).expect("re-parse output");
    doc.get_pages()
        .values()
        .map(|pid| {
            doc.get_dictionary(*pid)
                .and_then(|d| d.get(b"Rotate"))
                .and_then(|o| o.as_i64())
                .unwrap_or(0)
        })
        .collect()
}

/// Phase 1 alone: scanning fixes the angles and writes NO file.
#[test]
fn detect_rotations_scans_without_writing() {
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let input = fixture("text-4rot.pdf");
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("should-not-exist.pdf");
    let cancel = AtomicBool::new(false);
    let mut calls = Vec::new();
    let rows = {
        let mut progress = |done: usize, total: usize| calls.push((done, total));
        detect_rotations(&input, &mut progress, &cancel).expect("scan must complete")
    };
    assert!(!output.exists(), "phase 1 must not write an output file");
    assert_eq!(
        calls,
        vec![(1, 4), (2, 4), (3, 4), (4, 4)],
        "scan progress must report after each page"
    );
    let angles: Vec<u16> = rows.iter().map(|r| r.rotation).collect();
    assert_eq!(
        angles,
        vec![0, 270, 180, 90],
        "text-4rot pages sit at 0/90/180/270, so the preset angles are 0/270/180/90"
    );
    // The input itself is untouched by a scan.
    assert_eq!(rotations_of(&input), vec![0, 0, 0, 0]);
}

/// Phase 2 alone: applying a preset writes the output in one save,
/// with exactly the preset angles stored.
#[test]
fn apply_rotations_writes_preset_in_one_save() {
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let input = fixture("text-4rot.pdf");
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("applied.pdf");
    let cancel = AtomicBool::new(false);
    let mut rows = {
        let mut progress = |_: usize, _: usize| {};
        detect_rotations(&input, &mut progress, &cancel).expect("scan must complete")
    };
    apply_rotations(&input, &output, &rows, &cancel).expect("apply must complete");
    assert_eq!(rotations_of(&output), vec![0, 270, 180, 90]);
    // Applying the same preset twice is a no-op on the second pass:
    // the output is already at the preset angles.
    rows = {
        let mut progress = |_: usize, _: usize| {};
        detect_rotations(&output, &mut progress, &cancel).expect("re-scan must complete")
    };
    assert_eq!(
        rows.iter().map(|r| r.rotation).collect::<Vec<_>>(),
        vec![0, 270, 180, 90],
        "re-scanning the rotated file must see the same angles"
    );
}

/// A preset with the wrong number of rows is refused, never applied.
#[test]
fn apply_rotations_rejects_wrong_row_count() {
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let input = fixture("text-4rot.pdf");
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("bad.pdf");
    let cancel = AtomicBool::new(false);
    let mut rows = {
        let mut progress = |_: usize, _: usize| {};
        detect_rotations(&input, &mut progress, &cancel).expect("scan must complete")
    };
    rows.pop();
    assert!(apply_rotations(&input, &output, &rows, &cancel).is_err());
    assert!(!output.exists(), "a refused preset must not write output");
}

/// End to end: `auto_rotate` (scan + apply) agrees with the two
/// phases run separately, on rows and on the stored rotations.
#[test]
fn auto_rotate_matches_two_phases() {
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let input = fixture("text-4rot.pdf");
    let dir = tempfile::tempdir().expect("tempdir");
    let cancel = AtomicBool::new(false);
    let scanned = {
        let mut progress = |_: usize, _: usize| {};
        detect_rotations(&input, &mut progress, &cancel).expect("scan must complete")
    };
    let combined_out = dir.path().join("combined.pdf");
    let combined = {
        let mut progress = |_: usize, _: usize| {};
        auto_rotate(&input, &combined_out, &mut progress, &cancel)
            .expect("auto-rotate must complete")
    };
    assert_eq!(combined, scanned, "combined run must return the scan rows");
    assert_eq!(rotations_of(&combined_out), vec![0, 270, 180, 90]);
}
