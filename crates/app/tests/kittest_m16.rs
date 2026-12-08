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

//! egui_kittest tests for M16 (boss decisions 8/12/2026 20:07 + 20:09):
//! 1. Rotate is still slow — profiled first (see
//!    `crates/pdf-core/examples/bench_m16.rs` + the pdf-core batch
//!    APIs); the fixed-angle path never runs detection (job.rs
//!    dispatches Manual straight to `rotate_pdf`).
//! 2. Thumbnails were 72 px in a single row — now 132 px
//!    (`THUMB_DISPLAY_WIDTH`) in a wrapping grid (`horizontal_wrapped`),
//!    so a 4-page file at the 800 px default window shows 2 rows.
//! 3. Light theme setting: Dark (M14 mockup palette) / Light (new
//!    light palette) in Settings, applied at once, remembered in
//!    `settings.json` across restarts.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen, THUMB_DISPLAY_WIDTH, Theme};
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M16";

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

/// Scroll the tool page down (pointer over the central area), so
/// the thumbnail grid — below the fold at 800x500 — is visible in
/// the evidence screenshots. Same shape as the M12 `scroll_down`.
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
}

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) -> image::RgbaImage {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("M16 evidence screenshot saved: {}", path.display());
    image
}

/// Fraction of pixels in `rect` exactly equal to `expected`.
fn fraction_matching(
    image: &image::RgbaImage,
    rect: (u32, u32, u32, u32),
    expected: [u8; 3],
) -> f32 {
    let (x0, y0, x1, y1) = rect;
    let mut hit = 0u32;
    let mut total = 0u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = image.get_pixel(x, y).0;
            total += 1;
            if p[0] == expected[0] && p[1] == expected[1] && p[2] == expected[2] {
                hit += 1;
            }
        }
    }
    hit as f32 / total.max(1) as f32
}

/// M16 point 3: switching the theme switches the palette (Dark =
/// the M14 mockup values, Light = the new light palette), and an
/// unknown stored theme name falls back to Dark.
#[test]
fn theme_switch_changes_palette() {
    assert_eq!(Theme::from_name("dark"), Theme::Dark);
    assert_eq!(Theme::from_name("light"), Theme::Light);
    assert_eq!(Theme::from_name("bogus"), Theme::Dark);
    assert_eq!(Theme::from_name(""), Theme::Dark);

    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_800x500();
    harness.step();
    // M16: hermetic settings — `set_theme` saves at once, and the
    // default app would otherwise write the real settings.json.
    harness
        .state_mut()
        .use_test_settings(dir.path().join("settings.json"));
    harness.step();
    assert_eq!(harness.state().theme(), Theme::Dark);
    assert_eq!(harness.state().palette().bg.to_array(), [0x1E, 0x1E, 0x1E, 0xFF]);
    assert_eq!(
        harness.state().palette().panel.to_array(),
        [0x26, 0x26, 0x26, 0xFF]
    );
    // Dark body text is egui's dark default, kept by the palette.
    assert_eq!(
        harness.state().palette().text.to_array(),
        [0x8C, 0x8C, 0x8C, 0xFF]
    );

    harness.state_mut().set_theme(Theme::Light);
    harness.step();
    assert_eq!(harness.state().theme(), Theme::Light);
    assert_eq!(
        harness.state().palette().bg.to_array(),
        [0xF5, 0xF5, 0xF5, 0xFF]
    );
    assert_eq!(
        harness.state().palette().panel.to_array(),
        [0xFF, 0xFF, 0xFF, 0xFF]
    );
    // Light body text is the documented #1F2937 (14.7:1 on white),
    // not egui's light default #505050.
    assert_eq!(
        harness.state().palette().text.to_array(),
        [0x1F, 0x29, 0x37, 0xFF]
    );
    // The light accent-as-text is the solid accent (#2563EB), not
    // the dark theme's lightened #60A5FA (2.5:1 on white).
    assert_eq!(
        harness.state().palette().accent_text.to_array(),
        [0x25, 0x63, 0xEB, 0xFF]
    );

    harness.state_mut().set_theme(Theme::Dark);
    harness.step();
    assert_eq!(harness.state().theme(), Theme::Dark);
    assert_eq!(harness.state().palette().bg.to_array(), [0x1E, 0x1E, 0x1E, 0xFF]);
}

/// M16 point 3: the theme is written to `settings.json` at once and
/// survives a restart (a fresh load reads it back); Reset restores
/// Dark.
#[test]
fn theme_persists_in_settings_file() {
    let dir = TempDir::new().expect("tempdir");
    let settings_path = dir.path().join("settings.json");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(settings_path.clone());
        app.use_test_usage(dir.path().join("usage.json"));
    }
    harness.state_mut().set_theme(Theme::Light);
    let saved: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&settings_path).expect("settings saved"),
    )
    .expect("settings json");
    assert_eq!(saved["theme"], "light");
    // A fresh load (what the next launch does) reads Light back.
    let loaded = pdf_all_in_one_247::storage::load_settings_from(&settings_path);
    assert_eq!(loaded.theme, "light");
    assert_eq!(Theme::from_name(&loaded.theme), Theme::Light);

    harness.state_mut().reset_settings();
    assert_eq!(harness.state().theme(), Theme::Dark);
    let saved: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&settings_path).expect("settings saved"),
    )
    .expect("settings json");
    assert_eq!(saved["theme"], "dark");
}

/// M16 point 3: the Settings screen's own Dark/Light buttons switch
/// the theme (clicked through AccessKit, like a real user).
#[test]
fn theme_buttons_in_settings_apply() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.open_settings();
    }
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Settings);

    let light: Vec<_> = harness
        .get_all_by_label_contains("Light")
        .collect();
    assert_eq!(light.len(), 1, "expected one Light theme button");
    light[0].click_accesskit();
    harness.step();
    harness.step();
    assert_eq!(harness.state().theme(), Theme::Light);
    assert_eq!(
        harness.state().palette().bg.to_array(),
        [0xF5, 0xF5, 0xF5, 0xFF]
    );

    let dark: Vec<_> = harness.get_all_by_label_contains("Dark").collect();
    assert_eq!(dark.len(), 1, "expected one Dark theme button");
    dark[0].click_accesskit();
    harness.step();
    harness.step();
    assert_eq!(harness.state().theme(), Theme::Dark);
}

/// M16 point 2 + 3: Home renders in both themes at the 800 px
/// default window — the background pixel proves which palette is
/// actually painted, not just which setting is stored.
#[test]
fn home_renders_in_both_themes() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_800x500();
    harness.step();
    // Hermetic settings (see theme_switch_changes_palette).
    harness
        .state_mut()
        .use_test_settings(dir.path().join("settings.json"));
    harness.step();
    let dark = save_shot(&mut harness, "home-800-dark.png");
    assert_eq!((dark.width(), dark.height()), (800, 500));
    // Left margin strip below the top bar: plain window background.
    assert!(
        fraction_matching(&dark, (2, 100, 6, 200), [0x1E, 0x1E, 0x1E]) > 0.9,
        "dark Home background must be #1E1E1E"
    );

    harness.state_mut().set_theme(Theme::Light);
    harness.step();
    harness.step();
    let light = save_shot(&mut harness, "home-800-light.png");
    assert_eq!((light.width(), light.height()), (800, 500));
    assert!(
        fraction_matching(&light, (2, 100, 6, 200), [0xF5, 0xF5, 0xF5]) > 0.9,
        "light Home background must be #F5F5F5"
    );
}

/// M16 point 2: thumbnails are 132 px (not 72 px) and wrap to more
/// than one row — a 4-page file at 800 px shows 2 caption rows, and
/// the first-row caption spacing proves the cell width. Also saves
/// the Merge screenshots in both themes.
#[test]
fn thumbnails_are_large_and_wrap() {
    if std::env::var("PDFIUM_LIB").is_err() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    assert_eq!(THUMB_DISPLAY_WIDTH, 132.0);
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "text-4rot.pdf");
    let mut harness = harness_800x500();
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool("T-ORG-01");
        app.add_paths("T-ORG-01", vec![pdf.clone()]);
    }
    let got = step_until(&mut harness, Duration::from_secs(20), |app| {
        app.page_thumb_count(&pdf) == 4
    });
    assert!(got, "expected 4 thumbnails, got {}", harness.state().page_thumb_count(&pdf));
    harness.step();

    // Save the evidence first, so a layout failure still leaves a
    // screenshot to look at (M16 debug aid). Scroll the grid into
    // view first: at 800x500 it sits below the fold.
    scroll_down(&mut harness, 2);
    save_shot(&mut harness, "merge-800-dark.png");

    // Caption rows: distinct y-centres of the "Page N" labels.
    let mut rows: Vec<f32> = Vec::new();
    let mut centers: Vec<(f32, f32)> = Vec::new();
    for n in 1..=4 {
        let label = format!("Page {n}");
        let nodes: Vec<_> = harness.query_all_by_label(&label).collect();
        assert_eq!(nodes.len(), 1, "expected one caption node for {label}");
        let c = nodes[0].rect().center();
        centers.push((c.x, c.y));
        if !rows.iter().any(|y| (y - c.y).abs() < 5.0) {
            rows.push(c.y);
        }
    }
    eprintln!("M16 thumb caption centres: {centers:?}, rows: {}", rows.len());
    assert_eq!(
        rows.len(),
        2,
        "4 pages at 132 px in the 800 px window must wrap to 2 rows, got {}",
        rows.len()
    );
    // First-row caption spacing proves the cell width: two captions
    // on the same row sit one cell apart (132 px + gap), not the old
    // 72 px + gap (~80 px).
    let mut first_row: Vec<f32> = centers
        .iter()
        .filter(|(_, y)| (*y - rows[0]).abs() < 5.0)
        .map(|(x, _)| *x)
        .collect();
    first_row.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(first_row.len() >= 2, "first row must hold 2+ captions");
    let spacing = first_row[1] - first_row[0];
    eprintln!("M16 first-row caption spacing: {spacing:.1} px");
    assert!(
        spacing > 120.0,
        "caption spacing {spacing:.1} px is the old 72 px cell size, not 132 px"
    );

    harness.state_mut().set_theme(Theme::Light);
    harness.step();
    harness.step();
    let light = save_shot(&mut harness, "merge-800-light.png");
    assert!(
        fraction_matching(&light, (2, 100, 6, 200), [0xF5, 0xF5, 0xF5]) > 0.9,
        "light Merge background must be #F5F5F5"
    );
}
