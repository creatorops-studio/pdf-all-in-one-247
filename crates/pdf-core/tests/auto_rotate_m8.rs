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

//! M8d Auto-Rotate tests (T-ORG-09 vectors 3–6 + failure handling).
//!
//! Fixtures: repo `fixtures/text-4rot.pdf` (text at 0/90/180/270°,
//! `/Rotate` 0), `fixtures/scan-4rot.pdf` (image-only, same rotations),
//! `fixtures/spike-b-base-3page.pdf` (upright text). See
//! `fixtures/MANIFEST.md` and `docs/spike-a-osd.md`.
//!
//! Tests that need PDFium (`PDFIUM_LIB` set to the spike D binary) or
//! tesseract (`/usr/bin/tesseract`) print SKIPPED and pass when the
//! binary is absent — they must not fail on a machine without the
//! engine, per the M8 task. Run the full suite with:
//!
//! ```sh
//! PDFIUM_LIB=$PWD/spikes/spike-d-pdfium/pdfium/lib/libpdfium.so \
//!   cargo test -p pdf-core --test auto_rotate_m8
//! ```

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use lopdf::{Dictionary, Document, Object};
use pdf_core::{
    DetectionMethod, MergeInput, MergeOptions, OcrAdapter, PageRotationResult, TesseractCli,
    auto_rotate, auto_rotate_with_ocr, extract_pages, merge_pdfs_with_options,
};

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

fn tesseract_available() -> bool {
    std::process::Command::new("tesseract")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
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

fn run_auto_rotate(input: &Path) -> (tempfile::TempDir, PathBuf, Vec<PageRotationResult>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("auto-rotated.pdf");
    let cancel = AtomicBool::new(false);
    let mut calls = Vec::new();
    let results = {
        let mut progress = |done: usize, total: usize| calls.push((done, total));
        auto_rotate(input, &output, &mut progress, &cancel).expect("auto-rotate must complete")
    };
    let total = pdf_core::open_and_validate(input)
        .expect("validate input")
        .page_count;
    assert_eq!(
        calls,
        (1..=total).map(|i| (i, total)).collect::<Vec<_>>(),
        "progress must report after each page"
    );
    (dir, output, results)
}

/// OSD cross-check (test-only): render one page at 150 dpi with
/// pdfium, write it as an uncompressed 24-bit BMP, run
/// `tesseract <bmp> stdout --psm 0`, and parse the orientation.
/// Returns `None` when tesseract is absent or refuses to answer.
fn osd_orientation_of_render(input: &Path, page_index: u32) -> Option<(u16, f32)> {
    let bitmap = pdf_core::render::render_page_rgba(input, page_index, 150.0).ok()?;
    let dir = tempfile::tempdir().ok()?;
    let bmp = dir.path().join("page.bmp");
    write_bmp_24(&bitmap.rgba, bitmap.width, bitmap.height, &bmp);
    let out = std::process::Command::new("tesseract")
        .arg(&bmp)
        .arg("stdout")
        .arg("--psm")
        .arg("0")
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut orientation = None;
    let mut confidence = None;
    for line in stdout.lines() {
        if let Some(v) = line.strip_prefix("Orientation in degrees:") {
            orientation = v.trim().parse::<u16>().ok();
        }
        if let Some(v) = line.strip_prefix("Orientation confidence:") {
            confidence = v.trim().parse::<f32>().ok();
        }
    }
    Some((orientation?, confidence?))
}

/// Write RGBA pixels as an uncompressed 24-bit BMP (bottom-up rows).
fn write_bmp_24(rgba: &[u8], width: u32, height: u32, path: &Path) {
    let row_bytes = (width * 3) as usize;
    let padded = (row_bytes + 3) & !3;
    let data_size = padded * height as usize;
    let file_size = 54 + data_size;
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for y in (0..height).rev() {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            out.push(rgba[i + 2]);
            out.push(rgba[i + 1]);
            out.push(rgba[i]);
        }
        for _ in 0..(padded - row_bytes) {
            out.push(0);
        }
    }
    std::fs::write(path, out).expect("write BMP");
}

#[test]
fn auto_rotate_vector_3_text_vote() {
    // T-ORG-09 vector 3: text-4rot.pdf, pages displaying 0/90/180/270°
    // CW → final /Rotate 0/270/180/90, method text-vote, all upright.
    if !pdfium_available() {
        eprintln!("SKIPPED auto_rotate_vector_3: PDFIUM_LIB is unset or missing");
        return;
    }
    let input = fixture("text-4rot.pdf");
    let (_dir, output, results) = run_auto_rotate(&input);
    assert_eq!(
        results
            .iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 0, DetectionMethod::TextVote),
            (2, 270, DetectionMethod::TextVote),
            (3, 180, DetectionMethod::TextVote),
            (4, 90, DetectionMethod::TextVote),
        ]
    );
    assert!(results.iter().all(|r| r.confidence.is_none()));
    assert_eq!(rotations_of(&output), vec![0, 270, 180, 90]);

    // Cross-check: every output page displays upright (OSD reads 0°).
    if !tesseract_available() {
        eprintln!("SKIPPED OSD cross-check in vector 3: tesseract is missing");
        return;
    }
    for page in 0..4u32 {
        let (orientation, confidence) = osd_orientation_of_render(&output, page)
            .unwrap_or_else(|| panic!("OSD cross-check must answer for output page {}", page + 1));
        assert_eq!(
            orientation, 0,
            "output page {} must display upright, OSD reads {orientation}° (conf {confidence})",
            page + 1
        );
    }
}

#[test]
fn auto_rotate_vector_4_osd() {
    // T-ORG-09 vector 4: scan-4rot.pdf, image-only pages at 0/90/180/
    // 270° → corrected with method osd; p3 (upside down) → 180.
    if !pdfium_available() {
        eprintln!("SKIPPED auto_rotate_vector_4: PDFIUM_LIB is unset or missing");
        return;
    }
    if !tesseract_available() {
        eprintln!("SKIPPED auto_rotate_vector_4: tesseract is missing");
        return;
    }
    let input = fixture("scan-4rot.pdf");
    let (_dir, output, results) = run_auto_rotate(&input);
    assert_eq!(
        results
            .iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 0, DetectionMethod::Osd),
            (2, 270, DetectionMethod::Osd),
            (3, 180, DetectionMethod::Osd),
            (4, 90, DetectionMethod::Osd),
        ]
    );
    for r in &results {
        let c = r.confidence.expect("osd pages carry a confidence");
        assert!(
            c >= 2.0,
            "page {} confidence {c} must clear the 2.0 threshold",
            r.page
        );
    }
    assert_eq!(rotations_of(&output), vec![0, 270, 180, 90]);

    // Cross-check: every output page displays upright.
    for page in 0..4u32 {
        let (orientation, _) = osd_orientation_of_render(&output, page)
            .unwrap_or_else(|| panic!("OSD cross-check must answer for output page {}", page + 1));
        assert_eq!(orientation, 0, "output page {} must display upright", page + 1);
    }
}

#[test]
fn auto_rotate_vector_real_scan_boss_file() {
    // M11c: the boss's real 6-page scan (fixtures/scan-real-boss-6page.pdf,
    // committed with his approval 2026-12-05). Every page displays 90°
    // CW with no text layer, so OSD must answer all 6: rotation 270,
    // method Osd, confidence >= 2.0. This is the regression vector for
    // the 2026-12-05 smoke test, where all 6 pages silently Failed
    // (missing Tesseract) and the job still reported Done.
    if !pdfium_available() {
        eprintln!("SKIPPED real-scan test: PDFIUM_LIB is unset or missing");
        return;
    }
    if !tesseract_available() {
        eprintln!("SKIPPED real-scan test: tesseract is missing");
        return;
    }
    let input = fixture("scan-real-boss-6page.pdf");
    let (_dir, output, results) = run_auto_rotate(&input);
    assert_eq!(
        results
            .iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 270, DetectionMethod::Osd),
            (2, 270, DetectionMethod::Osd),
            (3, 270, DetectionMethod::Osd),
            (4, 270, DetectionMethod::Osd),
            (5, 270, DetectionMethod::Osd),
            (6, 270, DetectionMethod::Osd),
        ]
    );
    for r in &results {
        let c = r.confidence.expect("osd pages carry a confidence");
        assert!(
            c >= 2.0,
            "page {} confidence {c} must clear the 2.0 threshold",
            r.page
        );
    }
    assert_eq!(rotations_of(&output), vec![270, 270, 270, 270, 270, 270]);

    // Cross-check: every output page displays upright (OSD reads 0°).
    for page in 0..6u32 {
        let (orientation, _) = osd_orientation_of_render(&output, page)
            .unwrap_or_else(|| panic!("OSD cross-check must answer for output page {}", page + 1));
        assert_eq!(orientation, 0, "output page {} must display upright", page + 1);
    }
}

#[test]
fn auto_rotate_vector_6_already_upright() {
    // T-ORG-09 vector 6: an already-upright text PDF → every page
    // rotation 0 with method text-vote, output displays identically.
    if !pdfium_available() {
        eprintln!("SKIPPED auto_rotate_vector_6: PDFIUM_LIB is unset or missing");
        return;
    }
    let input = fixture("spike-b-base-3page.pdf");
    let (_dir, output, results) = run_auto_rotate(&input);
    assert_eq!(
        results
            .iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 0, DetectionMethod::TextVote),
            (2, 0, DetectionMethod::TextVote),
            (3, 0, DetectionMethod::TextVote),
        ]
    );
    assert_eq!(rotations_of(&output), vec![0, 0, 0]);
    // Same text in the same order — the output displays identically.
    let doc = Document::load(&output).expect("re-parse output");
    let text = doc.extract_text(&[1, 2, 3]).expect("extract text");
    for m in ["alpha", "bravo", "charlie"] {
        assert!(text.contains(m), "missing marker {m:?}: {text:?}");
    }
}

#[test]
fn auto_rotate_vector_5_damaged_middle_page() {
    // T-ORG-09 vector 5: middle page damaged so it cannot be rendered
    // (huge 14400pt MediaBox — lopdf validates it, PDFium refuses to
    // render it), good pages rotated. The job completes, good pages
    // are corrected, the damaged page is Failed and unchanged.
    if !pdfium_available() {
        eprintln!("SKIPPED auto_rotate_vector_5: PDFIUM_LIB is unset or missing");
        return;
    }
    let dir = tempfile::tempdir().expect("tempdir");
    let input = damaged_middle_fixture(dir.path());
    let (_dir, output, results) = run_auto_rotate(&input);
    assert_eq!(
        results
            .iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 270, DetectionMethod::TextVote),
            (2, 0, DetectionMethod::Failed),
            (3, 90, DetectionMethod::TextVote),
        ]
    );
    assert_eq!(rotations_of(&output), vec![270, 0, 90]);
}

/// Build the vector-5 fixture: text-4rot p2 (displays 90° CW) +
/// a damaged middle page + text-4rot p4 (displays 270° CW).
fn damaged_middle_fixture(dir: &Path) -> PathBuf {
    let base3 = fixture("spike-b-base-3page.pdf");
    let mutated = dir.join("mutated.pdf");
    {
        let mut doc = Document::load(&base3).expect("load base3");
        let pages = doc.get_pages();
        let p2 = pages[&2];
        let content_id = doc
            .get_dictionary(p2)
            .and_then(|d| d.get(b"Contents"))
            .and_then(|o| o.as_reference())
            .expect("p2 contents");
        if let Ok(Object::Stream(s)) = doc.get_object_mut(content_id) {
            // Textless content (still non-empty, so lopdf validation passes).
            s.set_content(b"q Q".to_vec());
        }
        doc.get_dictionary_mut(p2)
            .expect("p2 dict")
            .set(
                b"MediaBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(14400),
                    Object::Integer(14400),
                ]),
            );
        doc.save(&mutated).expect("save mutated");
    }
    let damaged = dir.join("damaged-1page.pdf");
    let cancel = AtomicBool::new(false);
    extract_pages(&mutated, &[2], &damaged, &cancel).expect("extract damaged page");
    assert_eq!(
        pdf_core::open_and_validate(&damaged)
            .expect("damaged page must still validate")
            .page_count,
        1
    );
    let text4 = fixture("text-4rot.pdf");
    let inputs = vec![
        MergeInput {
            path: text4.clone(),
            pages: pdf_core::PageSelection::parse("2").unwrap(),
            rotation: 0,
        },
        MergeInput::all(&damaged),
        MergeInput {
            path: text4,
            pages: pdf_core::PageSelection::parse("4").unwrap(),
            rotation: 0,
        },
    ];
    let out = dir.join("vector5.pdf");
    let mut noop = |_, _| {};
    merge_pdfs_with_options(
        &inputs,
        &MergeOptions::default(),
        &out,
        &mut noop,
        &cancel,
    )
    .expect("build vector-5 fixture");
    out
}

#[test]
fn auto_rotate_missing_tesseract_reports_failed_pages() {
    // No tesseract binary: pages that need OSD report Failed, the job
    // still completes and writes the output unchanged.
    if !pdfium_available() {
        eprintln!("SKIPPED missing-tesseract test: PDFIUM_LIB is unset or missing");
        return;
    }
    let input = fixture("scan-4rot.pdf");
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("out.pdf");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    let ocr = TesseractCli::with_binary("/nonexistent/tesseract-xyz");
    let results = auto_rotate_with_ocr(&input, &output, &ocr, &mut noop, &cancel)
        .expect("job completes even without tesseract");
    assert_eq!(
        results
            .iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 0, DetectionMethod::Failed),
            (2, 0, DetectionMethod::Failed),
            (3, 0, DetectionMethod::Failed),
            (4, 0, DetectionMethod::Failed),
        ]
    );
    assert!(results.iter().all(|r| r.confidence.is_none()));
    assert_eq!(rotations_of(&output), vec![0, 0, 0, 0]);
}

#[test]
fn auto_rotate_tie_leaves_page_unchanged_without_osd() {
    // A page with equal horizontal ("AAAA") and vertical ("BBBB") text
    // ties the vote 4–4: it must stay unchanged with method Unchanged,
    // and OSD must never run for it (U-03: no tie-break invented).
    if !pdfium_available() {
        eprintln!("SKIPPED tie test: PDFIUM_LIB is unset or missing");
        return;
    }
    let dir = tempfile::tempdir().expect("tempdir");
    let input = tie_fixture(dir.path());
    let output = dir.path().join("out.pdf");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    let ocr = RecordingOcr::default();
    let results = auto_rotate_with_ocr(&input, &output, &ocr, &mut noop, &cancel)
        .expect("tie run must complete");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].method, DetectionMethod::Unchanged);
    assert_eq!(results[0].rotation, 0);
    assert_eq!(
        ocr.calls(),
        0,
        "OSD must not run for a tied text vote"
    );
    assert_eq!(rotations_of(&output), vec![0]);
}

/// OSD adapter that records calls and always refuses to answer.
#[derive(Default)]
struct RecordingOcr {
    calls: std::sync::Mutex<usize>,
}

impl RecordingOcr {
    fn calls(&self) -> usize {
        *self.calls.lock().expect("lock calls")
    }
}

impl OcrAdapter for RecordingOcr {
    fn detect_orientation(&self, _image_png: &Path) -> std::result::Result<Option<(u16, f32)>, String> {
        *self.calls.lock().expect("lock calls") += 1;
        Ok(None)
    }
}

/// Build a 1-page PDF whose text is half horizontal ("AAAA") and half
/// vertical ("BBBB"), an exact 4–4 tie for the text vote.
fn tie_fixture(dir: &Path) -> PathBuf {
    let path = dir.join("tie.pdf");
    let mut doc = Document::with_version("1.7");
    let font_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Font".to_vec()));
        d.set(b"Subtype", Object::Name(b"Type1".to_vec()));
        d.set(b"BaseFont", Object::Name(b"Helvetica".to_vec()));
        d.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        d
    }));
    let resources_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        let mut fonts = Dictionary::new();
        fonts.set(b"F1", Object::Reference(font_id));
        d.set(b"Font", Object::Dictionary(fonts));
        d
    }));
    let content = b"BT /F1 24 Tf 1 0 0 1 100 500 Tm (AAAA) Tj ET BT /F1 24 Tf 0 1 -1 0 100 500 Tm (BBBB) Tj ET";
    let content_id = doc.add_object(Object::Stream(lopdf::Stream::new(
        Dictionary::new(),
        content.to_vec(),
    )));
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(b"Kids", Object::Array(vec![]));
        d.set(b"Count", Object::Integer(0));
        d
    }));
    let page_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Page".to_vec()));
        d.set(b"Parent", Object::Reference(pages_id));
        d.set(
            b"MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(612),
                Object::Integer(792),
            ]),
        );
        d.set(b"Resources", Object::Reference(resources_id));
        d.set(b"Contents", Object::Reference(content_id));
        d
    }));
    doc.get_dictionary_mut(pages_id)
        .expect("pages dict")
        .set(b"Kids", Object::Array(vec![Object::Reference(page_id)]));
    doc.get_dictionary_mut(pages_id)
        .expect("pages dict")
        .set(b"Count", Object::Integer(1));
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.save(&path).expect("save tie fixture");
    assert_eq!(
        pdf_core::open_and_validate(&path)
            .expect("tie fixture must validate")
            .page_count,
        1
    );
    path
}

#[test]
fn auto_rotate_skips_non_quarter_turn_stored_rotation() {
    // A page storing /Rotate 45 is unsupported in Auto-Rotate mode:
    // Failed, left unchanged; the other pages are still processed.
    if !pdfium_available() {
        eprintln!("SKIPPED non-quarter-turn test: PDFIUM_LIB is unset or missing");
        return;
    }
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
    let (_dir, output, results) = run_auto_rotate(&input);
    assert_eq!(
        results
            .iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 0, DetectionMethod::TextVote),
            (2, 45, DetectionMethod::Failed),
            (3, 0, DetectionMethod::TextVote),
        ]
    );
    assert_eq!(rotations_of(&output), vec![0, 45, 0]);
}

#[test]
fn auto_rotate_cancel_writes_nothing() {
    let input = fixture("spike-b-base-3page.pdf");
    let dir = tempfile::tempdir().expect("tempdir");
    let output = dir.path().join("out.pdf");
    let cancel = AtomicBool::new(true);
    let mut noop = |_, _| {};
    let err = auto_rotate(&input, &output, &mut noop, &cancel)
        .expect_err("pre-cancelled auto-rotate must fail");
    assert!(
        matches!(err, pdf_core::Error::Cancelled),
        "expected Cancelled, got {err:?}"
    );
    assert!(!output.exists());
}
