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

//! Engine tests for M19 (boss order 9/12/2026 14:54): Watermark
//! (T-EDT-04), Page Numbers (T-ORG-25), Delete (T-ORG-06) and
//! Extract (T-ORG-05) page operations, Crop (T-EDT-03) and Header &
//! Footer (T-EDT-06).
//!
//! Text presence is checked on the raw content streams (lopdf
//! `get_page_content`, no PDFium needed): the stamp streams are
//! written uncompressed, so the stamped literal — e.g. `(DRAFT)` —
//! is searchable in the bytes. Positions are checked by parsing the
//! `Tm` operators out of those same streams.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use lopdf::{Dictionary, Document, Object, Stream};
use pdf_core::{
    BaseFont, CropMarginsMm, CropOptions, HeaderFooterOptions, NumberFormat, NumberMargin,
    PageNumberMode, PageNumberOptions, PageSelection, StampFontSize, StampHAlign, StampVAlign,
    WatermarkKind, WatermarkLayer, WatermarkOptions, WatermarkPosition, WatermarkScope,
    base_font_from_name, crop_check, crop_pdf, dedupe_pages_sorted, extract_pages,
    header_footer_pdf, organize_pages, page_numbers_pdf, parse_hex_color, watermark_pdf,
};
use tempfile::TempDir;

fn dir() -> TempDir {
    TempDir::new().expect("tempdir")
}

fn out(dir: &TempDir, name: &str) -> PathBuf {
    dir.path().join(name)
}

/// Build a one-line-per-page text PDF (Helvetica, WinAnsi), Letter
/// 612×792 unless `a4` (595×842).
fn make_text_pdf(path: &Path, pages: &[&str], a4: bool) {
    let (w, h) = if a4 { (595, 842) } else { (612, 792) };
    let mut doc = Document::with_version("1.7");
    let font_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Font".to_vec()));
        d.set(b"Subtype", Object::Name(b"Type1".to_vec()));
        d.set(b"BaseFont", Object::Name(b"Helvetica".to_vec()));
        d.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        d
    }));
    let mut page_ids = Vec::new();
    for text in pages {
        let mut content = Vec::new();
        content.extend_from_slice(b"BT /F1 24 Tf 72 720 Td (");
        content.extend_from_slice(text.as_bytes());
        content.extend_from_slice(b") Tj ET");
        let content_id = doc.add_object(Stream::new(Dictionary::new(), content));
        let page_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Page".to_vec()));
            d.set(
                b"MediaBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(w),
                    Object::Integer(h),
                ]),
            );
            d.set(
                b"Resources",
                Object::Dictionary({
                    let mut r = Dictionary::new();
                    r.set(
                        b"Font",
                        Object::Dictionary({
                            let mut f = Dictionary::new();
                            f.set(b"F1", Object::Reference(font_id));
                            f
                        }),
                    );
                    r
                }),
            );
            d.set(b"Contents", Object::Reference(content_id));
            d
        }));
        page_ids.push(page_id);
    }
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(
            b"Kids",
            Object::Array(page_ids.iter().map(|id| Object::Reference(*id)).collect()),
        );
        d.set(b"Count", Object::Integer(page_ids.len() as i64));
        d
    }));
    for pid in &page_ids {
        if let Ok(page) = doc.get_dictionary_mut(*pid) {
            page.set(b"Parent", Object::Reference(pages_id));
        }
    }
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    doc.save(path).expect("save fixture");
}

/// Concatenated content-stream bytes of one page (1-based).
fn page_content(path: &Path, page: u32) -> Vec<u8> {
    let doc = Document::load(path).expect("load output");
    let pages = doc.get_pages();
    let id = pages[&page];
    doc.get_page_content(id)
}

fn content_has(path: &Path, page: u32, needle: &[u8]) -> bool {
    page_content(path, page)
        .windows(needle.len())
        .any(|w| w == needle)
}

fn count_occurrences(path: &Path, page: u32, needle: &[u8]) -> usize {
    let content = page_content(path, page);
    content
        .windows(needle.len())
        .filter(|w| *w == needle)
        .count()
}

/// One `/Contents` stream of a page, in order (for the layer test).
fn contents_streams(path: &Path, page: u32) -> Vec<Vec<u8>> {
    let doc = Document::load(path).expect("load output");
    let pages = doc.get_pages();
    let id = pages[&page];
    let dict = doc.get_dictionary(id).expect("page dict").clone();
    let items = match dict.get(b"Contents").expect("contents") {
        Object::Reference(r) => vec![*r],
        Object::Array(items) => items
            .iter()
            .filter_map(|o| o.as_reference().ok())
            .collect(),
        _ => panic!("unexpected Contents shape"),
    };
    items
        .iter()
        .map(|r| {
            doc.get_object(*r)
                .expect("stream object")
                .as_stream()
                .expect("stream")
                .content
                .clone()
        })
        .collect()
}

/// The CropBox of one page (1-based), as `[x0 y0 x1 y1]`.
fn crop_box_of(path: &Path, page: u32) -> Option<[f32; 4]> {
    let doc = Document::load(path).expect("load output");
    let pages = doc.get_pages();
    let id = pages[&page];
    let dict = doc.get_dictionary(id).expect("page dict").clone();
    let crop = dict.get(b"CropBox").ok()?;
    let items = crop.as_array().ok()?;
    let mut out = [0f32; 4];
    for (i, item) in items.iter().enumerate() {
        out[i] = match item {
            Object::Integer(n) => *n as f32,
            Object::Real(r) => *r,
            _ => return None,
        };
    }
    Some(out)
}

/// All `Tm` text positions in a page's content: (tx, ty, literal).
/// Parses `a b c d e f Tm (label) Tj` operators.
fn tm_positions(path: &Path, page: u32) -> Vec<(f32, f32, String)> {
    let content = String::from_utf8_lossy(&page_content(path, page)).to_string();
    let mut out = Vec::new();
    for (idx, _) in content.match_indices(" Tm (") {
        let before = &content[..idx];
        let numbers: Vec<f32> = before
            .rsplit(' ')
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .filter_map(|s| s.trim().parse::<f32>().ok())
            .collect();
        if numbers.len() != 6 {
            continue;
        }
        let rest = &content[idx + 5..];
        let Some(end) = rest.find(") Tj") else {
            continue;
        };
        out.push((numbers[4], numbers[5], rest[..end].to_string()));
    }
    out
}

fn noop_progress(_: usize, _: usize) {}

// ---------------------------------------------------------------------------
// Watermark (T-EDT-04)
// ---------------------------------------------------------------------------

#[test]
fn watermark_text_on_all_pages_keeps_original_text() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello page one", "Hello page two"], false);
    let output = out(&d, "out.pdf");
    let mut options = WatermarkOptions::default();
    options.text = "DRAFT".to_string();
    let outcome = watermark_pdf(
        &input,
        &output,
        &options,
        &mut noop_progress,
        &AtomicBool::new(false),
    )
    .expect("watermark run");
    assert_eq!(outcome.page_count, 2);
    assert_eq!(outcome.stamped, vec![1, 2]);
    // Spec vector 1: both pages show the watermark text, and the
    // original page text is still present and selectable.
    for page in [1, 2] {
        assert!(content_has(&output, page, b"(DRAFT)"), "page {page} lacks DRAFT");
    }
    assert!(content_has(&output, 1, b"(Hello page one)"));
    assert!(content_has(&output, 2, b"(Hello page two)"));
}

#[test]
fn watermark_opacity_uses_extgstate() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello"], false);
    let output = out(&d, "out.pdf");
    let mut options = WatermarkOptions::default();
    options.text = "DRAFT".to_string();
    options.opacity = 0.30;
    watermark_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("watermark run");
    // The ExtGState object carries ca = 0.3, and the stamp stream
    // selects it with `gs`.
    let doc = Document::load(&output).expect("load output");
    let mut found = false;
    for obj in doc.objects.values() {
        if let Ok(dict) = obj.as_dict() {
            if let Ok(Object::Real(ca)) = dict.get(b"ca") {
                assert!((ca - 0.30).abs() < 0.001, "ca is {ca}");
                found = true;
            }
        }
    }
    assert!(found, "no ExtGState with ca 0.3 in the output");
    assert!(content_has(&output, 1, b" gs\n"));
}

#[test]
fn watermark_rotation_45_writes_rotated_text_matrix() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello"], false);
    let output = out(&d, "out.pdf");
    let mut options = WatermarkOptions::default();
    options.text = "DRAFT".to_string();
    options.rotation_deg = 45;
    watermark_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("watermark run");
    // cos(45°) = sin(45°) = 0.7071 in the text matrix.
    assert!(content_has(&output, 1, b"0.7071"));
}

#[test]
fn watermark_mosaic_tiles_the_page() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello"], false);
    let output = out(&d, "out.pdf");
    let mut options = WatermarkOptions::default();
    options.text = "DRAFT".to_string();
    options.position = WatermarkPosition::Mosaic;
    watermark_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("watermark run");
    let n = count_occurrences(&output, 1, b"(DRAFT)");
    assert!(n >= 4, "mosaic drew DRAFT only {n} time(s)");
}

#[test]
fn watermark_layer_under_prepends_over_appends() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello"], false);
    // Under (the spec default): the stamp stream is FIRST in
    // /Contents, so the page content draws over it.
    let under = out(&d, "under.pdf");
    let mut options = WatermarkOptions::default();
    options.text = "DRAFT".to_string();
    options.layer = WatermarkLayer::Under;
    watermark_pdf(&input, &under, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("watermark run");
    let streams = contents_streams(&under, 1);
    assert!(streams.len() >= 2, "under: expected 2+ streams");
    assert!(
        streams[0].windows(7).any(|w| w == b"(DRAFT)"),
        "under: first stream is not the stamp"
    );
    // Over: the stamp stream is LAST.
    let over = out(&d, "over.pdf");
    options.layer = WatermarkLayer::Over;
    watermark_pdf(&input, &over, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("watermark run");
    let streams = contents_streams(&over, 1);
    assert!(streams.len() >= 2, "over: expected 2+ streams");
    assert!(
        streams
            .last()
            .unwrap()
            .windows(7)
            .any(|w| w == b"(DRAFT)"),
        "over: last stream is not the stamp"
    );
}

#[test]
fn watermark_empty_text_and_missing_image_fail_without_output() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello"], false);
    // Spec vector 2 (text side): empty text refuses to run.
    let output = out(&d, "out.pdf");
    let options = WatermarkOptions::default();
    let err = watermark_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect_err("empty text must fail");
    assert!(err.to_string().contains("empty"), "unexpected error: {err}");
    assert!(!output.exists(), "failed run must not write output");
    // Spec vector 2 (image side): Image chosen, no image picked.
    let mut options = WatermarkOptions::default();
    options.kind = WatermarkKind::Image;
    let err = watermark_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect_err("missing image must fail");
    assert!(err.to_string().contains("image"), "unexpected error: {err}");
    assert!(!output.exists(), "failed run must not write output");
}

#[test]
fn watermark_image_stamps_an_image_xobject() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello"], false);
    // A small red PNG as the watermark image.
    let image_path = out(&d, "stamp.png");
    let img = image::RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 30]));
    img.save(&image_path).expect("save png");
    let output = out(&d, "out.pdf");
    let mut options = WatermarkOptions::default();
    options.kind = WatermarkKind::Image;
    options.image_path = Some(image_path);
    options.rotation_deg = 0;
    let outcome = watermark_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("image watermark run");
    assert_eq!(outcome.stamped, vec![1]);
    // The output carries an image XObject and draws it.
    let doc = Document::load(&output).expect("load output");
    let has_image = doc.objects.values().any(|o| {
        o.as_stream()
            .ok()
            .and_then(|st| st.dict.get(b"Subtype").ok())
            .map(|s| s == &Object::Name(b"Image".to_vec()))
            .unwrap_or(false)
    });
    assert!(has_image, "no image XObject in the output");
    assert!(content_has(&output, 1, b" Do\n"));
}

#[test]
fn watermark_scope_first_only_and_all_but_first() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["One", "Two"], false);
    let mut options = WatermarkOptions::default();
    options.text = "DRAFT".to_string();
    options.scope = WatermarkScope::FirstOnly;
    let first = out(&d, "first.pdf");
    watermark_pdf(&input, &first, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("watermark run");
    assert!(content_has(&first, 1, b"(DRAFT)"));
    assert!(!content_has(&first, 2, b"(DRAFT)"));
    options.scope = WatermarkScope::AllButFirst;
    let rest = out(&d, "rest.pdf");
    watermark_pdf(&input, &rest, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("watermark run");
    assert!(!content_has(&rest, 1, b"(DRAFT)"));
    assert!(content_has(&rest, 2, b"(DRAFT)"));
}

#[test]
fn font_mapping_and_hex_colors() {
    assert_eq!(base_font_from_name("Arial"), BaseFont::Helvetica);
    assert_eq!(base_font_from_name("Times New Roman"), BaseFont::TimesRoman);
    assert_eq!(base_font_from_name("Courier"), BaseFont::Courier);
    assert_eq!(base_font_from_name("Verdana"), BaseFont::Helvetica);
    assert_eq!(base_font_from_name("Something Else"), BaseFont::Helvetica);
    assert_eq!(parse_hex_color("#808080"), Some((128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0)));
    assert_eq!(parse_hex_color("FF0000"), Some((1.0, 0.0, 0.0)));
    assert_eq!(parse_hex_color("not-a-colour"), None);
    assert_eq!(parse_hex_color("#12345"), None);
}

// ---------------------------------------------------------------------------
// Page Numbers (T-ORG-25)
// ---------------------------------------------------------------------------

#[test]
fn page_numbers_digits_start_at_10_on_pages_2_to_4() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["A", "B", "C", "D", "E"], false);
    let output = out(&d, "out.pdf");
    let mut options = PageNumberOptions::default();
    options.selection = PageSelection::parse("2-4").expect("parse");
    options.start = 10;
    let outcome = page_numbers_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("page numbers run");
    assert_eq!(outcome.numbered, vec![2, 3, 4]);
    // Spec vector 2: pages 2, 3, 4 show 10, 11, 12; pages 1 and 5
    // show no number.
    assert!(content_has(&output, 2, b"(10)"));
    assert!(content_has(&output, 3, b"(11)"));
    assert!(content_has(&output, 4, b"(12)"));
    for (page, needle) in [(1, b"(10)".as_slice()), (5, b"(12)".as_slice())] {
        assert!(!content_has(&output, page, needle), "page {page} must not be numbered");
    }
    // Unnumbered pages carry no stamped number at all (the fixture
    // draws its own line with Td, so a page with no stamp has no Tm
    // operator in its content).
    assert!(tm_positions(&output, 1).is_empty(), "page 1 must have no stamped number");
}

#[test]
fn page_numbers_cover_page_gets_no_number_and_consumes_none() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Cover", "Body", "Body"], false);
    let output = out(&d, "out.pdf");
    let mut options = PageNumberOptions::default();
    options.cover_first = true;
    options.start = 1;
    let outcome = page_numbers_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("page numbers run");
    assert_eq!(outcome.numbered, vec![2, 3]);
    assert!(tm_positions(&output, 1).is_empty(), "cover must not be numbered");
    assert!(content_has(&output, 2, b"(1)"), "page 2 shows 1, not 2");
    assert!(content_has(&output, 3, b"(2)"));
}

#[test]
fn page_numbers_format_page_n_of_p_and_custom() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["A", "B", "C"], false);
    let mut options = PageNumberOptions::default();
    options.format = NumberFormat::PageNOfP;
    let output = out(&d, "of.pdf");
    page_numbers_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("page numbers run");
    assert!(content_has(&output, 2, b"(Page 2 of 3)"));
    options.format = NumberFormat::Custom;
    options.custom_text = "Sheet {n} / {p}".to_string();
    let output = out(&d, "custom.pdf");
    page_numbers_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("page numbers run");
    assert!(content_has(&output, 3, b"(Sheet 3 / 3)"));
    // Empty custom text refuses to run.
    options.custom_text = String::new();
    let output = out(&d, "empty.pdf");
    let err = page_numbers_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect_err("empty custom text must fail");
    assert!(err.to_string().contains("custom"), "unexpected error: {err}");
    assert!(!output.exists());
}

#[test]
fn page_numbers_facing_mirrors_left_and_right_on_even_pages() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["A", "B"], false);
    let output = out(&d, "out.pdf");
    let mut options = PageNumberOptions::default();
    options.mode = PageNumberMode::Facing;
    options.halign = StampHAlign::Right;
    options.margin = NumberMargin::Small;
    page_numbers_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("page numbers run");
    // Odd page 1: number on the right (large x). Even page 2: the
    // same "Right" choice mirrors to the left (small x).
    let x1 = tm_positions(&output, 1)
        .into_iter()
        .find(|(_, _, label)| label == "1")
        .expect("page 1 number")
        .0;
    let x2 = tm_positions(&output, 2)
        .into_iter()
        .find(|(_, _, label)| label == "2")
        .expect("page 2 number")
        .0;
    assert!(x1 > 400.0, "odd page number should sit right, x={x1}");
    assert!(x2 < 200.0, "even page number should mirror left, x={x2}");
}

#[test]
fn page_numbers_top_position_and_margin_big() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["A"], false);
    let output = out(&d, "out.pdf");
    let mut options = PageNumberOptions::default();
    options.valign = StampVAlign::Top;
    options.margin = NumberMargin::Big;
    page_numbers_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("page numbers run");
    let (_, y, label) = tm_positions(&output, 1)
        .into_iter()
        .find(|(_, _, label)| label == "1")
        .expect("top number");
    // Letter height 792, Big margin 72: the number sits near the top.
    assert!(y > 700.0, "top number should sit near the top, y={y}");
    assert_eq!(label, "1");
}

// ---------------------------------------------------------------------------
// Delete (T-ORG-06) + Extract (T-ORG-05) — page-list operations
// ---------------------------------------------------------------------------

#[test]
fn dedupe_pages_sorted_keeps_each_page_once_in_order() {
    // Spec T-ORG-05 rule 5 / vector 3: overlapping ranges name a
    // page once; the output never contains the same page twice.
    assert_eq!(dedupe_pages_sorted(&[3, 1, 3]), vec![1, 3]);
    assert_eq!(dedupe_pages_sorted(&[2, 2, 1]), vec![1, 2]);
    assert_eq!(dedupe_pages_sorted(&[]), Vec::<u32>::new());
}

#[test]
fn delete_pages_keeps_the_rest_in_order() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["P1", "P2", "P3", "P4", "P5"], false);
    let output = out(&d, "out.pdf");
    // Spec vector 1: delete 2–3 from a 5-page PDF → pages 1, 4, 5.
    let plan = pdf_core::OrganizePlan {
        main: [1, 4, 5]
            .iter()
            .map(|p| pdf_core::OrganizeEntry::page(0, *p))
            .collect(),
        extracts: Vec::new(),
    };
    let input_refs: Vec<&Path> = vec![input.as_path()];
    let outcome = organize_pages(
        &input_refs,
        &plan,
        &output,
        &mut noop_progress,
        &AtomicBool::new(false),
    )
    .expect("delete run");
    assert_eq!(outcome.page_count, 3);
    assert!(content_has(&output, 1, b"(P1)"));
    assert!(content_has(&output, 2, b"(P4)"));
    assert!(content_has(&output, 3, b"(P5)"));
}

#[test]
fn delete_every_page_is_an_error() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["P1", "P2"], false);
    let output = out(&d, "out.pdf");
    // Spec vector 2 / rule: deleting every page is refused — the
    // engine rejects an empty working list, and the UI disables Run.
    let plan = pdf_core::OrganizePlan {
        main: Vec::new(),
        extracts: Vec::new(),
    };
    let input_refs: Vec<&Path> = vec![input.as_path()];
    let err = organize_pages(
        &input_refs,
        &plan,
        &output,
        &mut noop_progress,
        &AtomicBool::new(false),
    )
    .expect_err("deleting every page must fail");
    assert!(err.to_string().contains("no pages"), "unexpected error: {err}");
    assert!(!output.exists());
}

#[test]
fn extract_pages_one_file_and_per_page() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["P1", "P2", "P3", "P4", "P5"], false);
    // Spec vector 1: pages 2 and 4 in one file, in document order.
    let output = out(&d, "extracted.pdf");
    let n = extract_pages(&input, &[2, 4], &output, &AtomicBool::new(false))
        .expect("extract run");
    assert_eq!(n, 2);
    assert!(content_has(&output, 1, b"(P2)"));
    assert!(content_has(&output, 2, b"(P4)"));
    // Overlapping selection, deduplicated by the caller (see
    // `dedupe_pages_sorted`): pages 3, 1, 3 → pages 1 and 3 once.
    let deduped = dedupe_pages_sorted(&[3, 1, 3]);
    let output = out(&d, "deduped.pdf");
    let n = extract_pages(&input, &deduped, &output, &AtomicBool::new(false))
        .expect("extract run");
    assert_eq!(n, 2);
    assert!(content_has(&output, 1, b"(P1)"));
    assert!(content_has(&output, 2, b"(P3)"));
    // Empty selection refuses to run.
    let output = out(&d, "empty.pdf");
    assert!(
        extract_pages(&input, &[], &output, &AtomicBool::new(false)).is_err(),
        "empty extract must fail"
    );
    assert!(!output.exists());
}

// ---------------------------------------------------------------------------
// Crop (T-EDT-03)
// ---------------------------------------------------------------------------

#[test]
fn crop_a4_by_20mm_shrinks_cropbox_by_40mm_each_way() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello A4", "Hello A4 again"], true);
    let output = out(&d, "out.pdf");
    // Spec vector 1: crop 20 mm from all sides on all pages.
    let options = CropOptions {
        margins_mm: CropMarginsMm {
            top: 20.0,
            bottom: 20.0,
            left: 20.0,
            right: 20.0,
        },
        selection: PageSelection::All,
    };
    let outcome = crop_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("crop run");
    assert_eq!(outcome.page_count, 2);
    assert_eq!(outcome.cropped, vec![1, 2]);
    // 20 mm = 56.6929 pt; A4 595×842 → CropBox 481.6 × 728.6 pt
    // (40 mm = 113.39 pt smaller in each dimension).
    for page in [1, 2] {
        let crop = crop_box_of(&output, page).expect("CropBox set");
        let (w, h) = (crop[2] - crop[0], crop[3] - crop[1]);
        assert!((w - 481.61).abs() < 0.5, "page {page} width {w}");
        assert!((h - 728.61).abs() < 0.5, "page {page} height {h}");
        assert!((crop[0] - 56.69).abs() < 0.5, "page {page} x0 {}", crop[0]);
    }
    // The text is still there (hidden content is not deleted).
    assert!(content_has(&output, 1, b"(Hello A4)"));
    // The MediaBox is untouched: only the CropBox changed.
    let doc = Document::load(&output).expect("load output");
    let pages = doc.get_pages();
    let dict = doc.get_dictionary(pages[&1]).expect("page dict").clone();
    let media = dict.get(b"MediaBox").expect("MediaBox").as_array().expect("array");
    assert_eq!(media[2], Object::Integer(595));
    assert_eq!(media[3], Object::Integer(842));
}

#[test]
fn crop_zero_size_is_rejected_before_writing() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Hello"], false);
    let output = out(&d, "out.pdf");
    // Spec vector 2: margins that leave no width refuse the run.
    let options = CropOptions {
        margins_mm: CropMarginsMm {
            top: 0.0,
            bottom: 0.0,
            left: 400.0,
            right: 400.0,
        },
        selection: PageSelection::All,
    };
    let err = crop_check(&input, &options).expect_err("zero-width crop must fail");
    assert!(err.to_string().contains("no size"), "unexpected error: {err}");
    let err = crop_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect_err("zero-width crop must fail at run time too");
    assert!(err.to_string().contains("no size"), "unexpected error: {err}");
    assert!(!output.exists(), "failed crop must not write output");
}

#[test]
fn crop_selection_only_crops_the_chosen_pages() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["One", "Two"], false);
    let output = out(&d, "out.pdf");
    let options = CropOptions {
        margins_mm: CropMarginsMm {
            top: 10.0,
            bottom: 10.0,
            left: 10.0,
            right: 10.0,
        },
        selection: PageSelection::parse("2").expect("parse"),
    };
    let outcome = crop_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("crop run");
    assert_eq!(outcome.cropped, vec![2]);
    assert!(crop_box_of(&output, 1).is_none(), "page 1 must keep no CropBox");
    assert!(crop_box_of(&output, 2).is_some(), "page 2 must be cropped");
}

// ---------------------------------------------------------------------------
// Header & Footer (T-EDT-06)
// ---------------------------------------------------------------------------

#[test]
fn header_footer_placeholders_expand_per_page() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["A", "B", "C"], false);
    let output = out(&d, "out.pdf");
    // Spec vector 1: footer with a page-number placeholder,
    // bottom-centre, all pages.
    let mut options = HeaderFooterOptions::default();
    options.footer = "Page {n} of {p}".to_string();
    let outcome = header_footer_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("header/footer run");
    assert_eq!(outcome.page_count, 3);
    assert_eq!(outcome.stamped, vec![1, 2, 3]);
    assert!(content_has(&output, 1, b"(Page 1 of 3)"));
    assert!(content_has(&output, 2, b"(Page 2 of 3)"));
    assert!(content_has(&output, 3, b"(Page 3 of 3)"));
    // The original page content is unchanged.
    assert!(content_has(&output, 2, b"(B)"));
}

#[test]
fn header_footer_both_empty_is_rejected_before_writing() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["A"], false);
    let output = out(&d, "out.pdf");
    // Spec vector 2: both texts empty refuses to run.
    let options = HeaderFooterOptions::default();
    let err = header_footer_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect_err("both empty must fail");
    assert!(err.to_string().contains("empty"), "unexpected error: {err}");
    assert!(!output.exists(), "failed run must not write output");
}

#[test]
fn header_footer_different_first_page_skips_page_one() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["A", "B", "C"], false);
    let output = out(&d, "out.pdf");
    let mut options = HeaderFooterOptions::default();
    options.header = "Report".to_string();
    options.footer = "Page {n}".to_string();
    options.different_first = true;
    let outcome = header_footer_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("header/footer run");
    assert_eq!(outcome.stamped, vec![2, 3]);
    // Page 1 keeps only its own text; pages 2–3 carry header/footer.
    assert!(tm_positions(&output, 1).is_empty(), "page 1 must have no header/footer");
    assert!(content_has(&output, 2, b"(Report)"));
    assert!(content_has(&output, 2, b"(Page 2)"));
    assert!(content_has(&output, 3, b"(Page 3)"));
}

#[test]
fn header_footer_left_header_right_footer_positions() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["A"], false);
    let output = out(&d, "out.pdf");
    let mut options = HeaderFooterOptions::default();
    options.header = "H".to_string();
    options.footer = "F".to_string();
    options.header_align = StampHAlign::Left;
    options.footer_align = StampHAlign::Right;
    options.font_size = StampFontSize::Small;
    header_footer_pdf(&input, &output, &options, &mut noop_progress, &AtomicBool::new(false))
        .expect("header/footer run");
    let positions = tm_positions(&output, 1);
    let hx = positions.iter().find(|(_, _, l)| l == "H").expect("header").0;
    let fx = positions.iter().find(|(_, _, l)| l == "F").expect("footer").0;
    let hy = positions.iter().find(|(_, _, l)| l == "H").expect("header").1;
    let fy = positions.iter().find(|(_, _, l)| l == "F").expect("footer").1;
    assert!(hx < 150.0, "left header should sit left, x={hx}");
    assert!(fx > 450.0, "right footer should sit right, x={fx}");
    assert!(hy > fy, "header y ({hy}) must be above footer y ({fy})");
}
