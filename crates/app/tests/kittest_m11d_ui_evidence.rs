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

//! M11d item 4 — pixel-level UI verification + screenshot evidence
//! (coordinator task "UI: màu đúng 6 category, icon không lỗi font
//! ở EN/AR/DE, nút Run 40px, kiểm ở 1280×800 và 1920×1080").
//!
//! What this file adds on top of `kittest_m11d.rs` (which asserts
//! rects and the `category_color` function values):
//!
//! 1. The Run button's RENDERED fill really is accent #2563EB
//!    (sampled pixels, not just the `.fill(ACCENT)` call), at
//!    1280×800 and at 1920×1080, with the button enabled (2 files
//!    added) and >= 190×40.
//! 2. The Most Popular icon boxes' RENDERED fill matches the
//!    approved category colour for 5 of the 6 categories (Secure &
//!    Share has no Most Popular card; it is covered by the Browse
//!    screenshots below, eyeballed, plus the `category_color` unit
//!    test in kittest_m11d.rs).
//! 3. The favourited star's RENDERED fill really is gold #FBBF24.
//! 4. >= 18 Browse cards with all categories expanded, at 1920×1080
//!    as well as 1280×800 (1280 is covered by kittest_m11d.rs).
//! 5. Screenshot evidence: Home + Merge + Browse, in EN / AR / DE,
//!    at 1280×800 and 1920×1080, saved to
//!    ~/workspace/your_files/PDF-M11-test-evidence/.
//!
//! Icons are painted rectangles + two-letter abbreviations and the
//! star/check are painted shapes (app.rs: geometric glyphs are tofu
//! in the bundled font), so there is no font glyph to go tofu for
//! icons. Arabic text uses the Noto Naskh font installed in the
//! harness closure (same as kittest_rtl.rs); the harness keeps the
//! Panic missing-glyph policy, so any Arabic glyph the fonts lack
//! fails the test loudly instead of rendering silent tofu.

use std::path::PathBuf;

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen, category_color};
use pdf_all_in_one_247::i18n::{self, Language};
use pdf_all_in_one_247::registry::{MOST_POPULAR, tool_by_id};
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence";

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

/// Add two real fixture PDFs to Merge so the Run button is enabled.
fn merge_with_two_files(harness: &mut Harness<'_, PdfApp>, dir: &TempDir) {
    let a = copy_fixture_as(dir, "spike-b-base-2page.pdf", "a.pdf");
    let b = copy_fixture_as(dir, "spike-b-base-3page.pdf", "b.pdf");
    harness.state_mut().open_tool("T-ORG-01");
    harness.state_mut().add_paths("T-ORG-01", vec![a, b]);
    harness.step();
    harness.step();
}

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("evidence screenshot saved: {}", path.display());
}

/// Fraction of pixels in `rect` (image coordinates, already scaled)
/// whose RGB equals `expected`.
fn fraction_matching(
    image: &image::RgbaImage,
    rect: (u32, u32, u32, u32),
    expected: [u8; 3],
) -> (f32, u32) {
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
    (hit as f32 / total.max(1) as f32, total)
}

/// Scale from egui points to image pixels (kittest renders at
/// pixels_per_point 1, but assert it instead of assuming).
fn image_scale(image: &image::RgbaImage, expect_w: u32, expect_h: u32) -> f32 {
    eprintln!(
        "rendered image: {}x{} (viewport {}x{})",
        image.width(),
        image.height(),
        expect_w,
        expect_h
    );
    assert_eq!(image.width(), expect_w, "render width must match viewport");
    assert_eq!(image.height(), expect_h, "render height must match viewport");
    image.width() as f32 / expect_w as f32
}

/// Click a Browse category header, scrolling it into view first
/// (same approach as kittest_m11d.rs). Headers are localised, so
/// `category` is the localised name; the "in view" line depends on
/// the viewport height (viewport-40 — a header near the end of the
/// list can sit no higher than the scroll stop, so a fixed 760 line
/// is unreachable at 1080 px tall).
fn click_header_into_view(
    harness: &mut Harness<'_, PdfApp>,
    category: &str,
    viewport_h: f32,
) {
    let in_view_y = viewport_h - 40.0;
    // M21: only click once the header has stopped moving (same y as
    // last frame). With 40 tools the page is taller, so the last
    // headers need a scroll right before the click — clicking
    // mid-animation moves the header between press and release and
    // the click lands nowhere (Edit & Secure stayed collapsed at
    // 1920x1080, rendered 30 instead of 40).
    let mut last_y: Option<f32> = None;
    for _ in 0..20 {
        let headers: Vec<_> = harness.get_all_by_label_contains(category).collect();
        assert_eq!(
            headers.len(),
            1,
            "expected exactly one Browse header for {category}, got {}",
            headers.len()
        );
        let center = headers[0].rect().center();
        if center.y < in_view_y {
            if last_y.is_some_and(|y| (y - center.y).abs() < 0.5) {
                headers[0].click();
                harness.step();
                return;
            }
            last_y = Some(center.y);
            harness.step();
            continue;
        }
        last_y = Some(center.y);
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

// ---------------------------------------------------------------------------
// 1. Run button: rendered fill + size, 1280×800 and 1920×1080
// ---------------------------------------------------------------------------

fn run_button_fill_case(size: [f32; 2], tag: &str) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized(size, Language::English);
    use_temp_state(&mut harness, &dir);
    harness.step();
    merge_with_two_files(&mut harness, &dir);
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-01"));
    let run = harness
        .state()
        .measurements()
        .run_button_rect
        .expect("run button rect");
    eprintln!(
        "[{tag}] Merge Run button rect: x {:.0}..{:.0} y {:.0}..{:.0} ({:.0}x{:.0})",
        run.min.x,
        run.max.x,
        run.min.y,
        run.max.y,
        run.width(),
        run.height()
    );
    assert!(
        run.width() >= 190.0,
        "[{tag}] Run button must be at least 190 px wide, got {:.0}",
        run.width()
    );
    assert!(
        run.height() >= 40.0,
        "[{tag}] Run button must be at least 40 px tall, got {:.0}",
        run.height()
    );
    // Sample the left strip of the button (the label is centred, so
    // the strip is solid fill): expect accent #2563EB.
    let image = harness.render().expect("kittest render must succeed");
    let s = image_scale(&image, size[0] as u32, size[1] as u32);
    let x0 = ((run.min.x + 4.0) * s) as u32;
    let x1 = ((run.min.x + 44.0) * s) as u32;
    let y0 = ((run.center().y - 8.0) * s) as u32;
    let y1 = ((run.center().y + 8.0) * s) as u32;
    let (frac, total) = fraction_matching(&image, (x0, y0, x1, y1), [0x25, 0x63, 0xEB]);
    eprintln!(
        "[{tag}] Run button fill: {frac:.2} of {total} sampled px are #2563EB"
    );
    assert!(
        frac >= 0.95,
        "[{tag}] Run button fill must be accent #2563EB, only {frac:.2} matched"
    );
}

#[test]
fn run_button_fill_1280x800() {
    run_button_fill_case([1280.0, 800.0], "1280x800");
}

#[test]
fn run_button_fill_1920x1080() {
    run_button_fill_case([1920.0, 1080.0], "1920x1080");
}

// ---------------------------------------------------------------------------
// 2. Most Popular icon boxes: rendered category colours (5 of 6)
// ---------------------------------------------------------------------------

#[test]
fn popular_icon_boxes_match_category_colours() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], Language::English);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    let first = harness
        .state()
        .measurements()
        .popular_first_rect
        .expect("first card rect");
    // Grid geometry (app.rs show_home): 3 columns, 8 px gaps,
    // 84 px tall cards. Card i sits at col i%3, row i/3.
    let card_w = first.width();
    let image = harness.render().expect("kittest render must succeed");
    let s = image_scale(&image, 1280, 800);
    for (i, tool_id) in MOST_POPULAR.iter().enumerate() {
        let tool = tool_by_id(tool_id).expect("popular id must exist");
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let card_x = first.min.x + col * (card_w + 8.0);
        let card_y = first.min.y + row * (84.0 + 8.0);
        // Icon box: 40×40 at (card_x + 10, card centre y - 20).
        // Sample a patch in the icon's bottom-right, on solid
        // category fill: the 19 px abbreviation letters are
        // centred, so their ink ends above icon_y + 27, and the
        // patch at icon_x + 30..34, icon_y + 30..34 is clear of
        // them and well inside the 9 px rounded corner (the old
        // top-left patch sat on the corner arc — with the M12
        // 1140 px cap the fractional card_x put 1–2 of its pixels
        // outside the icon, so T-CMP-01 read 0.88 instead of
        // >= 0.95 although the icon itself was correct).
        let cx = card_x + 10.0 + 20.0;
        let cy = card_y + 42.0;
        let x0 = ((cx + 10.0) * s) as u32;
        let x1 = ((cx + 14.0) * s) as u32;
        let y0 = ((cy + 10.0) * s) as u32;
        let y1 = ((cy + 14.0) * s) as u32;
        let c = category_color(tool.category);
        let (frac, total) = fraction_matching(&image, (x0, y0, x1, y1), [c.r(), c.g(), c.b()]);
        eprintln!(
            "popular {tool_id} ({}, {}) icon fill: {frac:.2} of {total} px are #{:02X}{:02X}{:02X}",
            tool.name,
            tool.category,
            c.r(),
            c.g(),
            c.b()
        );
        assert!(
            frac >= 0.95,
            "icon box for {tool_id} must be category colour #{:02X}{:02X}{:02X}, only {frac:.2} matched",
            c.r(),
            c.g(),
            c.b()
        );
    }
}

// ---------------------------------------------------------------------------
// 3. Favourite star: rendered fill is gold #FBBF24
// ---------------------------------------------------------------------------

#[test]
fn favourite_star_fill_is_gold() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1280.0, 800.0], Language::English);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    harness.state_mut().toggle_favourite("T-ORG-01");
    harness.step();
    harness.step();
    assert!(harness.state().is_favourite("T-ORG-01"));
    let first = harness
        .state()
        .measurements()
        .popular_first_rect
        .expect("first card rect");
    // Star: 18×18 at (max.x - 26, min.y + 8). Sample the centre
    // 8×8 patch — the filled convex polygon covers it.
    let image = harness.render().expect("kittest render must succeed");
    let s = image_scale(&image, 1280, 800);
    let cx = first.max.x - 26.0 + 9.0;
    let cy = first.min.y + 8.0 + 9.0;
    let x0 = ((cx - 4.0) * s) as u32;
    let x1 = ((cx + 4.0) * s) as u32;
    let y0 = ((cy - 4.0) * s) as u32;
    let y1 = ((cy + 4.0) * s) as u32;
    let (frac, total) = fraction_matching(&image, (x0, y0, x1, y1), [0xFB, 0xBF, 0x24]);
    eprintln!("favourite star fill: {frac:.2} of {total} sampled px are #FBBF24");
    assert!(
        frac >= 0.8,
        "favourited star must be gold #FBBF24, only {frac:.2} matched"
    );
}

// ---------------------------------------------------------------------------
// 4. Browse >= 18 cards at 1920×1080
// ---------------------------------------------------------------------------

#[test]
fn browse_grid_at_least_18_cards_1920x1080() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized([1920.0, 1080.0], Language::English);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    expand_all_browse(&mut harness, Language::English, 1080.0);
    let rendered = harness.state().measurements().browse_cards_rendered;
    eprintln!("Browse cards rendered at 1920x1080, all categories open: {rendered}");
    assert!(
        rendered >= 18,
        "expected at least 18 Browse cards at 1920x1080, got {rendered}"
    );
    assert_eq!(rendered, 40, "all six categories hold 40 tools, got {rendered}");
}

// ---------------------------------------------------------------------------
// 5. Screenshot evidence matrix: Home / Merge / Browse × EN / AR / DE
//    × 1280×800 / 1920×1080
// ---------------------------------------------------------------------------

fn shot_case(size: [f32; 2], lang: Language, lang_tag: &str, size_tag: &str) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_sized(size, lang);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Home);
    save_shot(
        &mut harness,
        &format!("home-{size_tag}-{lang_tag}.png"),
    );
    // Merge page with 2 files (enabled Run button, file rows).
    merge_with_two_files(&mut harness, &dir);
    save_shot(
        &mut harness,
        &format!("merge-{size_tag}-{lang_tag}.png"),
    );
    // Back Home, expand all Browse categories, scroll the grid
    // into view, screenshot.
    harness.state_mut().go_home();
    harness.step();
    harness.step();
    expand_all_browse(&mut harness, lang, size[1]);
    scroll_down(&mut harness, 6);
    save_shot(
        &mut harness,
        &format!("browse-{size_tag}-{lang_tag}.png"),
    );
}

#[test]
fn evidence_screenshots_1280x800() {
    shot_case([1280.0, 800.0], Language::English, "en", "1280");
    shot_case([1280.0, 800.0], Language::Arabic, "ar", "1280");
    shot_case([1280.0, 800.0], Language::German, "de", "1280");
}

#[test]
fn evidence_screenshots_1920x1080() {
    shot_case([1920.0, 1080.0], Language::English, "en", "1920");
    shot_case([1920.0, 1080.0], Language::Arabic, "ar", "1920");
    shot_case([1920.0, 1080.0], Language::German, "de", "1920");
}
