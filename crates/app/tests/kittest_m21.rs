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

//! egui_kittest tests for M21 (boss order 9/12/2026 18:33): the
//! Security/advanced tools — Redact (T-SEC-11), Compare (T-VEW-02),
//! Repair (T-CMP-13), Scan to PDF (T-C2P-35), Edit (T-EDT-01) and
//! Sign (T-EDT-07). Each test drives the options panel and the
//! runner end to end: the panel shows, the run writes a real output,
//! and the output is read back (redacted text gone from the file
//! bytes, compare overlay + report, repaired file opens, scanned
//! image becomes a PDF page, added text present, signature placed).
//! The engine-level proofs (true removal from content streams,
//! visual diff thresholds, xref rebuild / salvage, edit items,
//! signature placement) live in `crates/pdf-core/tests/m21.rs`.
//!
//! The output renders need PDFIUM_LIB pointing at a libpdfium.so,
//! as in the rest of the suite.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use pdf_all_in_one_247::app::PdfApp;
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M21";

fn evidence_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    dir
}

fn harness_800x1000() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([800.0, 1000.0])
        .with_accessibility_check(false)
        .build_eframe(|cc| {
            cc.egui_ctx
                .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            let _report = pdf_all_in_one_247::i18n::install_spike_fonts(&cc.egui_ctx);
            PdfApp::default()
        })
}

fn step_until(
    harness: &mut Harness<'_, PdfApp>,
    timeout: Duration,
    cond: impl Fn(&PdfApp) -> bool,
) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        harness.step();
        if cond(harness.state()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    cond(harness.state())
}

fn copy_fixture(dir: &TempDir, name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(src.exists(), "fixture missing: {}", src.display());
    let dest = dir.path().join(name);
    std::fs::copy(&src, &dest).expect("copy fixture");
    dest
}

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("M21 evidence screenshot saved: {}", path.display());
}

/// Render one output page to a PNG in the evidence dir (needs
/// PDFIUM_LIB, as in the rest of the suite).
fn render_page_png(path: &Path, page_index: u32, name: &str) {
    let bitmap = pdf_core::render::render_page_rgba(path, page_index, 72.0)
        .expect("render output page");
    let image = image::RgbaImage::from_raw(bitmap.width, bitmap.height, bitmap.rgba)
        .expect("bitmap bytes must match width*height*4");
    let out = evidence_dir().join(name);
    image.save(&out).expect("render save must succeed");
    eprintln!("M21 evidence render saved: {}", out.display());
}

/// Extracted text of a PDF output, via the engine's PDF-to-Text.
fn output_text(path: &Path) -> String {
    let dir = path.parent().unwrap().to_path_buf();
    let txt = dir.join("m21-check.txt");
    let mut sink = |_: usize, _: usize| {};
    let cancel = std::sync::atomic::AtomicBool::new(false);
    pdf_core::pdf_to_text(
        path,
        &pdf_core::PageSelection::All,
        &txt,
        &mut sink,
        &cancel,
    )
    .expect("extract output text");
    std::fs::read_to_string(&txt).expect("read extracted text")
}

fn wait_for_result(harness: &mut Harness<'_, PdfApp>, tool_id: &str) {
    let done = step_until(harness, Duration::from_secs(90), |app| {
        app.result_for(tool_id).is_some()
    });
    assert!(done, "result panel did not appear within 90 s");
    assert!(!harness.state().job_running());
}

fn open_tool_with_files(
    harness: &mut Harness<'_, PdfApp>,
    dir: &TempDir,
    tool_id: &'static str,
    files: Vec<PathBuf>,
) {
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool(tool_id);
        app.add_paths(tool_id, files);
    }
    harness.step();
    harness.step();
}

/// M21 Redact (T-SEC-11): search for "delta" in the 2-page
/// fixture, run, and the word is gone from the output — from the
/// extracted text AND from the raw file bytes (true removal, not a
/// black cover).
#[test]
fn redact_search_run_removes_text() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-SEC-11", vec![pdf.clone()]);
    harness.state_mut().set_redact_options_for_test(
        pdf_core::RedactOptions {
            search_text: "delta".to_string(),
            ..Default::default()
        },
    );
    harness.step();
    harness.step();
    save_shot(&mut harness, "m21-redact-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-SEC-11").is_none(),
        "Run must be enabled with a search term"
    );
    assert!(harness.state_mut().start_run(), "redact run must start");
    wait_for_result(&mut harness, "T-SEC-11");
    let out = dir.path().join("spike-b-base-2page-redacted.pdf");
    assert!(out.exists(), "redacted output missing: {}", out.display());
    assert!(
        !output_text(&out).contains("delta"),
        "redacted text must not survive in the extracted text"
    );
    let raw = std::fs::read(&out).unwrap();
    assert!(
        !raw.windows(5).any(|w| w == b"delta"),
        "redacted text must not survive in the file bytes"
    );
    render_page_png(&out, 0, "m21-redact-output.png");
}

/// M21 Redact: with nothing to redact, Run stays blocked and the
/// reason names the missing work.
#[test]
fn redact_blocked_with_no_work() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-SEC-11", vec![pdf.clone()]);
    let reason = harness
        .state()
        .options_ready_for_test("T-SEC-11")
        .expect("Run must be blocked with nothing to redact");
    assert!(reason.contains("redact"), "reason: {reason}");
    assert!(!harness.state_mut().start_run(), "run must refuse");
}

/// M21 Compare (T-VEW-02): 2-page vs 3-page fixture, overlay mode.
/// Two outputs: the overlay PDF and the plain-text report, and the
/// report names the differing pages.
#[test]
fn compare_run_writes_overlay_and_report() {
    let dir = TempDir::new().expect("tempdir");
    let old = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let new = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-VEW-02", vec![old, new]);
    harness.state_mut().set_compare_options_for_test(
        pdf_core::CompareOptions {
            mode: pdf_core::CompareMode::Overlay,
            sensitivity: 50,
        },
    );
    harness.step();
    harness.step();
    save_shot(&mut harness, "m21-compare-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-VEW-02").is_none(),
        "Run must be enabled with two files"
    );
    assert!(harness.state_mut().start_run(), "compare run must start");
    wait_for_result(&mut harness, "T-VEW-02");
    let overlay = dir.path().join("spike-b-base-2page-compare.pdf");
    let report = dir.path().join("spike-b-base-2page-compare-report.txt");
    assert!(overlay.exists(), "overlay missing: {}", overlay.display());
    assert!(report.exists(), "report missing: {}", report.display());
    let report_text = std::fs::read_to_string(&report).unwrap();
    assert!(
        report_text.contains("PDF comparison report"),
        "report must carry its heading"
    );
    assert!(
        report_text.contains("different"),
        "report must name the differing pages: {report_text}"
    );
    let info = pdf_core::open_and_validate(&overlay).expect("overlay must open");
    assert!(info.page_count >= 1, "overlay must have pages");
    render_page_png(&overlay, 0, "m21-compare-overlay.png");
}

/// M21 Repair (T-CMP-13): the broken-xref fixture runs with no
/// options and the output opens again.
#[test]
fn repair_run_recovers_broken_xref() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-broken-xref.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-CMP-13", vec![pdf.clone()]);
    save_shot(&mut harness, "m21-repair-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-CMP-13").is_none(),
        "Repair never blocks on options"
    );
    assert!(harness.state_mut().start_run(), "repair run must start");
    wait_for_result(&mut harness, "T-CMP-13");
    let out = dir.path().join("spike-b-broken-xref-repaired.pdf");
    assert!(out.exists(), "repaired output missing: {}", out.display());
    let info = pdf_core::open_and_validate(&out).expect("repaired file must open");
    assert!(info.page_count >= 1, "repaired file must have pages");
}

/// M21 Scan to PDF (T-C2P-35): a generated PNG becomes a one-page
/// A4 PDF. The panel carries the honest hardware note (no WIA/TWAIN
/// scanner in this version).
#[test]
fn scan_run_turns_image_into_pdf() {
    let dir = TempDir::new().expect("tempdir");
    let png = dir.path().join("scan-input.png");
    let img = image::RgbaImage::from_pixel(200, 100, image::Rgba([200, 30, 30, 255]));
    img.save(&png).expect("write test png");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-C2P-35", vec![png]);
    harness
        .state_mut()
        .set_scan_options_for_test(pdf_core::ImagesPageSize::A4);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m21-scan-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-C2P-35").is_none(),
        "Run must be enabled with an image"
    );
    assert!(harness.state_mut().start_run(), "scan run must start");
    wait_for_result(&mut harness, "T-C2P-35");
    let out = dir.path().join("scan-input-scan.pdf");
    assert!(out.exists(), "scan output missing: {}", out.display());
    let info = pdf_core::open_and_validate(&out).expect("scan output must open");
    assert_eq!(info.page_count, 1, "one image makes one page");
    render_page_png(&out, 0, "m21-scan-output.png");
}

/// M21 Edit (T-EDT-01): add a text item, run, and the added text
/// is in the output while the original text is untouched.
#[test]
fn edit_text_run_adds_text() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-EDT-01", vec![pdf.clone()]);
    harness.state_mut().set_edit_options_for_test(
        pdf_core::EditOptions {
            items: vec![pdf_core::EditItem::Text {
                page: 1,
                x_mm: 20.0,
                y_mm: 20.0,
                text: "M21 edit".to_string(),
                font: "Helvetica".to_string(),
                size_pt: 12.0,
                color: (0.0, 0.0, 0.0),
            }],
            form_values: Vec::new(),
        },
    );
    harness.step();
    harness.step();
    save_shot(&mut harness, "m21-edit-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-EDT-01").is_none(),
        "Run must be enabled with an item"
    );
    assert!(harness.state_mut().start_run(), "edit run must start");
    wait_for_result(&mut harness, "T-EDT-01");
    let out = dir.path().join("spike-b-base-2page-edited.pdf");
    assert!(out.exists(), "edited output missing: {}", out.display());
    let text = output_text(&out);
    assert!(text.contains("M21 edit"), "added text must be present");
    assert!(
        text.contains("delta"),
        "original text must survive the edit"
    );
    render_page_png(&out, 0, "m21-edit-output.png");
}

/// M21 Edit: with nothing to add, Run stays blocked.
#[test]
fn edit_blocked_with_no_work() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-EDT-01", vec![pdf.clone()]);
    assert!(
        harness
            .state()
            .options_ready_for_test("T-EDT-01")
            .is_some(),
        "Run must be blocked with nothing to add"
    );
    assert!(!harness.state_mut().start_run(), "run must refuse");
}

/// M21 Sign (T-EDT-07): a typed signature plus a Name field, run,
/// and the output opens with the signature rendered on page 1.
#[test]
fn sign_typed_run_places_signature() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-EDT-07", vec![pdf.clone()]);
    harness.state_mut().set_sign_options_for_test(
        pdf_core::SignOptions {
            signature: Some(pdf_core::SignaturePlacement {
                page: 1,
                x_mm: 20.0,
                y_mm: 20.0,
                width_mm: 60.0,
                kind: pdf_core::SignatureKind::Typed {
                    text: "Se Nguyen".to_string(),
                    font: pdf_core::SignatureFont::Script,
                },
                color: (0.0, 0.0, 0.0),
            }),
            fields: vec![pdf_core::SignField {
                kind: pdf_core::SignFieldKind::Name,
                page: 1,
                x_mm: 20.0,
                y_mm: 40.0,
                width_mm: 60.0,
                text: "Se Nguyen".to_string(),
            }],
        },
    );
    harness.step();
    harness.step();
    save_shot(&mut harness, "m21-sign-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-EDT-07").is_none(),
        "Run must be enabled with a signature"
    );
    assert!(harness.state_mut().start_run(), "sign run must start");
    wait_for_result(&mut harness, "T-EDT-07");
    let out = dir.path().join("spike-b-base-2page-signed.pdf");
    assert!(out.exists(), "signed output missing: {}", out.display());
    let text = output_text(&out);
    assert!(
        text.contains("Se Nguyen"),
        "signature text must be in the output"
    );
    render_page_png(&out, 0, "m21-sign-output.png");
}

/// M21 Sign: with no signature and no fields, Run stays blocked.
#[test]
fn sign_blocked_with_no_work() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-EDT-07", vec![pdf.clone()]);
    assert!(
        harness
            .state()
            .options_ready_for_test("T-EDT-07")
            .is_some(),
        "Run must be blocked with nothing to place"
    );
    assert!(!harness.state_mut().start_run(), "run must refuse");
}
