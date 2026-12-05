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

//! Spike C — egui RTL (Arabic) verification
//! (architecture-spec §6.4 / U12, ui-spec §8.3, arch §9.3 i18n screen
//! tests).
//!
//! Two layers of proof:
//!
//! 1. **epaint shaping probes** (no window): drive `epaint::text::Fonts`
//!    directly and inspect the laid-out glyphs — coverage (`has_glyph`),
//!    joining (a shaped Arabic word is narrower than the sum of its
//!    isolated letters, and its glyphs come back in RTL visual order),
//!    and the absence of paragraph-level bidi reordering.
//! 2. **kittest UI tests** (headless): switch the real app to Arabic /
//!    German, assert the RTL layout state the spike implemented
//!    (options panel side, Run button side, key widgets present, no
//!    panic), assert the above-the-fold rule still holds, and save
//!    screenshots to the OS temp dir via `Harness::render()`.
//!
//! The screenshots are produced headless by kittest — no Xvfb needed
//! for them. The real-window cross-check under Xvfb is a manual step
//! recorded in docs/spike-c-egui-rtl.md.
//!
//! Screenshots used to be written into `docs/` (next to the frozen
//! spike-C record `docs/spike-c-merge-ar.png`), but the render is not
//! byte-stable across runs, so every test run dirtied the committed
//! file (M9 fix). Tests now write to the temp dir; the spike record
//! in `docs/` is frozen evidence and is never rewritten by a test.
//!
//! The kittest harness defaults to `MissingGlyphPolicy::Panic`, which
//! is kept here on purpose: any Arabic glyph the installed fonts lack
//! fails the test loudly instead of rendering silent tofu.

use std::path::PathBuf;
use std::time::Duration;

use egui::epaint::Color32;
use egui::epaint::text::{
    FontData, FontDefinitions, FontFamily, FontId, Fonts, LayoutJob, MissingGlyphPolicy,
};
use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::{PdfApp, Screen};
use pdf_all_in_one_247::i18n::{self, Language};
use std::sync::Arc;
use tempfile::TempDir;

/// Where a kittest screenshot goes: the OS temp dir, never `docs/`
/// (see the module docs — the committed spike record must stay
/// frozen, and the render is not byte-stable across runs).
fn screenshot_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("pdf-all-in-one-247-kittest");
    std::fs::create_dir_all(&dir).expect("create kittest temp dir");
    dir.join(name)
}

// ---------------------------------------------------------------------------
// 1. epaint shaping probes
// ---------------------------------------------------------------------------

/// Lay out one line and return (char, x position, advance width) per
/// glyph, in the order egui places them (left to right on screen).
fn layout_glyphs(fonts: &mut Fonts, text: &str, font_id: FontId) -> Vec<(char, f32, f32)> {
    let job = LayoutJob::simple_singleline(text.to_string(), font_id, Color32::WHITE);
    let galley = fonts.with_pixels_per_point(1.0).layout_job(job);
    galley
        .rows
        .iter()
        .flat_map(|placed| {
            placed
                .row
                .glyphs
                .iter()
                .map(|g| (g.chr, g.pos.x, g.advance_width))
        })
        .collect()
}

fn proportional_id() -> FontId {
    FontId::new(14.0, FontFamily::Proportional)
}

/// The default egui fonts have no Arabic glyphs at all.
///
/// (a) `has_glyph` is false for Arabic letters (and true for Latin, as
/// a control). (b) With the Tofu policy the layout still succeeds —
/// tofu boxes, no crash. (c) With the Panic policy the layout panics,
/// naming the missing character. The panic is the behaviour spike E
/// hit in the harness; the app default is Tofu (see i18n.rs docs).
#[test]
fn default_fonts_have_no_arabic_glyphs() {
    let arabic = "دمج";
    let mut fonts = Fonts::new(Default::default(), FontDefinitions::default());
    let id = proportional_id();
    assert!(
        fonts.has_glyph(&id, 'A'),
        "control: default fonts must have Latin glyphs"
    );
    for c in arabic.chars() {
        assert!(
            !fonts.has_glyph(&id, c),
            "default fonts unexpectedly have a glyph for Arabic {c:?}"
        );
    }

    // Tofu policy: layout succeeds (tofu boxes), no panic.
    // NOTE: 5 glyph slots for 3 chars, not 3 — see below: egui emits
    // the 3 shaped (here tofu) slots plus 2 zero-width continuation
    // slots, because its continuation accounting assumes clusters
    // arrive in increasing byte order and harfrust returns RTL glyphs
    // in decreasing cluster order. The extra slots are zero-width and
    // do not affect the rendered width.
    let mut tofu = Fonts::new(Default::default(), FontDefinitions::default());
    tofu.set_missing_glyph_policy(MissingGlyphPolicy::Tofu);
    let glyphs = layout_glyphs(&mut tofu, arabic, id.clone());
    assert_eq!(
        glyphs.len(),
        5,
        "RTL text yields 3 shaped slots + 2 zero-width continuation slots, got {:?}",
        glyphs
    );
    assert!(
        glyphs[3].2 == 0.0 && glyphs[4].2 == 0.0,
        "the last two slots must be zero-width continuations, got {:?}",
        glyphs
    );

    // Panic policy: layout panics naming the missing glyph.
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut panic_fonts = Fonts::new(Default::default(), FontDefinitions::default());
        panic_fonts.set_missing_glyph_policy(MissingGlyphPolicy::Panic);
        layout_glyphs(&mut panic_fonts, arabic, id.clone())
    }));
    assert!(
        panicked.is_err(),
        "layout under the Panic policy should panic on a missing Arabic glyph"
    );
}

/// With Noto Naskh Arabic installed, an Arabic word is SHAPED:
/// its glyphs come back in RTL visual order (first glyph on screen is
/// the LAST logical character) and the joined word is narrower than
/// the sum of its isolated letters.
#[test]
fn arabic_word_is_shaped_with_naskh_font() {
    let bytes = i18n::load_arabic_font_bytes()
        .expect("spike font missing — Noto Naskh Arabic must be installed on this VM");
    let mut defs = FontDefinitions::default();
    defs.font_data.insert(
        i18n::ARABIC_FONT_NAME.to_owned(),
        Arc::new(FontData::from_owned(bytes)),
    );
    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .push(i18n::ARABIC_FONT_NAME.to_owned());
    let mut fonts = Fonts::new(Default::default(), defs);
    fonts.set_missing_glyph_policy(MissingGlyphPolicy::Panic);
    let id = proportional_id();

    // Word under test: "دمج" (d-m-j), the "Merge" root — 3 logical chars.
    let word = "دمج";
    for c in word.chars() {
        assert!(fonts.has_glyph(&id, c), "Naskh must cover {c:?}");
    }
    let glyphs = layout_glyphs(&mut fonts, word, id.clone());
    // 5 slots, not 3: the 3 shaped glyphs plus 2 zero-width
    // continuation glyphs. egui's continuation accounting assumes
    // clusters arrive in increasing byte order; harfrust returns RTL
    // glyphs in decreasing cluster order, so the end-of-run flush
    // (text_layout.rs `emit_continuation_glyphs`, range 0..len with
    // only the last cluster counted) emits 2 spurious zero-width
    // slots. They are invisible (advance 0) but they break egui's own
    // "one glyph slot per char" invariant — a cursor/selection hazard
    // for editable Arabic text (see docs/spike-c-egui-rtl.md §3.3).
    assert_eq!(
        glyphs.len(),
        5,
        "expected 3 shaped + 2 continuation slots, got {:?}",
        glyphs
    );
    assert!(
        glyphs[3].2 == 0.0 && glyphs[4].2 == 0.0,
        "slots 4-5 must be zero-width continuations, got {:?}",
        glyphs
    );
    assert_eq!(
        glyphs[3].0, 'م',
        "first continuation slot carries the 2nd char, got {:?}",
        glyphs
    );
    assert_eq!(
        glyphs[4].0, 'ج',
        "second continuation slot carries the 3rd char, got {:?}",
        glyphs
    );
    // RTL visual order: the leftmost glyph on screen is the LAST
    // logical character (ج), not the first (د).
    assert_eq!(
        glyphs[0].0,
        'ج',
        "first glyph on screen should be the last logical char (RTL visual order); got {:?}",
        glyphs.iter().map(|g| g.0).collect::<Vec<_>>()
    );
    assert_eq!(
        glyphs[2].0, 'د',
        "last glyph on screen should be the first logical char"
    );
    // x positions increase left to right.
    assert!(glyphs[0].1 < glyphs[1].1 && glyphs[1].1 < glyphs[2].1);
    // Joining: the shaped word is narrower than its isolated letters.
    // (The continuation slots contribute 0 advance, so summing all
    // slots is the same as summing the shaped ones.)
    let joined: f32 = glyphs.iter().map(|g| g.2).sum();
    let mut isolated = 0.0f32;
    for c in word.chars() {
        let single = layout_glyphs(&mut fonts, &c.to_string(), id.clone());
        assert_eq!(single.len(), 1);
        isolated += single[0].2;
    }
    eprintln!(
        "shaped 'دمج' width={:.2} isolated-sum={:.2}",
        joined, isolated
    );
    assert!(
        joined < isolated,
        "shaped word ({:.2}) should be narrower than isolated letters ({:.2}) — letters did not join",
        joined,
        isolated
    );

    // Second word, all four letters joining (م-ح-م-د): the shaped
    // form must be clearly narrower than the isolated letters.
    // ("دمج" joins weakly — د does not join to the left — so its
    // delta is small; محمد is the stronger joining proof.)
    let word2 = "محمد";
    let glyphs2 = layout_glyphs(&mut fonts, word2, id.clone());
    assert_eq!(
        glyphs2[0].0,
        'د',
        "first glyph on screen should be the last logical char, got {:?}",
        glyphs2.iter().map(|g| g.0).collect::<Vec<_>>()
    );
    let joined2: f32 = glyphs2.iter().map(|g| g.2).sum();
    let mut isolated2 = 0.0f32;
    for c in word2.chars() {
        let single = layout_glyphs(&mut fonts, &c.to_string(), id.clone());
        assert_eq!(single.len(), 1);
        isolated2 += single[0].2;
    }
    eprintln!(
        "shaped 'محمد' width={:.2} isolated-sum={:.2}",
        joined2, isolated2
    );
    assert!(
        joined2 < isolated2,
        "shaped 'محمد' ({:.2}) should be narrower than isolated letters ({:.2})",
        joined2,
        isolated2
    );
}

/// egui does NOT do paragraph-level bidi reordering.
///
/// "دمج PDF 2" (Arabic word, Latin "PDF", digit) laid out by egui
/// keeps the runs in LOGICAL order on screen: the Arabic word sits on
/// the LEFT and the digit on the RIGHT. Correct Unicode bidi for an
/// RTL paragraph would put the digit leftmost and the Arabic word
/// rightmost. Each run is shaped correctly on its own (see the test
/// above); the runs are not reordered across the line.
/// Font-plan probe for the other Latin/Cyrillic languages: does
/// egui's default font (Ubuntu-Light) cover Vietnamese, German,
/// Spanish and Russian glyphs, or does the font plan need an extra
/// Latin/Cyrillic face? (CJK and Devanagari need separate Noto faces
/// — see the report — this probe only covers what the default font
/// is supposed to carry.)
#[test]
fn default_fonts_cover_latin_cyrillic_vietnamese() {
    let mut fonts = Fonts::new(Default::default(), FontDefinitions::default());
    let id = FontId::new(14.0, FontFamily::Proportional);
    // Latin + Cyrillic: the default font (Ubuntu-Light) covers these.
    for (label, c) in [
        ("German ß", 'ß'),
        ("German ä", 'ä'),
        ("Spanish ñ", 'ñ'),
        ("French é", 'é'),
        ("Portuguese ã", 'ã'),
        ("Russian ж", 'ж'),
        ("Russian Я", 'Я'),
    ] {
        let has = fonts.has_glyph(&id, c);
        eprintln!(
            "default font has {} ({:?} U+{:04X}): {}",
            label, c, c as u32, has
        );
        assert!(has, "default font lacks {} {:?}", label, c);
    }
    // Vietnamese: the default font does NOT cover precomposed
    // Vietnamese vowels with stacked diacritics (U+1EC7 ệ). This is
    // a real font-plan finding — Vietnamese needs an extra face
    // (e.g. Noto Sans, OFL 1.1) in the shipped font set; the
    // assertion below pins the gap so a future font change is
    // caught rather than silently assumed. Coverage is partial,
    // not absent: Đ (U+0110) IS covered, so the gap is per-glyph.
    for (label, c, expect) in [
        ("Vietnamese ệ", 'ệ', false),
        ("Vietnamese Đ", 'Đ', true),
        ("Vietnamese ơ", 'ơ', true),
    ] {
        let has = fonts.has_glyph(&id, c);
        eprintln!(
            "default font has {} ({:?} U+{:04X}): {} (expected {})",
            label, c, c as u32, has, expect
        );
        assert_eq!(
            has, expect,
            "default font coverage changed for {} {:?}",
            label, c
        );
    }
}

#[test]
fn mixed_arabic_latin_is_not_bidi_reordered() {
    let bytes = i18n::load_arabic_font_bytes().expect("spike font missing");
    let mut defs = FontDefinitions::default();
    defs.font_data.insert(
        i18n::ARABIC_FONT_NAME.to_owned(),
        Arc::new(FontData::from_owned(bytes)),
    );
    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .push(i18n::ARABIC_FONT_NAME.to_owned());
    let mut fonts = Fonts::new(Default::default(), defs);
    fonts.set_missing_glyph_policy(MissingGlyphPolicy::Panic);
    let id = proportional_id();

    let text = "دمج PDF 2";
    let glyphs = layout_glyphs(&mut fonts, text, id);
    // 11 slots: 3 shaped Arabic + 2 zero-width Arabic continuations
    // (see the test above) + space + P D F + space + 2. Spaces are
    // filtered out below; the non-space sequence is 9 long.
    assert_eq!(
        glyphs.len(),
        11,
        "expected 11 glyph slots, got {:?}",
        glyphs.iter().map(|g| g.0).collect::<Vec<_>>()
    );
    let shown: Vec<char> = glyphs
        .iter()
        .map(|g| g.0)
        .filter(|c| !c.is_whitespace())
        .collect();
    eprintln!("mixed layout, left-to-right glyph chars: {:?}", shown);
    // Arabic word first on screen (left), digit last (right) — the
    // logical order, not the bidi visual order.
    assert_eq!(
        shown.first(),
        Some(&'ج'),
        "Arabic word should be leftmost (no bidi reorder)"
    );
    assert_eq!(
        shown.last(),
        Some(&'2'),
        "digit should be rightmost (no bidi reorder)"
    );
    // Within the Arabic run the letters are still in RTL visual order.
    assert_eq!(&shown[0..3], &['ج', 'م', 'د']);
    // Slots 4-5 are the zero-width continuation glyphs of the Arabic run.
    assert_eq!(&shown[3..5], &['م', 'ج']);
    assert_eq!(
        glyphs[3].2, 0.0,
        "first continuation slot must be zero-width"
    );
    assert_eq!(
        glyphs[4].2, 0.0,
        "second continuation slot must be zero-width"
    );
    // The Latin run keeps its own logical order, after the Arabic run.
    assert_eq!(&shown[5..8], &['P', 'D', 'F']);
}

// ---------------------------------------------------------------------------
// 2. kittest UI tests + screenshots
// ---------------------------------------------------------------------------

fn harness_lang(lang: Language) -> Harness<'static, PdfApp> {
    // Accessibility check off, as in spike E: the prototype's small
    // text buttons and bare text fields have no accessible names yet
    // (spec §9.2 gap, recorded in docs/spike-e-egui-proto.md).
    // The harness's Panic glyph policy is deliberately KEPT: any
    // Arabic glyph the installed fonts lack must fail loudly.
    Harness::builder()
        .with_size([1280.0, 800.0])
        .with_accessibility_check(false)
        .build_eframe(move |cc| {
            let report = i18n::install_spike_fonts(&cc.egui_ctx);
            assert!(
                report.arabic_font_found,
                "spike font missing at {}",
                report.arabic_font_path
            );
            PdfApp::with_language(lang)
        })
}

/// Save the current harness frame as a PNG under the temp dir.
fn save_screenshot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = screenshot_path(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("screenshot saved: {}", path.display());
}

/// Copy a repo fixture into the temp dir under `as_name` and return
/// its new path. Jobs run against temp copies, never the fixtures in
/// place, and usage data goes to a temp file (hermetic, §9.3).
fn copy_fixture_as(dir: &TempDir, name: &str, as_name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(src.exists(), "fixture missing: {}", src.display());
    let dest = dir.path().join(as_name);
    std::fs::copy(&src, &dest).expect("copy fixture");
    dest
}

/// Point a fresh app at a temp usage file and a temp output folder.
fn use_temp_state(harness: &mut Harness<'_, PdfApp>, dir: &TempDir) {
    let app = harness.state_mut();
    app.use_test_usage(dir.path().join("usage.json"));
    app.set_output_dir_for_test(dir.path().to_path_buf());
}

fn assert_above_the_fold(harness: &Harness<'_, PdfApp>, lang: &str) {
    let m = harness.state().measurements();
    let viewport = m.viewport_height;
    assert!(
        viewport > 790.0 && viewport < 810.0,
        "[{lang}] viewport height should be ~800, got {viewport}"
    );
    for (name, rect) in [
        ("search field", m.search_rect),
        ("drop zone", m.drop_zone_rect),
        ("task chips", m.chips_rect),
        ("first Most Popular card (Merge)", m.popular_first_rect),
    ] {
        let rect = rect.expect("measurement should be recorded");
        assert!(
            rect.max.y <= viewport,
            "[{lang}] {name} bottom ({}) is below the fold (viewport {viewport})",
            rect.max.y
        );
        eprintln!("[{lang}] {name}: y {:.0}..{:.0}", rect.min.y, rect.max.y);
    }
}

#[test]
fn arabic_home_renders_rtl() {
    let mut harness = harness_lang(Language::Arabic);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Home);
    assert!(harness.state().is_rtl());

    // Key Arabic widgets are present (a missing glyph would already
    // have panicked under the harness's Panic policy).
    //
    // M11f: the count-based query is the right one here — the Merge
    // name now appears TWICE ("دمج PDF" on the Most Popular card AND
    // on the Browse card, since Browse cards are localised too), and
    // the single-match `query_by_label_contains` panics on two
    // matches. The intent is unchanged: the Arabic label is present.
    for needle in [
        "دمج PDF",            // Merge card
        "الأكثر استخداماً",     // Most Popular heading
        "أسقط ملفات PDF هنا", // drop zone
        "الإعدادات",           // Settings button
    ] {
        assert!(
            harness.query_all_by_label_contains(needle).count() >= 1,
            "Arabic home should contain {needle:?}"
        );
    }
    // The app name stays Latin (ui-spec §8.3: format names / the app
    // mark do not flip).
    assert!(
        harness
            .query_all_by_label_contains("PDF All in One 247")
            .count()
            >= 1,
        "app name must stay Latin"
    );
    // The Most Popular card for Merge is the rightmost card in its row
    // (mirrored grid): its left edge is past the viewport centre.
    let m = harness.state().measurements();
    let first = m.popular_first_rect.expect("first card rect");
    eprintln!(
        "arabic Merge card rect: x {:.0}..{:.0} (viewport 1280)",
        first.min.x, first.max.x
    );
    assert!(
        first.min.x > 640.0,
        "in RTL the Merge card must be in the right-hand column, got x {:.0}..{:.0}",
        first.min.x,
        first.max.x
    );
    // Chips row: the first chip is rightmost, so the row spans the
    // full width starting near x=0 and the first chip's rect is right.
    assert_above_the_fold(&harness, "ar");
    save_screenshot(&mut harness, "spike-c-home-ar.png");
}

#[test]
fn arabic_merge_page_options_left_run_left() {
    // M7: the fake files are gone — run the real Merge job on temp
    // copies of the fixtures, named a.pdf / b.pdf so the file-row
    // assertions below keep working.
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_lang(Language::Arabic);
    use_temp_state(&mut harness, &dir);
    harness.step();
    harness.state_mut().open_tool("T-ORG-01");
    let a = copy_fixture_as(&dir, "spike-b-base-2page.pdf", "a.pdf");
    let b = copy_fixture_as(&dir, "spike-b-base-3page.pdf", "b.pdf");
    harness.state_mut().add_paths("T-ORG-01", vec![a, b]);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Tool("T-ORG-01"));

    // Options panel is on the LEFT in RTL (ui-spec §8.3).
    let m = harness.state().measurements();
    assert_eq!(m.options_panel_side, Some("left"));
    let panel = m.options_panel_rect.expect("options panel rect");
    eprintln!(
        "arabic options panel rect: x {:.0}..{:.0}",
        panel.min.x, panel.max.x
    );
    assert!(
        panel.min.x < 5.0,
        "RTL options panel must hug the left edge, got x {:.0}",
        panel.min.x
    );
    // Run button is bottom-LEFT in RTL (ui-spec §8.3).
    let run = m.run_button_rect.expect("run button rect");
    eprintln!(
        "arabic Run button rect: x {:.0}..{:.0}",
        run.min.x, run.max.x
    );
    assert!(
        run.max.x < 640.0,
        "RTL Run button must be in the left half, got x {:.0}..{:.0}",
        run.min.x,
        run.max.x
    );
    // Arabic Run label + Arabic file rows are present.
    assert!(
        harness.query_all_by_label_contains("دمج ملفات PDF").count() >= 1,
        "Arabic Run label not found"
    );
    assert!(
        harness
            .query_all_by_label_contains("الخطوة 1 — إضافة الملفات")
            .count()
            >= 1,
        "Arabic Step 1 heading not found"
    );
    // File rows show the Latin file name + LTR size inside RTL text.
    assert!(
        harness.query_all_by_label_contains("a.pdf").count() >= 1,
        "file row should keep the Latin file name"
    );

    // Run the job: the result panel appears in Arabic too, with a
    // real merged output file (5 pages, named after the first input).
    assert!(
        harness.state_mut().start_run(),
        "Run with 2 files must start"
    );
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        harness.step();
        if harness.state().result_for("T-ORG-01").is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        harness.state().result_for("T-ORG-01").is_some(),
        "result panel did not appear within 60 s"
    );
    let result = harness.state().result_for("T-ORG-01").unwrap().clone();
    assert_eq!(result.output_name, "a-merged.pdf");
    assert_eq!(result.pages, Some(5));
    assert!(
        result.path.exists(),
        "output file must exist: {}",
        result.path.display()
    );
    harness.step();
    assert!(
        harness
            .query_all_by_label_contains("تم — ملفك جاهز")
            .count()
            >= 1,
        "Arabic result heading not found"
    );
    save_screenshot(&mut harness, "spike-c-merge-ar.png");
}

#[test]
fn german_home_long_strings() {
    let mut harness = harness_lang(Language::German);
    harness.step();
    harness.step();
    assert_eq!(harness.state().screen(), Screen::Home);
    assert!(!harness.state().is_rtl());

    for needle in [
        "PDF-Dateien zusammenführen",
        "Am beliebtesten",
        "PDF-Dateien hier ablegen",
        "Nach Kategorie durchsuchen",
    ] {
        assert!(
            harness.query_all_by_label_contains(needle).count() >= 1,
            "German home should contain {needle:?}"
        );
    }
    // Overflow probe: the six long German chips in one horizontal row.
    // M7 fix: the chips row wraps instead of overflowing (spike C
    // defect) — assert zero overflow, not just report it.
    let m = harness.state().measurements();
    let chips = m.chips_rect.expect("chips rect");
    eprintln!(
        "german chips row: x {:.0}..{:.0} (viewport 1280); overflow = {:.0} px",
        chips.min.x,
        chips.max.x,
        (chips.max.x - 1280.0).max(0.0)
    );
    assert!(
        chips.max.x <= 1280.0,
        "German chips row must not overflow the 1280 px viewport, got x ..{:.0}",
        chips.max.x
    );
    assert_above_the_fold(&harness, "de");
    save_screenshot(&mut harness, "spike-c-home-de.png");
}
