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

//! egui_kittest for the M11-note result-panel notes.
//!
//! `JobOutput.note` was never rendered: `JobResult` had no note
//! field at all, so the user never saw the bad-image file names,
//! the compression size report, or the OCR hidden-text-layer note
//! the runner already produced in the right language (M11f).
//! This wires the note through per file — one (output name, note)
//! per output, like `rotation_by_file` (M11e) — and renders it in
//! the result panel: on its own for a single-file run, prefixed
//! with the file name for a batch run, so no file's note is lost.
//!
//! The Protect job (T-SEC-01) is the test vehicle: fast,
//! deterministic, no external engine, and its note is localised
//! ("The output is password-protected (AES-256)." in EN). Needs
//! PDFIUM_LIB pointing at a libpdfium.so (thumbnail / page-count
//! paths, like kittest_m9g); without it the tests print SKIPPED
//! and pass. Tesseract is not needed here.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::PdfApp;
use pdf_all_in_one_247::i18n::{self, Language};
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M11-note";

fn evidence_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    dir
}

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

fn harness_sized(size: [f32; 2], lang: Language) -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size(size)
        .with_accessibility_check(false)
        .build_eframe(move |cc| {
            // Arabic needs the Naskh font; harmless for EN/DE.
            let _report = i18n::install_spike_fonts(&cc.egui_ctx);
            PdfApp::with_language(lang)
        })
}

/// Point a fresh app at a temp usage file and a temp output folder, so
/// the test is hermetic (never the real usage file, never the repo
/// fixtures directory as an output folder).
fn use_temp_state(harness: &mut Harness<'_, PdfApp>, dir: &TempDir) {
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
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

fn prereqs_ok(tag: &str) -> bool {
    if std::env::var("PDFIUM_LIB").is_err() {
        eprintln!("SKIPPED note test ({tag}): PDFIUM_LIB is unset");
        return false;
    }
    true
}

/// Run Protect (T-SEC-01, AES-256) on the 3-page fixture in `lang`
/// and return the temp dir (kept alive by the caller) and the
/// harness with the finished run.
fn run_protect(lang: Language) -> (TempDir, Harness<'static, PdfApp>) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], lang);
    use_temp_state(&mut harness, &dir);
    harness.step();
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    harness.state_mut().open_tool("T-SEC-01");
    harness.state_mut().add_paths("T-SEC-01", vec![pdf]);
    harness.step();
    harness.state_mut().set_protect_options_for_test(
        "panel-test-pw",
        "panel-test-pw",
        "",
        "",
        pdf_core::EncryptionStrength::Aes256,
    );
    assert!(harness.state_mut().start_run(), "protect run must start");
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-SEC-01").is_some()
    });
    assert!(done, "result panel did not appear within 60 s");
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

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("evidence screenshot saved: {}", path.display());
}

#[test]
fn protect_note_carried_per_file() {
    // State: the Protect note survives poll_channels into
    // `JobResult.notes_by_file` — one entry, the output name plus
    // the localised note — and Protect carries no rotation rows.
    if !prereqs_ok("state") {
        return;
    }
    let (_dir, harness) = run_protect(Language::English);
    let result = harness
        .state()
        .result_for("T-SEC-01")
        .expect("protect result must exist")
        .clone();
    assert_eq!(result.output_name, "spike-b-base-3page-protected.pdf");
    assert!(result.path.exists());
    assert!(pdf_core::is_protected(&result.path).unwrap());
    assert!(result.rotation_results.is_none());
    assert!(result.rotation_by_file.is_none());
    let notes = result
        .notes_by_file
        .expect("protect run must carry its note into the result");
    assert_eq!(notes.len(), 1, "expected exactly one note entry");
    assert_eq!(notes[0].0, "spike-b-base-3page-protected.pdf");
    assert!(
        notes[0].1.contains("password-protected"),
        "note must name the protection: {}",
        notes[0].1
    );
    assert!(
        notes[0].1.contains("AES-256"),
        "note must name the strength: {}",
        notes[0].1
    );
}

#[test]
fn protect_note_rendered_en() {
    // Rendered: the EN note text is a label in the result panel
    // (not just carried in state) — the exact sentence the job
    // produced, found after scrolling the panel into view.
    if !prereqs_ok("render en") {
        return;
    }
    let (_dir, mut harness) = run_protect(Language::English);
    harness.step();
    scroll_down(&mut harness, 10);
    assert!(
        harness
            .query_by_label("The output is password-protected (AES-256).")
            .is_some(),
        "EN protect note must be rendered as a panel label"
    );
}

#[test]
fn protect_note_rendered_ar() {
    // Rendered: the AR note text is a label in the result panel —
    // the job already localised it (M11f); the panel displays it
    // as-is, no re-translation at render time.
    if !prereqs_ok("render ar") {
        return;
    }
    let (_dir, mut harness) = run_protect(Language::Arabic);
    harness.step();
    scroll_down(&mut harness, 10);
    assert!(
        harness
            .query_by_label("الإخراج محمي بكلمة مرور (AES-256).")
            .is_some(),
        "AR protect note must be rendered as a panel label"
    );
}

#[test]
fn evidence_screenshot_protect_note_en() {
    // Screenshot evidence (English, 1280x800): the Protect result
    // panel with its note visible, saved to
    // ~/workspace/your_files/PDF-M11-test-evidence/M11-note/.
    if !prereqs_ok("screenshot en") {
        return;
    }
    let (_dir, mut harness) = run_protect(Language::English);
    harness.step();
    scroll_down(&mut harness, 10);
    assert!(
        harness
            .query_by_label("The output is password-protected (AES-256).")
            .is_some(),
        "EN protect note must be rendered before the screenshot"
    );
    save_shot(&mut harness, "protect-note-en.png");
}

#[test]
fn evidence_screenshot_protect_note_ar() {
    // Screenshot evidence (Arabic, 1280x800): the Protect result
    // panel with its note visible, saved to
    // ~/workspace/your_files/PDF-M11-test-evidence/M11-note/.
    if !prereqs_ok("screenshot ar") {
        return;
    }
    let (_dir, mut harness) = run_protect(Language::Arabic);
    harness.step();
    scroll_down(&mut harness, 10);
    assert!(
        harness
            .query_by_label("الإخراج محمي بكلمة مرور (AES-256).")
            .is_some(),
        "AR protect note must be rendered before the screenshot"
    );
    save_shot(&mut harness, "protect-note-ar.png");
}

/// Run Compress (T-CMP-01) on the 3-page fixture in `lang` and
/// return the temp dir (kept alive by the caller) and the harness
/// with the finished run. Defaults are enough: the job always
/// reports input size, output size and reduction in its note.
fn run_compress(lang: Language) -> (TempDir, Harness<'static, PdfApp>) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], lang);
    use_temp_state(&mut harness, &dir);
    harness.step();
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    harness.state_mut().open_tool("T-CMP-01");
    harness.state_mut().add_paths("T-CMP-01", vec![pdf]);
    harness.step();
    assert!(harness.state_mut().start_run(), "compress run must start");
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-CMP-01").is_some()
    });
    assert!(done, "result panel did not appear within 60 s");
    assert!(!harness.state().job_running());
    (dir, harness)
}

/// The Compress size-report note, taken from the finished result.
fn compress_note(harness: &Harness<'static, PdfApp>) -> (String, String) {
    let result = harness
        .state()
        .result_for("T-CMP-01")
        .expect("compress result must exist")
        .clone();
    assert_eq!(result.output_name, "spike-b-base-3page-compressed.pdf");
    assert!(result.path.exists());
    assert!(result.rotation_results.is_none());
    assert!(result.rotation_by_file.is_none());
    let notes = result
        .notes_by_file
        .expect("compress run must carry its note into the result");
    assert_eq!(notes.len(), 1, "expected exactly one note entry");
    assert_eq!(notes[0].0, "spike-b-base-3page-compressed.pdf");
    notes.into_iter().next().unwrap()
}

#[test]
fn compress_note_carried_per_file() {
    // State: the Compress size report survives poll_channels into
    // `JobResult.notes_by_file` — the input size, the output size
    // and the reduction, in the localised template.
    if !prereqs_ok("compress state") {
        return;
    }
    let (_dir, harness) = run_compress(Language::English);
    let (_name, note) = compress_note(&harness);
    assert!(
        note.contains("Compressed from"),
        "note must state the compression: {note}"
    );
    assert!(
        note.contains("bytes to"),
        "note must give both sizes: {note}"
    );
    assert!(
        note.contains("smaller"),
        "note must give the reduction: {note}"
    );
}

#[test]
fn compress_note_rendered_en() {
    // Rendered: the EN size-report note is a label in the result
    // panel — the exact sentence the job produced, found after
    // scrolling the panel into view.
    if !prereqs_ok("compress render en") {
        return;
    }
    let (_dir, mut harness) = run_compress(Language::English);
    let (_name, note) = compress_note(&harness);
    harness.step();
    scroll_down(&mut harness, 10);
    assert!(
        harness.query_by_label(&note).is_some(),
        "EN compress note must be rendered as a panel label: {note}"
    );
}

#[test]
fn compress_note_rendered_ar() {
    // Rendered: the AR size-report note is a label in the result
    // panel — the job already localised it (M11f); the panel
    // displays it as-is, no re-translation at render time.
    if !prereqs_ok("compress render ar") {
        return;
    }
    let (_dir, mut harness) = run_compress(Language::Arabic);
    let (_name, note) = compress_note(&harness);
    harness.step();
    scroll_down(&mut harness, 10);
    assert!(
        harness.query_by_label(&note).is_some(),
        "AR compress note must be rendered as a panel label: {note}"
    );
}

#[test]
fn evidence_screenshot_compress_note_en() {
    // Screenshot evidence (English, 1280x800): the Compress result
    // panel with its size-report note visible, saved to
    // ~/workspace/your_files/PDF-M11-test-evidence/M11-note/.
    if !prereqs_ok("compress screenshot en") {
        return;
    }
    let (_dir, mut harness) = run_compress(Language::English);
    let (_name, note) = compress_note(&harness);
    harness.step();
    scroll_down(&mut harness, 10);
    assert!(
        harness.query_by_label(&note).is_some(),
        "EN compress note must be rendered before the screenshot: {note}"
    );
    save_shot(&mut harness, "compress-note-en.png");
}
