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

//! egui_kittest tests for M19 (boss order 9/12/2026 14:54): the six
//! new Organize/Edit tools — Watermark (T-EDT-04), Page Numbers
//! (T-ORG-25), Delete Pages (T-ORG-06), Extract Pages (T-ORG-05),
//! Crop (T-EDT-03), Header & Footer (T-EDT-06). Each test drives
//! the options panel and the runner end to end and reads the output
//! back with lopdf (stamp text present, original text still present,
//! CropBox/MediaBox values, page counts and order). The engine-level
//! proofs (opacity, rotation, mosaic, layer, facing, formats, dedup,
//! zero-crop) live in `crates/pdf-core/tests/stamp_m19.rs`.
//!
//! The two output renders (Watermark + Page Numbers) need PDFIUM_LIB
//! pointing at a libpdfium.so, as in the rest of the suite.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::PdfApp;
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M19";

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

/// A taller harness for the two long panels (Watermark, Page
/// Numbers): at 800x500 their lower half is clipped, so these two
/// tests run at 800x1000 to get the whole panel in one screenshot.
fn harness_800x1000() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([800.0, 1000.0])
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

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("M19 evidence screenshot saved: {}", path.display());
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
}

fn page_count(path: &PathBuf) -> usize {
    pdf_core::open_and_validate(path)
        .expect("output must open")
        .page_count
}

fn wait_for_result(harness: &mut Harness<'_, PdfApp>, tool_id: &str) {
    let done = step_until(harness, Duration::from_secs(60), |app| {
        app.result_for(tool_id).is_some()
    });
    assert!(done, "result panel did not appear within 60 s");
    assert!(!harness.state().job_running());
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

/// The raw (decoded) content stream of one page, read back with
/// lopdf — the same read-back `stamp_m19.rs` uses, so a stamp the
/// engine claims is checked on disk.
fn page_content(path: &Path, page: u32) -> Vec<u8> {
    let doc = lopdf::Document::load(path).expect("load output");
    let pages = doc.get_pages();
    let id = pages[&page];
    doc.get_page_content(id)
}

fn content_has(path: &Path, page: u32, needle: &[u8]) -> bool {
    page_content(path, page)
        .windows(needle.len())
        .any(|w| w == needle)
}

/// CropBox / MediaBox of one page as [x0, y0, x1, y1] in points.
fn page_box(path: &Path, page: u32, key: &[u8]) -> Vec<f64> {
    let doc = lopdf::Document::load(path).expect("load output");
    let pages = doc.get_pages();
    let id = pages[&page];
    let dict = doc
        .get_object(id)
        .unwrap()
        .as_dict()
        .unwrap()
        .clone();
    let arr = dict.get(key).unwrap().as_array().unwrap();
    arr.iter()
        .map(|v| match v {
            lopdf::Object::Integer(i) => *i as f64,
            lopdf::Object::Real(r) => *r as f64,
            other => panic!("box entry is not a number: {other:?}"),
        })
        .collect()
}

/// Render one output page to a PNG in the evidence dir (needs
/// PDFIUM_LIB, as in the rest of the suite).
fn render_page_png(path: &Path, page_index: u32, name: &str) {
    let bitmap = pdf_core::render::render_page_rgba(path, page_index, 72.0)
        .expect("render output page");
    let image = image::RgbaImage::from_raw(bitmap.width, bitmap.height, bitmap.rgba)
        .expect("bitmap bytes must match width*height*4");
    let out = evidence_dir().join(name);
    image.save(&out).expect("render save must succeed");
    eprintln!("M19 evidence render saved: {}", out.display());
}

/// M19 Watermark (T-EDT-04): a text watermark lands on every page
/// and the original text is still in the content stream.
#[test]
fn watermark_text_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-EDT-04", vec![pdf.clone()]);
    let mut options = pdf_core::WatermarkOptions::default();
    options.text = "DRAFT".to_string();
    harness
        .state_mut()
        .set_watermark_options_for_test(options);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m19-watermark-panel.png");
    assert!(harness.state_mut().start_run(), "watermark run must start");
    wait_for_result(&mut harness, "T-EDT-04");
    let out = dir.path().join("spike-b-base-3page-watermarked.pdf");
    assert!(out.exists(), "watermarked output missing: {}", out.display());
    assert_eq!(page_count(&out), 3);
    assert!(
        content_has(&out, 1, b"(DRAFT)"),
        "page 1 must carry the DRAFT stamp"
    );
    assert!(
        content_has(&out, 1, b"(Spike B page one alpha)"),
        "page 1 must keep its original text"
    );
    assert!(
        content_has(&out, 3, b"(DRAFT)"),
        "page 3 must carry the DRAFT stamp too"
    );
    render_page_png(&out, 0, "m19-watermark-output-page1.png");
}

/// M19 Watermark: an empty text blocks the run (the button is
/// disabled and `start_run` refuses as the second line of defence).
#[test]
fn watermark_blocked_when_text_empty() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-EDT-04", vec![pdf.clone()]);
    let options = pdf_core::WatermarkOptions::default();
    harness
        .state_mut()
        .set_watermark_options_for_test(options);
    harness.step();
    harness.step();
    assert!(
        harness.state().options_ready_for_test("T-EDT-04").is_some(),
        "Run must be disabled with empty watermark text"
    );
    assert!(
        !harness.state_mut().start_run(),
        "run must refuse empty watermark text"
    );
    assert!(
        !harness.state().notice().is_empty(),
        "refusal must leave a notice"
    );
}

/// M19 Page Numbers (T-ORG-25): "Page {n} of {p}" on every page,
/// bottom centre.
#[test]
fn page_numbers_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-ORG-25", vec![pdf.clone()]);
    let mut options = pdf_core::PageNumberOptions::default();
    options.format = pdf_core::NumberFormat::PageNOfP;
    harness
        .state_mut()
        .set_page_numbers_options_for_test(options);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m19-pagenumbers-panel.png");
    assert!(harness.state_mut().start_run(), "page numbers run must start");
    wait_for_result(&mut harness, "T-ORG-25");
    let out = dir.path().join("spike-b-base-3page-numbered.pdf");
    assert!(out.exists(), "numbered output missing: {}", out.display());
    assert_eq!(page_count(&out), 3);
    assert!(
        content_has(&out, 1, b"(Page 1 of 3)"),
        "page 1 must read Page 1 of 3"
    );
    assert!(
        content_has(&out, 3, b"(Page 3 of 3)"),
        "page 3 must read Page 3 of 3"
    );
    render_page_png(&out, 0, "m19-pagenumbers-output-page1.png");
}

/// M19 Page Numbers: cover + start 10 — page 1 gets no number and
/// consumes none, page 2 reads 10, page 3 reads 11.
#[test]
fn page_numbers_cover_and_start() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-ORG-25", vec![pdf.clone()]);
    let mut options = pdf_core::PageNumberOptions::default();
    options.cover_first = true;
    options.start = 10;
    harness
        .state_mut()
        .set_page_numbers_options_for_test(options);
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "page numbers run must start");
    wait_for_result(&mut harness, "T-ORG-25");
    let out = dir.path().join("spike-b-base-3page-numbered.pdf");
    assert!(out.exists(), "numbered output missing");
    assert!(
        !content_has(&out, 1, b"(10)"),
        "cover page 1 must carry no number"
    );
    assert!(
        content_has(&out, 2, b"(10)"),
        "page 2 must read 10"
    );
    assert!(
        content_has(&out, 3, b"(11)"),
        "page 3 must read 11"
    );
}

/// M19 Delete Pages (T-ORG-06): deleting page 2 leaves pages 1 and
/// 3 in order; deleting every page is refused.
#[test]
fn delete_pages_run_and_block_all() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-ORG-06", vec![pdf.clone()]);
    harness.state_mut().set_delete_pages_for_test("2");
    harness.step();
    harness.step();
    save_shot(&mut harness, "m19-delete-panel.png");
    assert!(harness.state_mut().start_run(), "delete run must start");
    wait_for_result(&mut harness, "T-ORG-06");
    let out = dir.path().join("spike-b-base-3page-deleted.pdf");
    assert!(out.exists(), "deleted output missing: {}", out.display());
    assert_eq!(page_count(&out), 2);
    assert!(
        content_has(&out, 1, b"(Spike B page one alpha)"),
        "page 1 of the output must be the old page 1"
    );
    assert!(
        content_has(&out, 2, b"(Spike B page three charlie)"),
        "page 2 of the output must be the old page 3"
    );

    // Deleting every page is refused.
    let dir2 = TempDir::new().expect("tempdir");
    let pdf2 = copy_fixture(&dir2, "spike-b-base-3page.pdf");
    let mut harness2 = harness_800x500();
    open_tool_with_files(&mut harness2, &dir2, "T-ORG-06", vec![pdf2.clone()]);
    harness2.state_mut().set_delete_pages_for_test("1-3");
    harness2.step();
    harness2.step();
    assert!(
        !harness2.state_mut().start_run(),
        "deleting every page must be refused"
    );
    assert!(
        !dir2.path().join("spike-b-base-3page-deleted.pdf").exists(),
        "no output may be written for a refused delete"
    );
}

/// M19 Extract Pages (T-ORG-05): one file with pages 1 and 3, one
/// file per page for "1-2", and overlapping ranges naming each page
/// once.
#[test]
fn extract_pages_run() {
    // One file, pages 1 and 3.
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-ORG-05", vec![pdf.clone()]);
    harness
        .state_mut()
        .set_extract_pages_for_test("1, 3", false);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m19-extract-panel.png");
    assert!(harness.state_mut().start_run(), "extract run must start");
    wait_for_result(&mut harness, "T-ORG-05");
    let out = dir.path().join("spike-b-base-3page-extracted.pdf");
    assert!(out.exists(), "extracted output missing: {}", out.display());
    assert_eq!(page_count(&out), 2);
    assert!(content_has(&out, 1, b"(Spike B page one alpha)"));
    assert!(content_has(&out, 2, b"(Spike B page three charlie)"));

    // One file per page for "1-2".
    let dir2 = TempDir::new().expect("tempdir");
    let pdf2 = copy_fixture(&dir2, "spike-b-base-3page.pdf");
    let mut harness2 = harness_800x500();
    open_tool_with_files(&mut harness2, &dir2, "T-ORG-05", vec![pdf2.clone()]);
    harness2
        .state_mut()
        .set_extract_pages_for_test("1-2", true);
    harness2.step();
    harness2.step();
    assert!(
        harness2.state_mut().start_run(),
        "per-page extract run must start"
    );
    wait_for_result(&mut harness2, "T-ORG-05");
    let part1 = dir2.path().join("spike-b-base-3page-extracted.pdf");
    let part2 = dir2.path().join("spike-b-base-3page-extracted (2).pdf");
    assert!(part1.exists(), "first per-page part missing");
    assert!(part2.exists(), "second per-page part missing");
    assert_eq!(page_count(&part1), 1);
    assert_eq!(page_count(&part2), 1);
    assert!(content_has(&part1, 1, b"(Spike B page one alpha)"));
    assert!(content_has(&part2, 1, b"(Spike B page two bravo)"));

    // Overlapping ranges name each page once.
    let dir3 = TempDir::new().expect("tempdir");
    let pdf3 = copy_fixture(&dir3, "spike-b-base-3page.pdf");
    let mut harness3 = harness_800x500();
    open_tool_with_files(&mut harness3, &dir3, "T-ORG-05", vec![pdf3.clone()]);
    harness3
        .state_mut()
        .set_extract_pages_for_test("1-2, 2-3", false);
    harness3.step();
    harness3.step();
    assert!(
        harness3.state_mut().start_run(),
        "overlapping extract run must start"
    );
    wait_for_result(&mut harness3, "T-ORG-05");
    let out3 = dir3.path().join("spike-b-base-3page-extracted.pdf");
    assert!(out3.exists(), "overlapping extract output missing");
    assert_eq!(page_count(&out3), 3, "page 2 must appear once");
}

/// M19 Crop (T-EDT-03): 20 mm on all sides of a Letter page sets
/// the CropBox 40 mm smaller each way and leaves the MediaBox and
/// the text alone; a crop that leaves no height is refused.
#[test]
fn crop_run_and_block_zero() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-EDT-03", vec![pdf.clone()]);
    let mut options = pdf_core::CropOptions::default();
    options.margins_mm = pdf_core::CropMarginsMm {
        top: 20.0,
        bottom: 20.0,
        left: 20.0,
        right: 20.0,
    };
    harness.state_mut().set_crop_options_for_test(options);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m19-crop-panel.png");
    assert!(harness.state_mut().start_run(), "crop run must start");
    wait_for_result(&mut harness, "T-EDT-03");
    let out = dir.path().join("spike-b-base-3page-cropped.pdf");
    assert!(out.exists(), "cropped output missing: {}", out.display());
    assert_eq!(page_count(&out), 3);
    // 20 mm = 56.6929 pt; Letter 612 x 792 pt.
    let crop_box = page_box(&out, 1, b"CropBox");
    let mm20 = 20.0f64 * 72.0 / 25.4;
    assert_eq!(crop_box.len(), 4);
    assert!((crop_box[0] - mm20).abs() < 0.01, "left: {crop_box:?}");
    assert!((crop_box[1] - mm20).abs() < 0.01, "bottom: {crop_box:?}");
    assert!((crop_box[2] - (612.0 - mm20)).abs() < 0.01, "right: {crop_box:?}");
    assert!((crop_box[3] - (792.0 - mm20)).abs() < 0.01, "top: {crop_box:?}");
    let media_box = page_box(&out, 1, b"MediaBox");
    assert_eq!(media_box, vec![0.0, 0.0, 612.0, 792.0]);
    assert!(
        content_has(&out, 1, b"(Spike B page one alpha)"),
        "cropped page keeps its text (hidden, not deleted)"
    );

    // A crop that leaves no height is refused before any write.
    let dir2 = TempDir::new().expect("tempdir");
    let pdf2 = copy_fixture(&dir2, "spike-b-base-3page.pdf");
    let mut harness2 = harness_800x500();
    open_tool_with_files(&mut harness2, &dir2, "T-EDT-03", vec![pdf2.clone()]);
    let mut options2 = pdf_core::CropOptions::default();
    options2.margins_mm = pdf_core::CropMarginsMm {
        top: 200.0,
        bottom: 200.0,
        left: 0.0,
        right: 0.0,
    };
    harness2
        .state_mut()
        .set_crop_options_for_test(options2);
    harness2.step();
    harness2.step();
    assert!(
        !harness2.state_mut().start_run(),
        "a zero-height crop must be refused"
    );
    assert!(
        !dir2.path().join("spike-b-base-3page-cropped.pdf").exists(),
        "no output may be written for a refused crop"
    );
}

/// M19 Header & Footer (T-EDT-06): `{n}` / `{p}` expand per page;
/// Different first page leaves page 1 bare; both texts empty blocks
/// the run.
#[test]
fn header_footer_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-EDT-06", vec![pdf.clone()]);
    let mut options = pdf_core::HeaderFooterOptions::default();
    options.header = "Doc {n}/{p}".to_string();
    options.footer = "End".to_string();
    harness
        .state_mut()
        .set_header_footer_options_for_test(options);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m19-headerfooter-panel.png");
    assert!(
        harness.state_mut().start_run(),
        "header/footer run must start"
    );
    wait_for_result(&mut harness, "T-EDT-06");
    let out = dir.path().join("spike-b-base-3page-header-footer.pdf");
    assert!(out.exists(), "header/footer output missing: {}", out.display());
    assert_eq!(page_count(&out), 3);
    assert!(
        content_has(&out, 2, b"(Doc 2/3)"),
        "page 2 header must expand {{n}} and {{p}}"
    );
    assert!(
        content_has(&out, 2, b"(End)"),
        "page 2 must carry the footer"
    );

    // Different first page: page 1 bare, page 2 stamped.
    let dir2 = TempDir::new().expect("tempdir");
    let pdf2 = copy_fixture(&dir2, "spike-b-base-3page.pdf");
    let mut harness2 = harness_800x500();
    open_tool_with_files(&mut harness2, &dir2, "T-EDT-06", vec![pdf2.clone()]);
    let mut options2 = pdf_core::HeaderFooterOptions::default();
    options2.header = "H{n}".to_string();
    options2.footer = "F{n}".to_string();
    options2.different_first = true;
    harness2
        .state_mut()
        .set_header_footer_options_for_test(options2);
    harness2.step();
    harness2.step();
    assert!(
        harness2.state_mut().start_run(),
        "different-first run must start"
    );
    wait_for_result(&mut harness2, "T-EDT-06");
    let out2 = dir2.path().join("spike-b-base-3page-header-footer.pdf");
    assert!(out2.exists(), "different-first output missing");
    assert!(
        !content_has(&out2, 1, b"(H1)") && !content_has(&out2, 1, b"(F1)"),
        "page 1 must stay bare with Different first page on"
    );
    assert!(content_has(&out2, 2, b"(H2)"));
    assert!(content_has(&out2, 2, b"(F2)"));

    // Both texts empty blocks the run.
    let dir3 = TempDir::new().expect("tempdir");
    let pdf3 = copy_fixture(&dir3, "spike-b-base-3page.pdf");
    let mut harness3 = harness_800x500();
    open_tool_with_files(&mut harness3, &dir3, "T-EDT-06", vec![pdf3.clone()]);
    harness3
        .state_mut()
        .set_header_footer_options_for_test(pdf_core::HeaderFooterOptions::default());
    harness3.step();
    harness3.step();
    assert!(
        !harness3.state_mut().start_run(),
        "both texts empty must block the run"
    );
}

/// M19 chaining: after Watermark finishes, clicking the "Protect
/// PDF" continue button opens Protect with the watermarked file
/// already listed — no re-upload.
#[test]
fn chaining_after_watermark() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-3page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-EDT-04", vec![pdf.clone()]);
    let mut options = pdf_core::WatermarkOptions::default();
    options.text = "DRAFT".to_string();
    harness
        .state_mut()
        .set_watermark_options_for_test(options);
    harness.step();
    harness.step();
    assert!(harness.state_mut().start_run(), "watermark run must start");
    wait_for_result(&mut harness, "T-EDT-04");
    let out = dir.path().join("spike-b-base-3page-watermarked.pdf");
    assert!(out.exists(), "watermarked output missing");
    scroll_down(&mut harness, 3);
    save_shot(&mut harness, "m19-chaining-result.png");
    let button = harness
        .query_by_label("Protect PDF")
        .expect("Protect continue button must be visible");
    button.click();
    harness.step();
    harness.step();
    harness.step();
    let files = harness.state().files_for("T-SEC-01");
    assert_eq!(files.len(), 1, "Protect must list exactly the carried file");
    assert_eq!(
        files[0].path, out,
        "carried file must be the watermarked output"
    );
}
