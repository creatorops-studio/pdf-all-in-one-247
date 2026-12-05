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

//! M11f final wiring — `app.rs` literals through the string tables.
//!
//! The M11f infrastructure worker translated the registry / job /
//! dialogs tables; this file proves the last mile: `app.rs` itself
//! now renders through those tables plus the new `AppStrings` table
//! (`i18n.rs`), so a notice, a palette row, a Browse card, a status
//! bar line and a rotation-table header all come out in the
//! interface language — and the merged batch table of M11e renders
//! translated in AR/DE too.
//!
//! Screenshot evidence (M11e-M11f evidence dir): the merged batch
//! table in AR/DE (`batch-merged-ar.png`, `batch-merged-de.png`;
//! EN already exists from M11e) and Home + Browse at 1920x1080 in
//! AR/DE (`home-1920-ar.png`, `home-1920-de.png`,
//! `browse-1920-ar.png`, `browse-1920-de.png`).
//!
//! The Auto-Rotate runs need PDFIUM_LIB and tesseract on PATH (OSD
//! for the scan fixture); without them those tests print SKIPPED
//! and pass, like the pdf-core vectors. The notice / palette /
//! Browse tests need neither.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::{kittest::Queryable, Harness};
use pdf_all_in_one_247::app::{PdfApp, Screen};
use pdf_all_in_one_247::i18n::{self, Language};
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M11e-M11f";

fn evidence_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    dir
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

fn use_temp_state(harness: &mut Harness<'_, PdfApp>, dir: &TempDir) {
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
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
    eprintln!("evidence screenshot saved: {}", path.display());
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

fn tesseract_available() -> bool {
    std::process::Command::new("tesseract")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn prereqs_ok(tag: &str) -> bool {
    if !tesseract_available() {
        eprintln!("SKIPPED m11f wiring ({tag}): tesseract is missing");
        return false;
    }
    if std::env::var("PDFIUM_LIB").is_err() {
        eprintln!("SKIPPED m11f wiring ({tag}): PDFIUM_LIB is unset");
        return false;
    }
    true
}

// ---------------------------------------------------------------------------
// 1. Notices from `start_run` / `go_home` come out in the UI language
//    (no harness, no engines — the runs refuse before spawning).
// ---------------------------------------------------------------------------

#[test]
fn protect_notices_are_localised() {
    let dir = TempDir::new().expect("tempdir");
    let fixture = copy_fixture_as(&dir, "spike-b-base-2page.pdf", "a.pdf");

    // Arabic: Protect with no password at all.
    let mut app = PdfApp::with_language(Language::Arabic);
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
    app.open_tool("T-SEC-01");
    app.add_paths("T-SEC-01", vec![fixture.clone()]);
    assert!(!app.start_run(), "Protect without a password must refuse");
    assert_eq!(
        app.notice(),
        i18n::job_strings(Language::Arabic).enter_protect_password,
        "Arabic Protect notice must come from the job table"
    );

    // Arabic: the two passwords differ.
    app.set_protect_options_for_test("one", "two", "", "", pdf_core::EncryptionStrength::Aes256);
    assert!(!app.start_run(), "mismatched passwords must refuse");
    assert_eq!(
        app.notice(),
        i18n::app_strings(Language::Arabic).passwords_do_not_match,
        "Arabic mismatch notice must come from the app table"
    );

    // German: Unlock with no password.
    let mut app = PdfApp::with_language(Language::German);
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
    app.open_tool("T-SEC-02");
    app.add_paths("T-SEC-02", vec![fixture]);
    assert!(!app.start_run(), "Unlock without a password must refuse");
    assert_eq!(
        app.notice(),
        i18n::job_strings(Language::German).enter_unlock_password,
        "German Unlock notice must come from the job table"
    );
}

#[test]
fn go_home_blocked_notice_is_localised() {
    // German: a running job blocks leaving the page, and the notice
    // says so in German. `start_run` returns before the job thread
    // needs PDFium, so no engine is required here.
    let dir = TempDir::new().expect("tempdir");
    let a = copy_fixture_as(&dir, "spike-b-base-2page.pdf", "a.pdf");
    let b = copy_fixture_as(&dir, "spike-b-base-3page.pdf", "b.pdf");
    let mut app = PdfApp::with_language(Language::German);
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
    app.open_tool("T-ORG-01");
    app.add_paths("T-ORG-01", vec![a, b]);
    assert!(app.start_run(), "Merge run must start");
    assert!(app.job_running());
    app.go_home();
    assert_eq!(
        app.screen(),
        Screen::Tool("T-ORG-01"),
        "a running job must keep the user on the tool page"
    );
    assert_eq!(
        app.notice(),
        i18n::app_strings(Language::German).job_still_running,
        "German go-home notice must come from the app table"
    );
}

// ---------------------------------------------------------------------------
// 2. Palette groups + rows and Browse cards are localised (harness).
// ---------------------------------------------------------------------------

fn palette_case(lang: Language, fav_heading: &str, tool_name: &str) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], lang);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    harness.state_mut().toggle_favourite("T-ORG-01");
    harness.step();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.step();
    harness.step();
    assert!(
        harness.state().palette_open(),
        "Ctrl+K must open the palette"
    );
    // Headings render upper-cased (M11d small caps); Arabic has no
    // case, so the upper-cased form equals the plain form there.
    // Count-based: the Home cards stay rendered underneath the
    // palette window, so a tool name matches more than once.
    assert!(
        harness
            .query_all_by_label_contains(&fav_heading.to_uppercase())
            .count()
            >= 1,
        "{lang:?}: palette must show the Favourites group heading"
    );
    // The favourited tool's row shows its localised name.
    assert!(
        harness.query_all_by_label_contains(tool_name).count() >= 1,
        "{lang:?}: palette row must show the localised tool name {tool_name}"
    );
}

#[test]
fn palette_groups_and_rows_are_localised() {
    palette_case(Language::Arabic, "المفضلة", "دمج PDF");
    palette_case(Language::German, "Favoriten", "PDF-Dateien zusammenführen");
}

fn browse_card_case(lang: Language, tool_name: &str) {
    // T-ORG-03 ("PDF Multi Tool") is in the first Browse category
    // (expanded by default) and is NOT a Most Popular tool, a chip,
    // or a palette row on Home — so its localised name on screen
    // can only be the Browse card.
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], lang);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    assert!(
        harness.query_by_label(tool_name).is_some(),
        "{lang:?}: Browse card must show the localised name {tool_name}"
    );
}

#[test]
fn browse_cards_are_localised() {
    browse_card_case(Language::Arabic, "أداة PDF المتعددة");
    browse_card_case(Language::German, "PDF-Multiwerkzeug");
}

#[test]
fn home_recent_heading_and_status_are_localised() {
    // German Home: the status bar says "Bereit" (not "Ready") and
    // the tool count line is German; the Recent Files heading only
    // appears after a run, so it is covered by the Merge test below
    // via the notice, not here.
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], Language::German);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    assert!(
        harness.query_by_label("Bereit").is_some(),
        "German status bar must say Bereit"
    );
    assert!(
        harness
            .query_by_label_contains("Werkzeuge · Offline")
            .is_some(),
        "German status bar must show the localised tool count line"
    );
}

// ---------------------------------------------------------------------------
// 3. A real Merge run reports "Done" in the UI language.
// ---------------------------------------------------------------------------

#[test]
fn merge_done_notice_is_arabic() {
    if !prereqs_ok("merge done notice") {
        return;
    }
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], Language::Arabic);
    use_temp_state(&mut harness, &dir);
    let a = copy_fixture_as(&dir, "spike-b-base-2page.pdf", "a.pdf");
    let b = copy_fixture_as(&dir, "spike-b-base-3page.pdf", "b.pdf");
    harness.state_mut().open_tool("T-ORG-01");
    harness.state_mut().add_paths("T-ORG-01", vec![a, b]);
    harness.step();
    assert!(harness.state_mut().start_run(), "Merge run must start");
    let done = step_until(&mut harness, Duration::from_secs(60), |app| {
        app.result_for("T-ORG-01").is_some()
    });
    assert!(done, "merge did not finish");
    // Merge takes 2 files in and produces ONE file out, so the
    // singular notice is the correct branch here (the plural
    // branch is covered by the Auto-Rotate batch tests below).
    assert_eq!(
        harness.state().notice(),
        "تم — ملفك جاهز أدناه.",
        "Arabic Merge notice must come from the app table"
    );
}

// ---------------------------------------------------------------------------
// 4. Merged batch table in AR/DE: translated headers + screenshots.
// ---------------------------------------------------------------------------

fn run_auto_rotate_batch(lang: Language) -> (TempDir, Harness<'static, PdfApp>) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], lang);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.state_mut().open_tool("T-ORG-09");
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-09"));
    harness
        .state_mut()
        .set_rotate_options_for_test(true, pdf_core::Rotation::Cw90);
    let inputs: Vec<PathBuf> = ["text-4rot.pdf", "scan-4rot.pdf"]
        .iter()
        .map(|f| copy_fixture_as(&dir, f, f))
        .collect();
    harness.state_mut().add_paths("T-ORG-09", inputs);
    harness.step();
    assert!(
        harness.state_mut().start_run(),
        "Auto-Rotate run must start"
    );
    let done = step_until(&mut harness, Duration::from_secs(120), |app| {
        app.result_for("T-ORG-09").is_some()
    });
    assert!(done, "result panel did not appear within 120 s");
    assert!(!harness.state().job_running());
    (dir, harness)
}

fn batch_merged_case(
    lang: Language,
    tag: &str,
    file_col: &str,
    angle_col: &str,
    done_notice: &str,
) {
    if !prereqs_ok(&format!("batch merged {tag}")) {
        return;
    }
    let (_dir, mut harness) = run_auto_rotate_batch(lang);
    harness.step();
    // Plural branch of the Done notice: a batch run produces one
    // output per input file (M11e state test covers English).
    assert_eq!(
        harness.state().notice(),
        done_notice,
        "{tag}: batch Done notice must come from the app table"
    );
    // The result panel sits below the fold: scroll it into view.
    scroll_down(&mut harness, 10);
    assert!(
        harness.query_by_label(file_col).is_some(),
        "{tag}: merged table must have a localised File column header"
    );
    assert!(
        harness.query_by_label(angle_col).is_some(),
        "{tag}: merged table must have a localised Final angle column header"
    );
    // The engine method codes stay Latin (M11f decision), so both
    // files' rows still carry them.
    assert_eq!(
        harness.query_all_by_label("text-vote").count(),
        4,
        "{tag}: expected 4 text-vote method cells"
    );
    assert_eq!(
        harness.query_all_by_label("osd").count(),
        4,
        "{tag}: expected 4 osd method cells"
    );
    let image = harness.render().expect("kittest render must succeed");
    assert_eq!(image.width(), 1280);
    assert_eq!(image.height(), 800);
    let path = evidence_dir().join(format!("batch-merged-{tag}.png"));
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("evidence screenshot saved: {}", path.display());
}

#[test]
fn evidence_screenshot_batch_merged_ar() {
    batch_merged_case(
        Language::Arabic,
        "ar",
        "الملف",
        "الزاوية النهائية",
        "تم — 2 ملفات جاهزة أدناه.",
    );
}

#[test]
fn evidence_screenshot_batch_merged_de() {
    batch_merged_case(
        Language::German,
        "de",
        "Datei",
        "Endwinkel",
        "Fertig — 2 Dateien sind unten bereit.",
    );
}

// ---------------------------------------------------------------------------
// 5. Screenshot evidence: Home + Browse at 1920x1080 in AR/DE.
// ---------------------------------------------------------------------------

/// Click a Browse category header, scrolling it into view first
/// (same approach as kittest_m11d_ui_evidence.rs). Headers are
/// localised, so `category` is the localised name.
fn click_header_into_view(harness: &mut Harness<'_, PdfApp>, category: &str, viewport_h: f32) {
    let in_view_y = viewport_h - 40.0;
    for _ in 0..12 {
        let headers: Vec<_> = harness.get_all_by_label_contains(category).collect();
        assert_eq!(
            headers.len(),
            1,
            "expected exactly one Browse header for {category}, got {}",
            headers.len()
        );
        let center = headers[0].rect().center();
        if center.y < in_view_y {
            headers[0].click();
            harness.step();
            return;
        }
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
    panic!("header {category} never scrolled into view");
}

fn expand_all_browse(harness: &mut Harness<'_, PdfApp>, lang: Language, viewport_h: f32) {
    // Only the first category is open by default — expand the other
    // five by clicking their (localised) headers.
    for category in &i18n::strings(lang).categories[1..] {
        click_header_into_view(harness, category, viewport_h);
    }
    harness.step();
}

fn home_browse_case(lang: Language, tag: &str) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1920.0, 1080.0], lang);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Home);
    save_shot(&mut harness, &format!("home-1920-{tag}.png"));
    expand_all_browse(&mut harness, lang, 1080.0);
    scroll_down(&mut harness, 6);
    save_shot(&mut harness, &format!("browse-1920-{tag}.png"));
}

#[test]
fn evidence_screenshots_home_browse_ar_1920() {
    home_browse_case(Language::Arabic, "ar");
}

#[test]
fn evidence_screenshots_home_browse_de_1920() {
    home_browse_case(Language::German, "de");
}
