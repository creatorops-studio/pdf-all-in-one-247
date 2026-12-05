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

//! egui_kittest for the M11c A3 preflight at UI level.
//!
//! With Tesseract hidden (`TESSERACT_BIN` pointing at a nonexistent
//! path), opening Rotate in Auto mode must warn on the page itself
//! and refuse the Run — no job starts, no output file is written.
//! This file holds exactly ONE test, so the override cannot leak
//! into another test in the same process (the binary exits with it).

use std::path::PathBuf;

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen};
use tempfile::TempDir;

fn harness_1280x800() -> Harness<'static, PdfApp> {
    // Accessibility check off: the prototype's small text buttons
    // ("x", "^"/"v") and bare text fields have no accessible names yet.
    // That is a spec §9.2 gap, recorded in docs/spike-e-egui-proto.md —
    // not something to hide by turning the check off silently.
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

/// Point a fresh app at a temp usage file and a temp output folder, so
/// the test is hermetic (never the real usage file, never the repo
/// fixtures directory as an output folder).
fn use_temp_state(harness: &mut Harness<'_, PdfApp>, dir: &TempDir) {
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
}

#[test]
fn autorotate_without_tesseract_is_blocked_before_run() {
    // Hide the engine for this process. No restore: this is the
    // only test in this binary.
    //
    // SAFETY (edition 2024 marks env mutation unsafe): the override
    // is set once, before any app code runs, and the process exits
    // with the test — nothing else can observe it mid-flight.
    unsafe { std::env::set_var("TESSERACT_BIN", "/nonexistent/tesseract-xyz") };

    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.state_mut().open_tool("T-ORG-09");
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-09"));
    harness
        .state_mut()
        .set_rotate_options_for_test(true, pdf_core::Rotation::Cw90);
    let input = copy_fixture(&dir, "scan-4rot.pdf");
    harness.state_mut().add_paths("T-ORG-09", vec![input]);
    harness.step();

    // The Run is refused before any job starts, with the missing
    // engine named in the notice.
    assert!(
        !harness.state_mut().start_run(),
        "Auto-Rotate without Tesseract must not start"
    );
    assert!(!harness.state().job_running());
    assert!(
        harness.state().notice().contains("Tesseract"),
        "notice must name the missing engine, got: {}",
        harness.state().notice()
    );
    assert!(harness.state().result_for("T-ORG-09").is_none());
    assert!(
        !dir.path().join("scan-4rot-rotated.pdf").exists(),
        "no output file may be written"
    );

    // The warning is visible on the page itself (options panel and
    // notice area both carry the message).
    harness.step();
    assert!(
        harness
            .query_all_by_label_contains("Tesseract is missing")
            .count()
            >= 1,
        "options-panel warning not found"
    );
}
