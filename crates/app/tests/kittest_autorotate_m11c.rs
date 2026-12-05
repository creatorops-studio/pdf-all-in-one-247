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

//! egui_kittest for the M11c Auto-Rotate results table (C5b).
//!
//! Run Auto-Rotate on the text and scan 4-rotation fixtures and
//! assert the result panel shows a table with one row per page
//! holding the right values — both in the app state (the rows the
//! table renders) and in the rendered widget tree (exact cell
//! labels). Needs PDFIUM_LIB (page render / text angles) and
//! tesseract on PATH (OSD for the scan fixture); without them the
//! tests print SKIPPED and pass, like the pdf-core vectors.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen};
use pdf_core::DetectionMethod;
use tempfile::TempDir;

/// Step the harness until `cond` holds or the timeout expires.
/// The fake job needs real time, so sleep between steps.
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

fn tesseract_available() -> bool {
    std::process::Command::new("tesseract")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Open Rotate, pick Auto-Rotate, add one fixture, run, wait for the
/// result. Returns the temp dir (kept alive by the caller) and the
/// harness with the finished run.
fn run_auto_rotate(fixture: &str) -> (TempDir, Harness<'static, PdfApp>) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.state_mut().open_tool("T-ORG-09");
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-09"));
    harness
        .state_mut()
        .set_rotate_options_for_test(true, pdf_core::Rotation::Cw90);
    let input = copy_fixture(&dir, fixture);
    harness.state_mut().add_paths("T-ORG-09", vec![input]);
    harness.step();
    assert!(
        harness.state_mut().start_run(),
        "Auto-Rotate run must start"
    );
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-09").is_some()
    });
    assert!(done, "result panel did not appear within 60 s");
    assert!(!harness.state().job_running());
    (dir, harness)
}

#[test]
fn autorotate_table_text_4rot_shows_four_rows() {
    // Text vote answers all 4 pages (0/270/180/90, no confidence):
    // the table must show 4 rows with those exact values.
    if !tesseract_available() {
        eprintln!("SKIPPED autorotate table (text): tesseract is missing");
        return;
    }
    if std::env::var("PDFIUM_LIB").is_err() {
        eprintln!("SKIPPED autorotate table (text): PDFIUM_LIB is unset");
        return;
    }
    let (_dir, mut harness) = run_auto_rotate("text-4rot.pdf");
    let result = harness.state().result_for("T-ORG-09").unwrap().clone();
    assert_eq!(result.output_name, "text-4rot-rotated.pdf");
    assert!(result.path.exists());
    let rows = result
        .rotation_results
        .expect("Auto-Rotate must carry rotation rows");
    assert_eq!(
        rows.iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 0, DetectionMethod::TextVote),
            (2, 270, DetectionMethod::TextVote),
            (3, 180, DetectionMethod::TextVote),
            (4, 90, DetectionMethod::TextVote),
        ]
    );
    assert!(rows.iter().all(|r| r.confidence.is_none()));

    // The rendered table: heading + one exact cell label per value.
    harness.step();
    assert!(
        harness.query_by_label_contains("Rotation results").is_some(),
        "results table heading not found"
    );
    assert_eq!(
        harness.query_all_by_label("text-vote").count(),
        4,
        "expected 4 text-vote method cells"
    );
    assert_eq!(harness.query_all_by_label("0°").count(), 1);
    assert_eq!(harness.query_all_by_label("270°").count(), 1);
    assert_eq!(harness.query_all_by_label("180°").count(), 1);
    assert_eq!(harness.query_all_by_label("90°").count(), 1);
    // "—" is the confidence cell for every text-vote row (U-20: no
    // number is invented). The result line also contains "—", but as
    // part of a longer label, so the exact match counts only cells.
    assert_eq!(
        harness.query_all_by_label("—").count(),
        4,
        "expected 4 confidence cells showing —"
    );
}

#[test]
fn autorotate_table_scan_4rot_shows_osd_rows() {
    // OSD answers all 4 image-only pages (0/270/180/90) with a
    // confidence each: the table must show 4 osd rows.
    if !tesseract_available() {
        eprintln!("SKIPPED autorotate table (scan): tesseract is missing");
        return;
    }
    if std::env::var("PDFIUM_LIB").is_err() {
        eprintln!("SKIPPED autorotate table (scan): PDFIUM_LIB is unset");
        return;
    }
    let (_dir, mut harness) = run_auto_rotate("scan-4rot.pdf");
    let result = harness.state().result_for("T-ORG-09").unwrap().clone();
    assert_eq!(result.output_name, "scan-4rot-rotated.pdf");
    assert!(result.path.exists());
    let rows = result
        .rotation_results
        .expect("Auto-Rotate must carry rotation rows");
    assert_eq!(
        rows.iter()
            .map(|r| (r.page, r.rotation, r.method))
            .collect::<Vec<_>>(),
        vec![
            (1, 0, DetectionMethod::Osd),
            (2, 270, DetectionMethod::Osd),
            (3, 180, DetectionMethod::Osd),
            (4, 90, DetectionMethod::Osd),
        ]
    );
    for r in &rows {
        let c = r.confidence.expect("osd rows carry a confidence");
        assert!(c >= 2.0, "page {} confidence {c} must clear 2.0", r.page);
    }
    // No page failed or went undetermined, so the notice stays the
    // plain Done line (A4 adds nothing).
    assert_eq!(
        harness.state().notice(),
        "Done — your file is ready below."
    );

    harness.step();
    assert!(
        harness.query_by_label_contains("Rotation results").is_some(),
        "results table heading not found"
    );
    assert_eq!(
        harness.query_all_by_label("osd").count(),
        4,
        "expected 4 osd method cells"
    );
    assert_eq!(harness.query_all_by_label("0°").count(), 1);
    assert_eq!(harness.query_all_by_label("270°").count(), 1);
    assert_eq!(harness.query_all_by_label("180°").count(), 1);
    assert_eq!(harness.query_all_by_label("90°").count(), 1);
}
