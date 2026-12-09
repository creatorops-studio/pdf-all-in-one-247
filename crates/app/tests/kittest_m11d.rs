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

//! M11d — full UI pass (approved palette, density, status bar,
//! Browse grid): kittest tests.
//!
//! 1. The Run button on the Merge page is at least 190×40 px.
//! 2. With every Browse category expanded, at least 18 Browse cards
//!    are rendered at 1280×800 (was ~6–8 tools per screen with the
//!    old one-text-button-per-row list).
//! 3. Clicking the favourite star on the Most Popular Merge card
//!    toggles the favourite instead of opening the tool.
//! 4. The approved palette values + the two-letter icon
//!    abbreviations (plain unit tests).
//! 5. Screenshots of Home and the Merge page, saved to the OS temp
//!    dir for eyeballing against the approved mockup
//!    (~/workspace/pdf-ui-mockup/mockup.html) — same pattern as the
//!    spike-C screenshots, never into `docs/`.

use std::path::PathBuf;

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen, Theme, apply_theme, category_color, tool_abbrev};
use tempfile::TempDir;

fn harness_1280x800() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_accessibility_check(false)
        .build_eframe(|_cc| PdfApp::default())
}

fn use_temp_state(harness: &mut Harness<'_, PdfApp>, dir: &TempDir) {
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
}

/// Where a kittest screenshot goes: the OS temp dir, never `docs/`
/// (the render is not byte-stable across runs).
fn screenshot_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("pdf-all-in-one-247-kittest");
    std::fs::create_dir_all(&dir).expect("create kittest temp dir");
    dir.join(name)
}

fn save_screenshot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = screenshot_path(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("screenshot saved: {}", path.display());
}

/// Simulate a primary click at an arbitrary position (the star has
/// no accesskit node of its own — it is painted).
fn click_at(harness: &mut Harness<'_, PdfApp>, pos: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(pos));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
}

/// Click a Browse category header, scrolling it into view first:
/// a header below the fold does not receive clicks (the ScrollArea
/// clips input to the viewport), so scroll until its centre is in
/// the top part of the window, then click it.
fn click_header_into_view(harness: &mut Harness<'_, PdfApp>, category: &str) {
    // M21: only click once the header has stopped moving (same y as
    // last frame). With 38 tools the page is taller, so the last
    // headers need a scroll right before the click — clicking
    // mid-animation moves the header between press and release and
    // the click lands nowhere (Edit & Secure stayed collapsed).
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
        // The central panel ends at y=774 (800 - 26 status bar), and
        // the scroll stops once the content bottom hits it, so a
        // header near the end can sit at y~725 and go no higher —
        // 760 (not 700) is the reachable "in view" line.
        if center.y < 760.0 {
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
            // Negative Y moves the content up, revealing what is below.
            delta: egui::vec2(0.0, -300.0),
            modifiers: egui::Modifiers::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        harness.step();
    }
    panic!("header {category} never scrolled into view");
}

#[test]
fn run_button_min_size_on_merge_page() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.state_mut().open_tool("T-ORG-01");
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-01"));
    let run = harness
        .state()
        .measurements()
        .run_button_rect
        .expect("run button rect");
    eprintln!(
        "Merge Run button rect: x {:.0}..{:.0} y {:.0}..{:.0} ({:.0}x{:.0})",
        run.min.x,
        run.max.x,
        run.min.y,
        run.max.y,
        run.width(),
        run.height()
    );
    assert!(
        run.width() >= 190.0,
        "Run button must be at least 190 px wide, got {:.0}",
        run.width()
    );
    assert!(
        run.height() >= 40.0,
        "Run button must be at least 40 px tall, got {:.0}",
        run.height()
    );
}

#[test]
fn browse_grid_shows_at_least_18_cards() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    // Only the first category is open by default — expand the other
    // five by clicking their headers. Headers below the fold cannot
    // be clicked (the ScrollArea clips input there), so scroll each
    // one into view first.
    for category in [
        "Convert to PDF",
        "Convert from PDF",
        "Edit & Annotate",
        "Optimize & Repair",
        "Secure & Share",
    ] {
        click_header_into_view(&mut harness, category);
    }
    harness.step();
    let rendered = harness.state().measurements().browse_cards_rendered;
    eprintln!("Browse cards rendered with all categories open: {rendered}");
    assert!(
        rendered >= 18,
        "expected at least 18 Browse cards at once, got {rendered}"
    );
    assert_eq!(
        rendered, 38,
        "all six categories hold 38 tools in total, got {rendered}"
    );
}

#[test]
fn star_click_toggles_favourite_without_opening() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    assert!(!harness.state().is_favourite("T-ORG-01"));
    // The star is painted at the top-right corner of the first Most
    // Popular card: 18×18 px at (max.x - 26, min.y + 8).
    let first = harness
        .state()
        .measurements()
        .popular_first_rect
        .expect("first card rect");
    let star_center = egui::pos2(first.max.x - 17.0, first.min.y + 17.0);
    click_at(&mut harness, star_center);
    harness.step();
    harness.step();
    assert_eq!(
        harness.state().screen(),
        Screen::Home,
        "a star click must not open the tool"
    );
    assert!(
        harness.state().is_favourite("T-ORG-01"),
        "a star click must toggle the favourite on"
    );
    // Clicking the card body (away from the star) still opens it.
    let body_center = egui::pos2(first.min.x + 120.0, first.center().y);
    click_at(&mut harness, body_center);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-01"));
}

#[test]
fn approved_palette_and_abbreviations() {
    // The approved palette (boss decision 2026-12-05 10:45).
    assert_eq!(
        category_color("Organize Pages"),
        egui::Color32::from_rgb(0x8B, 0x5C, 0xF6)
    );
    assert_eq!(
        category_color("Convert to PDF"),
        egui::Color32::from_rgb(0x3B, 0x82, 0xF6)
    );
    assert_eq!(
        category_color("Convert from PDF"),
        egui::Color32::from_rgb(0x06, 0xB6, 0xD4)
    );
    assert_eq!(
        category_color("Edit & Annotate"),
        egui::Color32::from_rgb(0xF5, 0x9E, 0x0B)
    );
    assert_eq!(
        category_color("Optimize & Repair"),
        egui::Color32::from_rgb(0x22, 0xC5, 0x5E)
    );
    assert_eq!(
        category_color("Secure & Share"),
        egui::Color32::from_rgb(0xF4, 0x3F, 0x5E)
    );
    assert_eq!(
        category_color("No Such Category"),
        egui::Color32::from_rgb(0x25, 0x63, 0xEB),
        "unknown categories fall back to the accent"
    );
    // Two-letter icon abbreviations.
    assert_eq!(tool_abbrev("Merge PDF"), "MP");
    assert_eq!(tool_abbrev("PDF to Word"), "PW");
    assert_eq!(tool_abbrev("JPG to PDF"), "JP");
    assert_eq!(tool_abbrev("OCR PDF"), "OP");
    assert_eq!(tool_abbrev("Duplicate & Organize"), "DO");
}

#[test]
fn theme_applies_without_panic() {
    // `apply_theme` on a bare context must not panic and must set
    // the approved values (checked through the context's style).
    // M16: both themes — Dark keeps the M14 mockup values, Light
    // paints the new light palette (light-grey panel, white cards).
    let ctx = egui::Context::default();
    apply_theme(&ctx, Theme::Dark);
    let style = ctx.style_of(ctx.theme());
    assert_eq!(
        style.visuals.selection.bg_fill,
        egui::Color32::from_rgb(0x25, 0x63, 0xEB)
    );
    assert_eq!(
        style.visuals.widgets.hovered.bg_fill,
        egui::Color32::from_rgb(0x25, 0x63, 0xEB)
    );
    assert_eq!(style.spacing.item_spacing, egui::vec2(6.0, 4.0));
    assert_eq!(style.spacing.button_padding, egui::vec2(10.0, 6.0));
    assert_eq!(
        style.visuals.panel_fill,
        egui::Color32::from_rgb(0x1E, 0x1E, 0x1E)
    );
    // Dark body text is the palette value = egui's dark default.
    assert_eq!(
        style.visuals.text_color(),
        egui::Color32::from_rgb(0x8C, 0x8C, 0x8C)
    );
    apply_theme(&ctx, Theme::Light);
    let style = ctx.style_of(ctx.theme());
    assert_eq!(
        style.visuals.panel_fill,
        egui::Color32::from_rgb(0xF5, 0xF5, 0xF5)
    );
    assert_eq!(
        style.visuals.window_fill,
        egui::Color32::from_rgb(0xFF, 0xFF, 0xFF)
    );
    assert_eq!(
        style.visuals.selection.bg_fill,
        egui::Color32::from_rgb(0x25, 0x63, 0xEB)
    );
    // Light text is the palette value #1F2937 (14.7:1 on white) —
    // NOT egui's light default #505050 and NOT black.
    assert_eq!(
        style.visuals.text_color(),
        egui::Color32::from_rgb(0x1F, 0x29, 0x37)
    );
}

#[test]
fn m11d_screenshots_home_and_merge() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_1280x800();
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.step();
    save_screenshot(&mut harness, "m11d-home.png");
    harness.state_mut().open_tool("T-ORG-01");
    harness.step();
    harness.step();
    save_screenshot(&mut harness, "m11d-merge.png");
}
