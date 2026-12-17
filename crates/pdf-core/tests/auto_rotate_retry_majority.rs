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

//! Auto-Rotate weak-page fixes (boss order 2026-12-17 14:50, after two
//! real scans each lost one page to a below-threshold OSD confidence):
//!
//! 1. a page below the 2.0 confidence threshold at 150 dpi is retried
//!    once at 300 dpi (that page only);
//! 2. a page still weak after the retry is rotated by the file's
//!    confident majority angle when its best guess matches it
//!    (>= 80% of all pages, at least 3 confident pages);
//! 3. the row keeps the best-guess angle + best confidence so the
//!    results table / note can name a skipped page exactly.
//!
//! All fixtures here are synthetic: blank (textless) pages whose
//! widths encode the page number, plus a scripted mock OSD adapter
//! that reads the page + dpi back out of the rendered PNG width.
//! No real document is involved. Needs PDFIUM_LIB (page render);
//! without it the tests print SKIPPED and pass, like the other
//! pdf-core vectors. Tesseract is NOT needed (mock detector).
//!
//! Orientation reminder: stored /Rotate is 0 in these fixtures, so an
//! OSD orientation of 90 means final /Rotate 270, orientation 270
//! means final 90, orientation 0 means final 0.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use lopdf::{Dictionary, Document, Object};
use pdf_core::{DetectionMethod, OcrAdapter, PageRotationResult, auto_rotate_with_ocr};

fn pdfium_available() -> bool {
    std::env::var("PDFIUM_LIB")
        .map(|p| Path::new(&p).exists())
        .unwrap_or(false)
}

/// Scripted OSD adapter. The key is `(page_index, is_retry)`; the
/// value is the detector answer for that render. Every call is
/// recorded so tests can prove only weak pages are retried.
#[derive(Default)]
struct ScriptedOcr {
    script: HashMap<(usize, bool), Result<Option<(u16, f32)>, String>>,
    calls: Mutex<Vec<(usize, bool)>>,
}

impl ScriptedOcr {
    fn new(entries: Vec<((usize, bool), Result<Option<(u16, f32)>, String>)>) -> Self {
        ScriptedOcr {
            script: entries.into_iter().collect(),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<(usize, bool)> {
        let mut calls = self.calls.lock().expect("lock calls").clone();
        calls.sort();
        calls
    }
}

impl OcrAdapter for ScriptedOcr {
    fn detect_orientation(&self, image_png: &Path) -> Result<Option<(u16, f32)>, String> {
        // Page i is 480 + 48*i pt wide: 1000 + 100*i px at 150 dpi,
        // 2000 + 200*i px at 300 dpi (the retry). The PNG IHDR width
        // is big-endian at bytes 16..20.
        let bytes = std::fs::read(image_png).expect("read rendered PNG");
        let width = u32::from_be_bytes(bytes[16..20].try_into().expect("IHDR width")) as f32;
        let (page, is_retry) = if width >= 1900.0 {
            (((width / 2.0 - 1000.0) / 100.0).round() as usize, true)
        } else {
            (((width - 1000.0) / 100.0).round() as usize, false)
        };
        self.calls
            .lock()
            .expect("lock calls")
            .push((page, is_retry));
        self.script
            .get(&(page, is_retry))
            .cloned()
            .unwrap_or(Ok(None))
    }
}

/// A textless PDF of `pages` blank pages, page i (0-based)
/// 480 + 48*i pt wide, 700 pt tall, stored /Rotate absent (= 0).
fn blank_fixture(dir: &Path, pages: usize) -> PathBuf {
    let path = dir.join("blank.pdf");
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(b"Kids", Object::Array(vec![]));
        d.set(b"Count", Object::Integer(0));
        d
    }));
    let mut kids = Vec::new();
    for i in 0..pages {
        let width = 480 + 48 * i as i64;
        let page_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Page".to_vec()));
            d.set(b"Parent", Object::Reference(pages_id));
            d.set(
                b"MediaBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(width),
                    Object::Integer(700),
                ]),
            );
            d
        }));
        kids.push(Object::Reference(page_id));
    }
    doc.get_dictionary_mut(pages_id)
        .expect("pages dict")
        .set(b"Kids", Object::Array(kids));
    doc.get_dictionary_mut(pages_id)
        .expect("pages dict")
        .set(b"Count", Object::Integer(pages as i64));
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.save(&path).expect("save blank fixture");
    path
}

/// Stored /Rotate per page of the output, in page order.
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

fn run(pages: usize, ocr: &ScriptedOcr) -> (tempfile::TempDir, PathBuf, Vec<PageRotationResult>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let input = blank_fixture(dir.path(), pages);
    let output = dir.path().join("out.pdf");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    let results = auto_rotate_with_ocr(&input, &output, ocr, &mut noop, &cancel)
        .expect("auto-rotate must complete");
    (dir, output, results)
}

fn answer(orientation: u16, confidence: f32) -> Result<Option<(u16, f32)>, String> {
    Ok(Some((orientation, confidence)))
}

#[test]
fn retry_at_300dpi_reaches_threshold_and_strong_pages_are_not_retried() {
    if !pdfium_available() {
        eprintln!("SKIPPED retry test: PDFIUM_LIB is unset or missing");
        return;
    }
    // Page 1 strong at 150 dpi; page 2 weak (0.22, the boss-file
    // value) then strong on the 300 dpi retry (2.41).
    let ocr = ScriptedOcr::new(vec![
        ((0, false), answer(90, 10.0)),
        ((1, false), answer(90, 0.22)),
        ((1, true), answer(90, 2.41)),
    ]);
    let (_dir, output, results) = run(2, &ocr);
    assert_eq!(results[0].method, DetectionMethod::Osd);
    assert_eq!(results[0].rotation, 270);
    assert_eq!(results[0].initial_confidence, None);
    assert_eq!(results[1].method, DetectionMethod::OsdRetry);
    assert_eq!(results[1].rotation, 270);
    assert_eq!(results[1].confidence, Some(2.41));
    assert_eq!(results[1].initial_confidence, Some(0.22));
    assert_eq!(results[1].guessed_rotation, Some(270));
    assert_eq!(rotations_of(&output), vec![270, 270]);
    // Only the weak page paid the retry render.
    assert_eq!(ocr.calls(), vec![(0, false), (1, false), (1, true)]);
}

#[test]
fn retry_still_weak_keeps_best_guess_and_best_confidence() {
    if !pdfium_available() {
        eprintln!("SKIPPED retry-weak test: PDFIUM_LIB is unset or missing");
        return;
    }
    // Retry more confident but still weak, and it disagrees: the
    // 300 dpi guess (final 90) becomes the best guess.
    let ocr = ScriptedOcr::new(vec![
        ((0, false), answer(90, 0.5)),
        ((0, true), answer(270, 1.2)),
    ]);
    let (_dir, output, results) = run(1, &ocr);
    assert_eq!(results[0].method, DetectionMethod::Unchanged);
    assert_eq!(results[0].rotation, 0);
    assert_eq!(results[0].confidence, Some(1.2));
    assert_eq!(results[0].guessed_rotation, Some(90));
    assert_eq!(results[0].initial_confidence, Some(0.5));
    assert_eq!(rotations_of(&output), vec![0]);

    // Retry less confident: the first-pass guess (final 270) stands.
    let ocr = ScriptedOcr::new(vec![
        ((0, false), answer(90, 1.6)),
        ((0, true), answer(270, 0.3)),
    ]);
    let (_dir, _output, results) = run(1, &ocr);
    assert_eq!(results[0].method, DetectionMethod::Unchanged);
    assert_eq!(results[0].confidence, Some(1.6));
    assert_eq!(results[0].guessed_rotation, Some(270));

    // Retry refusal / detector error never fails a page that already
    // produced a guess.
    for retry in [Ok(None), Err("boom".to_string())] {
        let ocr = ScriptedOcr::new(vec![((0, false), answer(90, 1.0)), ((0, true), retry)]);
        let (_dir, _output, results) = run(1, &ocr);
        assert_eq!(results[0].method, DetectionMethod::Unchanged);
        assert_eq!(results[0].confidence, Some(1.0));
        assert_eq!(results[0].guessed_rotation, Some(270));
        assert_eq!(results[0].initial_confidence, Some(1.0));
    }
}

/// 5 pages: pages 1-4 confident at final 270, page 5 scripted by the
/// caller (weak entries). 4/5 = 80% exactly — the majority boundary.
fn majority_setup(weak: Vec<((usize, bool), Result<Option<(u16, f32)>, String>)>) -> ScriptedOcr {
    let mut entries: Vec<_> = (0..4).map(|i| ((i, false), answer(90, 10.0))).collect();
    entries.extend(weak);
    ScriptedOcr::new(entries)
}

#[test]
fn majority_applies_when_guess_matches_at_exactly_80_percent() {
    if !pdfium_available() {
        eprintln!("SKIPPED majority test: PDFIUM_LIB is unset or missing");
        return;
    }
    let ocr = majority_setup(vec![
        ((4, false), answer(90, 0.8)),
        ((4, true), answer(90, 1.1)),
    ]);
    let (_dir, output, results) = run(5, &ocr);
    assert_eq!(results[4].method, DetectionMethod::OsdMajority);
    assert_eq!(results[4].rotation, 270);
    // The row keeps its own low confidence + first-pass value.
    assert_eq!(results[4].confidence, Some(1.1));
    assert_eq!(results[4].initial_confidence, Some(0.8));
    assert_eq!(results[4].guessed_rotation, Some(270));
    assert_eq!(rotations_of(&output), vec![270, 270, 270, 270, 270]);
}

#[test]
fn majority_never_overrides_a_different_guess() {
    if !pdfium_available() {
        eprintln!("SKIPPED majority-differs test: PDFIUM_LIB is unset or missing");
        return;
    }
    // Weak page guesses final 90 while the majority is 270.
    let ocr = majority_setup(vec![
        ((4, false), answer(270, 0.8)),
        ((4, true), answer(270, 1.1)),
    ]);
    let (_dir, output, results) = run(5, &ocr);
    assert_eq!(results[4].method, DetectionMethod::Unchanged);
    assert_eq!(results[4].rotation, 0);
    assert_eq!(results[4].guessed_rotation, Some(90));
    assert_eq!(rotations_of(&output), vec![270, 270, 270, 270, 0]);
}

#[test]
fn majority_needs_80_percent_of_all_pages() {
    if !pdfium_available() {
        eprintln!("SKIPPED majority-share test: PDFIUM_LIB is unset or missing");
        return;
    }
    // 3 confident + 1 weak guess-matching = 75% < 80%: no majority.
    let ocr = ScriptedOcr::new(vec![
        ((0, false), answer(90, 10.0)),
        ((1, false), answer(90, 10.0)),
        ((2, false), answer(90, 10.0)),
        ((3, false), answer(90, 0.8)),
        ((3, true), answer(90, 1.1)),
    ]);
    let (_dir, output, results) = run(4, &ocr);
    assert_eq!(results[3].method, DetectionMethod::Unchanged);
    assert_eq!(results[3].rotation, 0);
    assert_eq!(rotations_of(&output), vec![270, 270, 270, 0]);
}

#[test]
fn majority_zero_never_rotates_a_nonzero_guess() {
    if !pdfium_available() {
        eprintln!("SKIPPED majority-zero test: PDFIUM_LIB is unset or missing");
        return;
    }
    // Majority final angle 0 (already upright); weak page guesses 270.
    let mut entries: Vec<_> = (0..4).map(|i| ((i, false), answer(0, 10.0))).collect();
    entries.push(((4, false), answer(90, 0.8)));
    entries.push(((4, true), answer(90, 1.1)));
    let ocr = ScriptedOcr::new(entries);
    let (_dir, output, results) = run(5, &ocr);
    assert_eq!(results[4].method, DetectionMethod::Unchanged);
    assert_eq!(results[4].rotation, 0);
    assert_eq!(rotations_of(&output), vec![0, 0, 0, 0, 0]);
}

#[test]
fn majority_never_applies_without_a_guess_and_refusal_is_not_retried() {
    if !pdfium_available() {
        eprintln!("SKIPPED majority-noguess test: PDFIUM_LIB is unset or missing");
        return;
    }
    // Weak page: OSD refuses at 150 dpi — no guess, no retry, and the
    // majority must not invent an angle for it.
    let ocr = majority_setup(vec![((4, false), Ok(None))]);
    let (_dir, output, results) = run(5, &ocr);
    assert_eq!(results[4].method, DetectionMethod::Unchanged);
    assert_eq!(results[4].rotation, 0);
    assert_eq!(results[4].confidence, None);
    assert_eq!(results[4].guessed_rotation, None);
    assert_eq!(rotations_of(&output), vec![270, 270, 270, 270, 0]);
    assert!(
        !ocr.calls().contains(&(4, true)),
        "an OSD refusal must not be retried: {:?}",
        ocr.calls()
    );
}
