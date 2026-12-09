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

//! egui_kittest tests for M9g (options panels): the new panels feed
//! the job runner end to end — Protect/Unlock passwords (including
//! the mismatch refusal), OCR languages, PDF-to-Images resolution,
//! Rotate amount, and the Compress "smaller file" checkbox — and
//! every new panel renders without panic.
//!
//! Panel state is set through the `*_for_test` setters (the same
//! state the panel widgets write); the panels themselves are
//! exercised by rendering them. Needs PDFIUM_LIB pointing at a
//! libpdfium.so (thumbnail / page-count paths) and the SwiftShader
//! ICD for the wgpu render state (see M9e CHANGELOG note).

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use image::GenericImageView;
use pdf_all_in_one_247::app::{PdfApp, Screen};
use tempfile::TempDir;

/// Step the harness until `cond` holds or the timeout expires.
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

fn harness_1280x800() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_accessibility_check(false)
        .build_eframe(|_cc| PdfApp::default())
}

/// Copy a repo fixture into the temp dir and return its new path.
fn copy_fixture(dir: &TempDir, name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(src.exists(), "fixture missing: {}", src.display());
    let dest = dir.path().join(name);
    std::fs::copy(&src, &dest).expect("copy fixture");
    dest
}

/// Fresh app whose output folder and usage file both live in `dir`,
/// on the given tool page with `files` added.
fn tool_with_files(
    harness: &mut Harness<'_, PdfApp>,
    dir: &TempDir,
    tool_id: &'static str,
    files: Vec<PathBuf>,
) {
    harness.step();
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
    app.open_tool(tool_id);
    app.add_paths(tool_id, files);
    harness.step();
}

/// Wait for the run on `tool_id` to produce a result, then return it.
fn wait_result(
    harness: &mut Harness<'_, PdfApp>,
    tool_id: &'static str,
) -> pdf_all_in_one_247::app::JobResult {
    let done = step_until(harness, Duration::from_secs(60), |app| {
        app.result_for(tool_id).is_some()
    });
    assert!(done, "{tool_id} did not finish within 60 s");
    assert!(!harness.state().job_running());
    harness.state().result_for(tool_id).unwrap().clone()
}

#[test]
fn protect_panel_round_trip() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    tool_with_files(&mut harness, &dir, "T-SEC-01", vec![pdf]);
    harness.state_mut().set_protect_options_for_test(
        "panel-test-pw",
        "panel-test-pw",
        "",
        "",
        pdf_core::EncryptionStrength::Aes256,
    );
    assert!(harness.state_mut().start_run(), "protect run must start");
    let result = wait_result(&mut harness, "T-SEC-01");
    assert_eq!(result.output_name, "spike-b-base-3page-protected.pdf");
    assert!(result.path.exists());
    assert!(pdf_core::is_protected(&result.path).unwrap());
}

#[test]
fn protect_mismatched_passwords_refuse() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    tool_with_files(&mut harness, &dir, "T-SEC-01", vec![pdf]);
    harness.state_mut().set_protect_options_for_test(
        "one-password",
        "another-password",
        "",
        "",
        pdf_core::EncryptionStrength::Aes256,
    );
    assert!(
        !harness.state_mut().start_run(),
        "mismatched passwords must refuse the run"
    );
    assert!(!harness.state().job_running());
    assert!(
        harness.state().notice().contains("do not match"),
        "notice must name the mismatch, got: {}",
        harness.state().notice()
    );
    assert!(harness.state().result_for("T-SEC-01").is_none());
}

#[test]
fn protect_empty_password_refuses() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    tool_with_files(&mut harness, &dir, "T-SEC-01", vec![pdf]);
    assert!(
        !harness.state_mut().start_run(),
        "empty password must refuse the run"
    );
    assert!(
        harness.state().notice().contains("Enter a password"),
        "notice must ask for a password, got: {}",
        harness.state().notice()
    );
}

#[test]
fn unlock_panel_round_trip() {
    let dir = TempDir::new().expect("tempdir");
    let plain = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let protected = dir.path().join("protected.pdf");
    {
        let cancel = AtomicBool::new(false);
        let mut progress = |_done: usize, _total: usize| {};
        pdf_core::protect_pdf(
            &plain,
            "panel-test-pw",
            None,
            pdf_core::EncryptionStrength::Aes256,
            &pdf_core::ProtectRestrictions::default(),
            None,
            &protected,
            &mut progress,
            &cancel,
        )
        .expect("protect fixture");
    }
    let mut harness = harness_1280x800();
    tool_with_files(&mut harness, &dir, "T-SEC-02", vec![protected]);
    harness
        .state_mut()
        .set_unlock_password_for_test("panel-test-pw");
    assert!(harness.state_mut().start_run(), "unlock run must start");
    let result = wait_result(&mut harness, "T-SEC-02");
    assert_eq!(result.output_name, "protected-unlocked.pdf");
    assert!(result.path.exists());
    assert!(!pdf_core::is_protected(&result.path).unwrap());
    assert_eq!(result.pages, Some(3));
}

#[test]
fn ocr_panel_renders_and_runs_noop() {
    // The text fixture needs no recognition: the run completes and
    // reports so, proving the language panel feeds the runner.
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    tool_with_files(&mut harness, &dir, "T-OCR-01", vec![pdf]);
    harness
        .state_mut()
        .set_ocr_languages_for_test(vec!["eng".to_string()]);
    assert!(harness.state_mut().start_run(), "ocr run must start");
    let result = wait_result(&mut harness, "T-OCR-01");
    assert_eq!(result.output_name, "spike-b-base-3page-ocr.pdf");
    assert!(result.path.exists());
    assert_eq!(result.pages, Some(3));
}

#[test]
fn compress_smaller_wires_through() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    tool_with_files(&mut harness, &dir, "T-CMP-01", vec![pdf]);
    harness.state_mut().set_compress_smaller_for_test(true);
    assert!(harness.state_mut().start_run(), "compress run must start");
    let result = wait_result(&mut harness, "T-CMP-01");
    assert_eq!(result.output_name, "spike-b-base-3page-compressed.pdf");
    assert!(result.path.exists());
}

#[test]
fn pdf_to_images_dpi_panel() {
    // 300 dpi must flow from the panel into the runner: the JPG
    // comes out 2550x3300 (Letter at 300 dpi), not the 150 dpi
    // default of 1275x1650.
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    tool_with_files(&mut harness, &dir, "T-CFP-01", vec![pdf]);
    harness
        .state_mut()
        .set_pdf_images_options_for_test(300.0, 90);
    assert!(harness.state_mut().start_run(), "pdf to jpg run must start");
    let result = wait_result(&mut harness, "T-CFP-01");
    assert_eq!(result.output_name, "spike-b-base-3page-1.jpg");
    let image = image::open(&result.path).expect("readable as JPG");
    assert_eq!(image.dimensions(), (2550, 3300));
}

#[test]
fn rotate_panel_manual_180() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_1280x800();
    tool_with_files(&mut harness, &dir, "T-ORG-09", vec![pdf]);
    harness
        .state_mut()
        .set_rotate_options_for_test(false, pdf_core::Rotation::HalfTurn);
    assert!(harness.state_mut().start_run(), "rotate run must start");
    let result = wait_result(&mut harness, "T-ORG-09");
    assert_eq!(result.output_name, "spike-b-base-2page-rotated.pdf");
    assert_eq!(result.pages, Some(2));
    // The stored /Rotate must be 180 on both pages.
    let doc = lopdf::Document::load(&result.path).expect("load rotated pdf");
    for (page_no, page_id) in doc.get_pages() {
        let page = doc.get_object(page_id).expect("page object");
        let dict = page.as_dict().expect("page dict");
        let rotate = dict
            .get(b"Rotate")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0);
        assert_eq!(rotate, 180, "page {page_no} /Rotate must be 180");
    }
}

#[test]
fn options_panels_render_without_panic() {
    // Every new M9g panel renders on its tool page (with a file
    // added) without panicking; the screen stays on the tool.
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_1280x800();
    for tool_id in [
        "T-SEC-01", "T-SEC-02", "T-OCR-01", "T-CFP-01", "T-CFP-02", "T-ORG-09", "T-CMP-01",
    ] {
        harness.state_mut().open_tool(tool_id);
        harness.state_mut().add_paths(tool_id, vec![pdf.clone()]);
        harness.step();
        harness.step();
        assert_eq!(
            harness.state().screen(),
            Screen::Tool(tool_id),
            "screen must stay on {tool_id}"
        );
    }
}
