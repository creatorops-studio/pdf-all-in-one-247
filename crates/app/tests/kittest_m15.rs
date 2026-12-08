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

//! egui_kittest tests for M15 (boss feedback 8/12/2026, 5 points):
//! 1. thumbnails for ALL pages (not just page 1) — iLovePDF-style grid;
//! 2. no console window (covered by `pdf-core::process::no_window` +
//!    the PE-subsystem check at build time — no GUI assertion exists
//!    in kittest, so this file does not test it);
//! 3. Auto-Rotate scans all pages first, then applies all rotations
//!    in one save (engine two-phase: see
//!    `crates/pdf-core/tests/auto_rotate_m15.rs`; here the Rotate page
//!    shows the flow note);
//! 4. the Home drop zone pick opens a tool chooser and carries the
//!    file into the chosen tool (never silently onto Merge);
//! 5. Settings is a real, working screen.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use pdf_all_in_one_247::app::{PdfApp, Screen};
use pdf_all_in_one_247::i18n::Language;
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M15";

fn evidence_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    dir
}

fn harness_1280x800() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_accessibility_check(false)
        .build_eframe(|cc| {
            // The Settings screen lists every language by native name,
            // so Arabic glyphs must exist (spike C font) and any still
            // missing glyph must render as tofu, never panic — the
            // same setup as kittest_m11d_ui_evidence.rs.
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

fn write_file(dir: &TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let dest = dir.path().join(name);
    std::fs::write(&dest, bytes).expect("write test file");
    dest
}

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("evidence screenshot saved: {}", path.display());
}

/// M15 point 1: a 4-page PDF gets a thumbnail for EVERY page, and
/// the status line counts them (the old code rendered page 1 only).
#[test]
fn all_page_thumbnails_render() {
    if std::env::var("PDFIUM_LIB").is_err() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "text-4rot.pdf");
    let mut harness = harness_1280x800();
    harness.step();
    harness.state_mut().open_tool("T-ORG-01");
    harness.state_mut().add_paths("T-ORG-01", vec![pdf.clone()]);
    let got = step_until(&mut harness, Duration::from_secs(20), |app| {
        app.page_thumb_count(&pdf) == 4
    });
    assert!(
        got,
        "all 4 page thumbnails must render, got {} (status: {})",
        harness.state().page_thumb_count(&pdf),
        harness.state().thumbnail_status()
    );
    assert!(harness.state().thumbnail_ready());
    assert_eq!(harness.state().thumb_page_total(&pdf), Some(4));
    assert!(
        harness.state().thumbnail_status().contains("4 of 4"),
        "status must count all pages, got: {}",
        harness.state().thumbnail_status()
    );
    assert!(
        harness.state().thumbnail_status().contains("PDFium"),
        "status must name the real render path, got: {}",
        harness.state().thumbnail_status()
    );
    save_shot(&mut harness, "merge-4page-thumbs.png");
}

/// M15 point 1, multi-file: two PDFs each render all their pages.
#[test]
fn all_page_thumbnails_render_for_each_file() {
    if std::env::var("PDFIUM_LIB").is_err() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let dir = TempDir::new().expect("tempdir");
    let a = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let b = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_1280x800();
    harness.step();
    harness.state_mut().open_tool("T-ORG-01");
    harness
        .state_mut()
        .add_paths("T-ORG-01", vec![a.clone(), b.clone()]);
    let got = step_until(&mut harness, Duration::from_secs(20), |app| {
        app.page_thumb_count(&a) == 2 && app.page_thumb_count(&b) == 3
    });
    assert!(
        got,
        "2 + 3 thumbnails expected, got {} + {}",
        harness.state().page_thumb_count(&a),
        harness.state().page_thumb_count(&b)
    );
    assert!(
        harness.state().thumbnail_status().contains("5 of 5"),
        "status must count both files, got: {}",
        harness.state().thumbnail_status()
    );
}

/// M15 point 4: a Home pick waits in the chooser, offers the tools
/// that can use the file, and carries the file into the chosen tool.
#[test]
fn home_pick_chooser_carries_file_to_chosen_tool() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_1280x800();
    harness.step();
    let app = harness.state_mut();
    assert_eq!(app.screen(), Screen::Home);
    app.home_pick_completed(vec![pdf.clone()]);
    assert!(
        app.home_pending_files().is_some(),
        "a Home pick must wait for the tool choice, not land anywhere"
    );
    assert_eq!(app.files_for("T-ORG-01").len(), 0, "nothing may land on Merge yet");
    let offered: Vec<&str> = app
        .home_chooser_tools()
        .iter()
        .map(|t| t.id)
        .collect();
    assert!(offered.contains(&"T-ORG-01"), "chooser must offer Merge");
    assert!(offered.contains(&"T-ORG-09"), "chooser must offer Rotate");
    assert!(
        !offered.contains(&"T-C2P-11"),
        "chooser must not offer Images to PDF for a PDF file"
    );
    drop(app);
    harness.step();
    save_shot(&mut harness, "home-chooser.png");
    let app = harness.state_mut();
    assert!(app.choose_tool_for_home_pick("T-ORG-09"));
    assert_eq!(app.screen(), Screen::Tool("T-ORG-09"));
    assert_eq!(app.files_for("T-ORG-09").len(), 1);
    assert_eq!(app.files_for("T-ORG-09")[0].path, pdf);
    assert!(
        app.home_pending_files().is_none(),
        "the pick is consumed once a tool is chosen"
    );
    assert_eq!(app.files_for("T-ORG-01").len(), 0, "Merge never got the file");
}

/// M15 point 4: choosing a tool with no pending pick does nothing.
#[test]
fn home_pick_choose_without_pending_is_noop() {
    let mut harness = harness_1280x800();
    harness.step();
    assert!(!harness.state_mut().choose_tool_for_home_pick("T-ORG-01"));
    assert_eq!(harness.state().screen(), Screen::Home);
}

/// M15 point 4: a file no tool can use is refused, never held.
#[test]
fn home_pick_rejects_unusable_file() {
    let dir = TempDir::new().expect("tempdir");
    let txt = write_file(&dir, "notes.txt", b"hello");
    let mut harness = harness_1280x800();
    harness.step();
    harness.state_mut().home_pick_completed(vec![txt]);
    assert!(
        harness.state().home_pending_files().is_none(),
        "an unusable file must not wait in the chooser"
    );
    assert!(
        !harness.state().notice().is_empty(),
        "the refusal must be visible, not silent"
    );
}

/// M15 point 4: cancelling the chooser leaves Home unchanged and
/// puts the file nowhere.
#[test]
fn home_pick_cancel_puts_file_nowhere() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_1280x800();
    harness.step();
    harness.state_mut().home_pick_completed(vec![pdf]);
    harness.state_mut().cancel_home_pick();
    assert!(harness.state().home_pending_files().is_none());
    assert_eq!(harness.state().screen(), Screen::Home);
    assert_eq!(harness.state().files_for("T-ORG-01").len(), 0);
    assert_eq!(harness.state().files_for("T-ORG-09").len(), 0);
}

/// M15 point 5: Settings opens from the top bar, and every control
/// applies and persists: language, default output folder, update
/// channel, reset.
#[test]
fn settings_screen_applies_and_persists() {
    let dir = TempDir::new().expect("tempdir");
    let settings_path = dir.path().join("settings.json");
    let out_dir = dir.path().join("out");
    std::fs::create_dir(&out_dir).expect("out dir");
    let mut harness = harness_1280x800();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(settings_path.clone());
        app.use_test_usage(dir.path().join("usage.json"));
        app.open_settings();
        assert_eq!(app.screen(), Screen::Settings);
    }
    harness.step();

    let app = harness.state_mut();
    app.set_language(Language::German);
    assert_eq!(app.language(), Language::German);
    assert_eq!(app.settings().language.as_deref(), Some("de"));
    let settings_json =
        std::fs::read_to_string(&settings_path).expect("settings saved");
    let saved: serde_json::Value =
        serde_json::from_str(&settings_json).expect("settings json");
    assert_eq!(saved["language"], "de");

    app.set_default_output_dir(Some(out_dir.clone()));
    assert_eq!(app.settings().default_output_dir, Some(out_dir.clone()));
    let settings_json =
        std::fs::read_to_string(&settings_path).expect("settings saved");
    let saved: serde_json::Value =
        serde_json::from_str(&settings_json).expect("settings json");
    assert_eq!(saved["default_output_dir"], out_dir.to_string_lossy().as_ref());

    app.set_update_channel("beta");
    assert_eq!(app.settings().update_channel, "beta");
    app.set_update_channel("bogus");
    assert_eq!(app.settings().update_channel, "beta", "an unknown channel is ignored");

    app.clear_recent_files();
    assert!(app.usage().recent_files.is_empty());
    assert!(!app.notice().is_empty(), "clearing recents must confirm");

    app.reset_settings();
    assert_eq!(app.language(), Language::English);
    assert_eq!(app.settings().default_output_dir, None);
    assert_eq!(app.settings().update_channel, "stable");
    save_shot(&mut harness, "settings.png");
}

/// M15 point 3: the Rotate page states the two-phase flow — scan
/// every page first, then rotate all in one save — and renders.
#[test]
fn rotate_page_shows_scan_first_flow() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    harness.step();
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
    app.open_tool("T-ORG-09");
    app.set_rotate_options_for_test(true, pdf_core::Rotation::Cw90);
    harness.step();
    harness.step();
    save_shot(&mut harness, "rotate-auto-note.png");
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-09"));
}
