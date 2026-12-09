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

//! egui_kittest tests for M18 (boss order 9/12/2026 13:56):
//! Compress quality levels + target size (T-CMP-01), Merge per-file
//! page selections + per-file rotation (T-ORG-01), Rotate per-page
//! angles (T-ORG-09), PDF to JPG page selection + extract mode
//! (T-CFP-01), Protect's seven restrictions really denying (T-SEC-01,
//! proved by reading the /P value back), and workflow chaining
//! (the output carried to the next tool without re-uploading).
//! The engine-level proofs live in `crates/pdf-core/tests/*_m18.rs`;
//! these tests drive the panels and the runner end to end.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{CompressModeUi, PdfApp};
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M18";

fn evidence_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    dir
}

fn harness_800x500() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([800.0, 500.0])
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

fn copy_fixture_as(dir: &TempDir, name: &str, as_name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(src.exists(), "fixture missing: {}", src.display());
    let dest = dir.path().join(as_name);
    std::fs::copy(&src, &dest).expect("copy fixture");
    dest
}

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("M18 evidence screenshot saved: {}", path.display());
}

/// Scroll the tool page down so the panel / result below the fold
/// at 800x500 is visible (M16/M17 shape).
fn scroll_down(harness: &mut Harness<'_, PdfApp>, steps: usize) {
    for _ in 0..steps {
        harness.event(egui::Event::PointerMoved(egui::pos2(300.0, 250.0)));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -300.0),
            modifiers: egui::Modifiers::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        harness.step();
    }
    // M21: let the scroll animation settle before the caller queries
    // or clicks below the fold — the chaining test flaked when the
    // Protect button moved between query and click.
    for _ in 0..4 {
        harness.step();
    }
}

fn page_count(path: &PathBuf) -> usize {
    pdf_core::open_and_validate(path)
        .expect("output must open")
        .page_count
}

/// Stored /Rotate per page (0 when the page carries none), read
/// back with lopdf — the same read-back the Protect proof uses for
/// /P, so a rotation the engine claims is checked on disk.
fn page_rotations(path: &Path) -> Vec<i64> {
    let doc = lopdf::Document::load(path).expect("load output");
    let pages = doc.get_pages();
    let mut out = Vec::with_capacity(pages.len());
    for n in 1..=pages.len() as u32 {
        let id = pages[&n];
        let page = doc.get_object(id).unwrap().as_dict().unwrap();
        out.push(page.get(b"Rotate").and_then(|v| v.as_i64()).unwrap_or(0));
    }
    out
}

fn wait_for_result(harness: &mut Harness<'_, PdfApp>, tool_id: &str) {
    let done = step_until(harness, Duration::from_secs(60), |app| {
        app.result_for(tool_id).is_some()
    });
    assert!(done, "result panel did not appear within 60 s");
    assert!(!harness.state().job_running());
}

fn wait_for_failure(harness: &mut Harness<'_, PdfApp>) -> String {
    let done = step_until(harness, Duration::from_secs(60), |app| {
        app.last_error().is_some()
    });
    assert!(done, "job failure did not appear within 60 s");
    assert!(!harness.state().job_running());
    harness.state().last_error().unwrap().to_string()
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

/// M18 Compress (T-CMP-01): a High-quality run writes the output
/// and its note states the before/after sizes with the % reduction;
/// a target-size run names the target in its note.
#[test]
fn compress_quality_and_target_runs() {
    // Quality run (High).
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-CMP-01", vec![pdf.clone()]);
    harness
        .state_mut()
        .set_compress_options_for_test(
            CompressModeUi::Quality,
            pdf_core::CompressQuality::High,
            150,
            500 * 1024,
        );
    harness.step();
    harness.step();
    save_shot(&mut harness, "m18-compress-panel.png");
    assert!(harness.state_mut().start_run(), "quality run must start");
    wait_for_result(&mut harness, "T-CMP-01");
    let out = dir.path().join("spike-b-base-3page-compressed.pdf");
    assert!(out.exists(), "compressed output missing: {}", out.display());
    assert_eq!(page_count(&out), 3);
    let notes = harness
        .state()
        .result_for("T-CMP-01")
        .and_then(|r| r.notes_by_file.clone())
        .expect("compress note");
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].1.contains("Compressed from"),
        "note must state before/after sizes: {}",
        notes[0].1
    );
    assert!(
        notes[0].1.contains("% smaller"),
        "note must state the % reduction: {}",
        notes[0].1
    );

    // Target run (500 KB — the 3-page text fixture is already far
    // below it, so the ladder reports the target already met).
    let dir2 = TempDir::new().expect("tempdir");
    let pdf2 = copy_fixture(&dir2, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir2, "T-CMP-01", vec![pdf2.clone()]);
    harness
        .state_mut()
        .set_compress_options_for_test(
            CompressModeUi::Target,
            pdf_core::CompressQuality::Medium,
            150,
            500 * 1024,
        );
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "target run must start");
    wait_for_result(&mut harness, "T-CMP-01");
    let out2 = dir2.path().join("spike-b-base-3page-compressed.pdf");
    assert!(out2.exists(), "target output missing: {}", out2.display());
    let notes2 = harness
        .state()
        .result_for("T-CMP-01")
        .and_then(|r| r.notes_by_file.clone())
        .expect("target note");
    assert!(
        notes2[0].1.contains("target"),
        "target note must name the target: {}",
        notes2[0].1
    );
}

/// M18 Merge (T-ORG-01): pages 1–2 of file A (turned 90°) plus
/// page 3 of file B merge into 3 pages with rotations [90, 90, 0].
#[test]
fn merge_per_file_pages_and_rotation_run() {
    let dir = TempDir::new().expect("tempdir");
    let a = copy_fixture_as(&dir, "spike-b-base-3page.pdf", "a.pdf");
    let b = copy_fixture_as(&dir, "spike-b-base-3page.pdf", "b.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-ORG-01", vec![a.clone(), b.clone()]);
    let mut pages = HashMap::new();
    pages.insert(a.clone(), "1-2".to_string());
    pages.insert(b.clone(), "3".to_string());
    let mut rotations = HashMap::new();
    rotations.insert(a.clone(), 1u8);
    harness
        .state_mut()
        .set_merge_options_for_test(pages, rotations);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m18-merge-panel.png");
    assert!(harness.state_mut().start_run(), "merge run must start");
    wait_for_result(&mut harness, "T-ORG-01");
    let out = dir.path().join("a-merged.pdf");
    assert!(out.exists(), "merged output missing: {}", out.display());
    assert_eq!(page_count(&out), 3);
    assert_eq!(page_rotations(&out), vec![90, 90, 0]);
}

/// M18 Rotate (T-ORG-09): per-page angles turn page 1 by 90° and
/// page 3 by 180°; page 2 stays put.
#[test]
fn rotate_per_page_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-ORG-09", vec![pdf.clone()]);
    harness.state_mut().set_rotate_selection_for_test(
        "",
        pdf_core::RotatePageFilter::All,
        vec![
            Some(pdf_core::Rotation::Cw90),
            None,
            Some(pdf_core::Rotation::HalfTurn),
        ],
    );
    harness.step();
    harness.step();
    save_shot(&mut harness, "m18-rotate-panel.png");
    assert!(harness.state_mut().start_run(), "per-page run must start");
    wait_for_result(&mut harness, "T-ORG-09");
    let out = dir.path().join("spike-b-base-3page-rotated.pdf");
    assert!(out.exists(), "rotated output missing: {}", out.display());
    assert_eq!(page_rotations(&out), vec![90, 0, 180]);
}

/// M18 Protect (T-SEC-01): denying printing only must really deny
/// printing — proved by reading the /P value back from the locked
/// file, not by the panel state. The result note names the denial.
#[test]
fn protect_restrictions_really_deny() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-SEC-01", vec![pdf.clone()]);
    harness.state_mut().set_protect_options_for_test(
        "panel-test-pw",
        "panel-test-pw",
        "",
        "",
        pdf_core::EncryptionStrength::Aes256,
    );
    // Deny printing only; allow the other six.
    harness
        .state_mut()
        .set_protect_restrictions_for_test([false, true, true, true, true, true, true]);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m18-protect-panel.png");
    assert!(harness.state_mut().start_run(), "protect run must start");
    wait_for_result(&mut harness, "T-SEC-01");
    let out = dir.path().join("spike-b-base-3page-protected.pdf");
    assert!(out.exists(), "protected output missing: {}", out.display());
    let restrictions =
        pdf_core::read_protections(&out, "panel-test-pw").expect("read back /P");
    assert!(!restrictions.allow_print, "printing must be denied");
    assert!(restrictions.allow_modify, "modifying must stay allowed");
    assert!(restrictions.allow_copy, "copying must stay allowed");
    assert!(restrictions.allow_annotate, "comments must stay allowed");
    assert!(restrictions.allow_fill_forms, "filling forms must stay allowed");
    assert!(
        restrictions.allow_accessibility,
        "accessibility extraction must stay allowed"
    );
    assert!(restrictions.allow_assemble, "assembling must stay allowed");
    let notes = harness
        .state()
        .result_for("T-SEC-01")
        .and_then(|r| r.notes_by_file.clone())
        .expect("protect note");
    assert!(
        notes[0].1.contains("Not allowed: printing"),
        "note must name the denial: {}",
        notes[0].1
    );
}

/// M18 PDF to JPG (T-CFP-01): a page selection renders only that
/// page; extract mode on a text-only PDF fails honestly — there is
/// nothing to extract, and the error says so.
#[test]
fn pdf_to_images_selection_and_extract() {
    // Render page 2 only.
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-CFP-01", vec![pdf.clone()]);
    harness
        .state_mut()
        .set_pdf_images_selection_for_test("2", pdf_core::PdfToImagesMode::RenderPages);
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "render run must start");
    wait_for_result(&mut harness, "T-CFP-01");
    let jpg = dir.path().join("spike-b-base-3page-2.jpg");
    assert!(jpg.exists(), "page-2 JPG missing: {}", jpg.display());
    assert!(
        !dir.path().join("spike-b-base-3page-1.jpg").exists(),
        "page 1 must not be rendered"
    );
    assert!(
        !dir.path().join("spike-b-base-3page-3.jpg").exists(),
        "page 3 must not be rendered"
    );

    // Extract mode on the same text-only PDF: no embedded images.
    let dir2 = TempDir::new().expect("tempdir");
    let pdf2 = copy_fixture(&dir2, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir2, "T-CFP-01", vec![pdf2.clone()]);
    harness
        .state_mut()
        .set_pdf_images_selection_for_test("", pdf_core::PdfToImagesMode::ExtractImages);
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "extract run must start");
    let message = wait_for_failure(&mut harness);
    assert!(
        message.contains("No embedded images"),
        "extract failure must say there is nothing to extract: {message}"
    );
}

/// M18 chaining: after Compress finishes, clicking the "Protect
/// PDF" continue button opens Protect with the compressed file
/// already listed — no re-upload.
#[test]
fn chaining_carries_output_to_next_tool() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-CMP-01", vec![pdf.clone()]);
    assert!(harness.state_mut().start_run(), "compress run must start");
    wait_for_result(&mut harness, "T-CMP-01");
    let out = dir.path().join("spike-b-base-3page-compressed.pdf");
    assert!(out.exists(), "compressed output missing");
    // The result panel sits below the fold at 800x500 — scroll the
    // central area down so the continue buttons are clickable.
    scroll_down(&mut harness, 3);
    save_shot(&mut harness, "m18-chaining-result.png");
    // The result panel offers Protect as a next step; click it.
    let button = harness
        .query_by_label("Protect PDF")
        .expect("Protect continue button must be visible");
    button.click();
    harness.step();
    harness.step();
    harness.step();
    save_shot(&mut harness, "m18-chaining-after-click.png");
    let files = harness.state().files_for("T-SEC-01");
    assert_eq!(files.len(), 1, "Protect must list exactly the carried file");
    assert_eq!(files[0].path, out, "carried file must be the compressed output");
    save_shot(&mut harness, "m18-chaining-protect.png");
}
