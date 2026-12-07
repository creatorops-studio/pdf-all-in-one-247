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

//! egui_kittest tests for the M12 fix (C6 FAIL, 7/12/2026): "Images to
//! PDF" (T-C2P-11) refused every image because `accepted_extensions`
//! only matched T-C2P-04, and the refusal notice was cleared before
//! the user could see it. These tests drive `add_paths` on the real
//! app state: images are accepted, PDFs are refused with a visible
//! notice, and a later successful add clears the stale notice.

use std::path::PathBuf;

use egui_kittest::Harness;
use pdf_all_in_one_247::app::PdfApp;
use tempfile::TempDir;

/// A minimal 1x1 transparent PNG (67 bytes). `add_paths` never parses
/// the content — only the extension and the file size matter — but a
/// real PNG header keeps the metadata worker's failure mode honest
/// (page count fails for a non-PDF, which the app already tolerates).
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
    0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
    0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
    0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
    0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn harness_1280x800() -> Harness<'static, PdfApp> {
    // Accessibility check off, as in kittest_m7.rs: the prototype's
    // small text buttons and bare text fields have no accessible names
    // yet (spec §9.2 gap, recorded in docs/spike-e-egui-proto.md).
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

/// Write `bytes` into the temp dir under `name` and return its path.
fn write_file(dir: &TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let dest = dir.path().join(name);
    std::fs::write(&dest, bytes).expect("write test file");
    dest
}

/// Open `tool_id` on a fresh app whose output folder and usage file
/// both live in `dir` (same hermetic pattern as kittest_m7.rs).
fn open_tool(harness: &mut Harness<'_, PdfApp>, dir: &TempDir, tool_id: &'static str) {
    harness.step();
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
    app.open_tool(tool_id);
    harness.step();
}

/// C6 repro, fixed: "Images to PDF" accepts PNG + JPG files.
#[test]
fn images_to_pdf_accepts_images() {
    let dir = TempDir::new().expect("tempdir");
    let png = write_file(&dir, "photo-1.png", TINY_PNG);
    let jpg = write_file(&dir, "photo-2.jpg", TINY_PNG);
    let mut harness = harness_1280x800();
    open_tool(&mut harness, &dir, "T-C2P-11");
    harness.state_mut().add_paths("T-C2P-11", vec![png, jpg]);
    harness.step();
    assert_eq!(harness.state().files_for("T-C2P-11").len(), 2);
    assert!(
        harness.state().notice().is_empty(),
        "successful add must leave no notice, got: {}",
        harness.state().notice()
    );
}

/// C6 repro, exact failure: a PDF dropped on "Images to PDF" is
/// refused and the refusal notice stays visible (before the fix the
/// notice was cleared at the end of `add_paths`, so the user only
/// saw "0 files added" with no explanation).
#[test]
fn images_to_pdf_rejects_pdf_and_keeps_notice() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_1280x800();
    open_tool(&mut harness, &dir, "T-C2P-11");
    harness.state_mut().add_paths("T-C2P-11", vec![pdf]);
    harness.step();
    assert_eq!(
        harness.state().files_for("T-C2P-11").len(),
        0,
        "a PDF must not be added to Images to PDF"
    );
    let notice = harness.state().notice().to_string();
    assert!(
        !notice.is_empty(),
        "the refusal notice must survive add_paths"
    );
    assert!(
        notice.contains("spike-b-base-2page.pdf"),
        "the notice must name the refused file, got: {notice}"
    );
}

/// A later successful add clears the stale refusal notice.
#[test]
fn successful_add_clears_stale_refusal_notice() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let png = write_file(&dir, "photo-1.png", TINY_PNG);
    let mut harness = harness_1280x800();
    open_tool(&mut harness, &dir, "T-C2P-11");
    harness.state_mut().add_paths("T-C2P-11", vec![pdf]);
    harness.step();
    assert!(!harness.state().notice().is_empty());
    harness.state_mut().add_paths("T-C2P-11", vec![png]);
    harness.step();
    assert_eq!(harness.state().files_for("T-C2P-11").len(), 1);
    assert!(
        harness.state().notice().is_empty(),
        "a successful add must clear the stale refusal notice, got: {}",
        harness.state().notice()
    );
}

/// The mirror case: a PDF-only tool still refuses images, with a
/// visible notice — the registry-driven check must not open the
/// floodgates for every tool.
#[test]
fn pdf_tool_rejects_image_and_keeps_notice() {
    let dir = TempDir::new().expect("tempdir");
    let png = write_file(&dir, "photo-1.png", TINY_PNG);
    let mut harness = harness_1280x800();
    open_tool(&mut harness, &dir, "T-ORG-01");
    harness.state_mut().add_paths("T-ORG-01", vec![png]);
    harness.step();
    assert_eq!(
        harness.state().files_for("T-ORG-01").len(),
        0,
        "an image must not be added to Merge"
    );
    let notice = harness.state().notice().to_string();
    assert!(
        !notice.is_empty(),
        "the refusal notice must survive add_paths"
    );
    assert!(
        notice.contains("photo-1.png"),
        "the notice must name the refused file, got: {notice}"
    );
}
