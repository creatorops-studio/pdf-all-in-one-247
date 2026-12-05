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

//! egui_kittest for the M11e merged batch Auto-Rotate table.
//!
//! Boss decision 2026-12-05: a batch run shows ONE merged table
//! with a File column (Page | File | Final angle | Confidence |
//! Method) — one row per page of every file — instead of only the
//! first file's table. Each file's rows sit under a clickable group
//! header that collapses them; a single-file run keeps the old
//! 4-column table exactly as before (M11c).
//!
//! Run Auto-Rotate on both 4-rotation fixtures at once and assert
//! the result carries and renders all 8 rows. Needs PDFIUM_LIB and
//! tesseract on PATH (OSD for the scan fixture); without them the
//! tests print SKIPPED and pass, like the pdf-core vectors.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen};
use pdf_core::DetectionMethod;
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M11e-M11f";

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

fn prereqs_ok(tag: &str) -> bool {
    if !tesseract_available() {
        eprintln!("SKIPPED autorotate merged table ({tag}): tesseract is missing");
        return false;
    }
    if std::env::var("PDFIUM_LIB").is_err() {
        eprintln!("SKIPPED autorotate merged table ({tag}): PDFIUM_LIB is unset");
        return false;
    }
    true
}

/// Open Rotate, pick Auto-Rotate, add `fixtures`, run, wait for the
/// result. Returns the temp dir (kept alive by the caller) and the
/// harness with the finished run.
fn run_auto_rotate(fixtures: &[&str]) -> (TempDir, Harness<'static, PdfApp>) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.state_mut().open_tool("T-ORG-09");
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-09"));
    harness
        .state_mut()
        .set_rotate_options_for_test(true, pdf_core::Rotation::Cw90);
    let inputs: Vec<PathBuf> = fixtures.iter().map(|f| copy_fixture(&dir, f)).collect();
    harness.state_mut().add_paths("T-ORG-09", inputs);
    harness.step();
    assert!(
        harness.state_mut().start_run(),
        "Auto-Rotate run must start"
    );
    // A batch costs two single runs (OSD on the scan file dominates).
    let done = step_until(&mut harness, Duration::from_secs(120), |app| {
        app.result_for("T-ORG-09").is_some()
    });
    assert!(done, "result panel did not appear within 120 s");
    assert!(!harness.state().job_running());
    (dir, harness)
}

fn scroll_down(harness: &mut Harness<'_, PdfApp>, steps: usize) {
    for _ in 0..steps {
        harness.event(egui::Event::PointerMoved(egui::pos2(640.0, 400.0)));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -300.0),
            modifiers: egui::Modifiers::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        harness.step();
    }
}

#[test]
fn autorotate_merged_table_batch_carries_all_rows() {
    // Batch state: one group per file, 4 rows each, in run order,
    // with the right values — and the old single-file field still
    // holds the first file's rows, so old callers keep working.
    if !prereqs_ok("batch state") {
        return;
    }
    let (_dir, harness) = run_auto_rotate(&["text-4rot.pdf", "scan-4rot.pdf"]);
    let result = harness.state().result_for("T-ORG-09").unwrap().clone();
    assert_eq!(result.output_name, "text-4rot-rotated.pdf");
    assert!(result.path.exists());
    assert_eq!(
        harness.state().notice(),
        "Done — 2 files are ready below."
    );
    let groups = result
        .rotation_by_file
        .expect("batch Auto-Rotate must carry per-file rotation rows");
    assert_eq!(groups.len(), 2, "expected one group per input file");
    assert_eq!(groups[0].0, "text-4rot-rotated.pdf");
    assert_eq!(groups[1].0, "scan-4rot-rotated.pdf");
    assert_eq!(
        groups[0]
            .1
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
    assert_eq!(
        groups[1]
            .1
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
    assert!(groups[0].1.iter().all(|r| r.confidence.is_none()));
    for r in &groups[1].1 {
        let c = r.confidence.expect("osd rows carry a confidence");
        assert!(c >= 2.0, "page {} confidence {c} must clear 2.0", r.page);
    }
    // Total rows across the batch: 8, not the 4 the old table showed.
    assert_eq!(
        groups.iter().map(|(_, rows)| rows.len()).sum::<usize>(),
        8
    );
    // The legacy first-file field is unchanged (single-file path).
    let first = result
        .rotation_results
        .expect("first file rows must still be carried");
    assert_eq!(first.len(), 4);
    assert!(first.iter().all(|r| r.method == DetectionMethod::TextVote));
}

#[test]
fn autorotate_merged_table_batch_renders_eight_rows() {
    // Rendered merged table: File column header, both file names as
    // row cells, 8 data rows (each angle twice, 4 text-vote + 4 osd).
    if !prereqs_ok("batch render") {
        return;
    }
    let (_dir, mut harness) = run_auto_rotate(&["text-4rot.pdf", "scan-4rot.pdf"]);
    harness.step();
    assert!(
        harness.query_by_label_contains("Rotation results").is_some(),
        "results table heading not found"
    );
    assert!(
        harness.query_by_label("File").is_some(),
        "merged table must have a File column header"
    );
    // File cells: one per data row (4 per file). The group headers
    // are buttons with the same text, so count exact labels: 4 rows
    // + 1 header button per file = 5 each.
    assert_eq!(
        harness.query_all_by_label("text-4rot-rotated.pdf").count(),
        5,
        "expected 4 text file cells + 1 group header"
    );
    assert_eq!(
        harness.query_all_by_label("scan-4rot-rotated.pdf").count(),
        5,
        "expected 4 scan file cells + 1 group header"
    );
    assert_eq!(
        harness.query_all_by_label("text-vote").count(),
        4,
        "expected 4 text-vote method cells"
    );
    assert_eq!(
        harness.query_all_by_label("osd").count(),
        4,
        "expected 4 osd method cells"
    );
    // Each angle appears once per file, so twice in the merged table.
    assert_eq!(harness.query_all_by_label("0°").count(), 2);
    assert_eq!(harness.query_all_by_label("270°").count(), 2);
    assert_eq!(harness.query_all_by_label("180°").count(), 2);
    assert_eq!(harness.query_all_by_label("90°").count(), 2);
    assert_eq!(
        harness.query_all_by_label("—").count(),
        4,
        "expected 4 confidence cells showing — (text-vote rows)"
    );
}

/// Click the topmost exact match for `label`. The group header
/// button sits above its file's row cells, and the result line is a
/// longer label, so the exact-match set is the header button + the
/// row cells. Uses the accesskit Click action, not a pointer click:
/// the result panel sits below the fold at 1280x800, and a pointer
/// click at an off-viewport rect lands on whatever is on screen
/// there instead of the button.
fn click_topmost(harness: &mut Harness<'_, PdfApp>, label: &str) {
    let mut nodes: Vec<_> = harness.query_all_by_label(label).collect();
    assert!(!nodes.is_empty(), "no node with label {label}");
    nodes.sort_by(|a, b| {
        a.rect()
            .center()
            .y
            .partial_cmp(&b.rect().center().y)
            .unwrap()
    });
    nodes.into_iter().next().unwrap().click_accesskit();
    harness.step();
    harness.step();
}

#[test]
fn autorotate_merged_table_collapse_and_expand() {
    // Clicking a file's group header (the file-name button, the
    // topmost exact match — the result line is a longer label, so
    // the exact match set is the header button + the 4 row cells)
    // hides that file's rows and shows "(N pages hidden)"; clicking
    // again brings them back. The other file's rows stay visible.
    if !prereqs_ok("collapse") {
        return;
    }
    let (_dir, mut harness) = run_auto_rotate(&["text-4rot.pdf", "scan-4rot.pdf"]);
    harness.step();

    // Collapse the text file.
    click_topmost(&mut harness, "text-4rot-rotated.pdf");
    assert_eq!(
        harness.query_all_by_label("text-4rot-rotated.pdf").count(),
        0,
        "collapsed file must show no row cells"
    );
    assert!(
        harness
            .query_by_label_contains("text-4rot-rotated.pdf (4 pages hidden)")
            .is_some(),
        "collapsed header must note the hidden pages"
    );
    assert_eq!(
        harness.query_all_by_label("text-vote").count(),
        0,
        "collapsed file's rows must be hidden"
    );
    assert_eq!(
        harness.query_all_by_label("osd").count(),
        4,
        "the other file's rows must stay visible"
    );
    assert_eq!(
        harness.query_all_by_label("scan-4rot-rotated.pdf").count(),
        5,
        "the other file's header + rows must stay visible"
    );

    // Expand it again via the same header (now the "(4 pages
    // hidden)" button — the only exact match for that label).
    click_topmost(&mut harness, "text-4rot-rotated.pdf (4 pages hidden)");
    assert_eq!(
        harness.query_all_by_label("text-vote").count(),
        4,
        "re-expanded file's rows must come back"
    );
    assert_eq!(
        harness.query_all_by_label("text-4rot-rotated.pdf").count(),
        5,
        "re-expanded file's header + rows must be back"
    );
}

#[test]
fn autorotate_single_file_table_unchanged() {
    // Single-file behaviour must not change: one group, the old
    // 4-column table, no File column header.
    if !prereqs_ok("single file") {
        return;
    }
    let (_dir, mut harness) = run_auto_rotate(&["text-4rot.pdf"]);
    let result = harness.state().result_for("T-ORG-09").unwrap().clone();
    let groups = result
        .rotation_by_file
        .expect("single-file run must still carry per-file rows");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].0, "text-4rot-rotated.pdf");
    assert_eq!(groups[0].1.len(), 4);
    assert_eq!(
        harness.state().notice(),
        "Done — your file is ready below."
    );

    harness.step();
    assert!(
        harness.query_by_label_contains("Rotation results").is_some(),
        "results table heading not found"
    );
    assert!(
        harness.query_by_label("File").is_none(),
        "single-file table must not gain a File column"
    );
    assert_eq!(
        harness.query_all_by_label("text-vote").count(),
        4,
        "expected 4 text-vote method cells"
    );
    assert_eq!(harness.query_all_by_label("—").count(), 4);
}

#[test]
fn evidence_screenshot_batch_merged_en() {
    // Screenshot evidence (English, 1280x800): the merged batch
    // table with both files' rows, saved to
    // ~/workspace/your_files/PDF-M11-test-evidence/M11e-M11f/.
    if !prereqs_ok("screenshot") {
        return;
    }
    let (_dir, mut harness) = run_auto_rotate(&["text-4rot.pdf", "scan-4rot.pdf"]);
    harness.step();
    // The result panel sits below the fold: scroll it into view.
    scroll_down(&mut harness, 10);
    assert!(
        harness.query_by_label("File").is_some(),
        "merged table must be rendered before the screenshot"
    );
    let image = harness.render().expect("kittest render must succeed");
    assert_eq!(image.width(), 1280);
    assert_eq!(image.height(), 800);
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    let path = dir.join("batch-merged-en.png");
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("evidence screenshot saved: {}", path.display());
}
