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

// OCR PDF tests (M9f, T-OCR-01).
//
// Scan fixtures are built honestly: a text PDF is rendered to PNG
// at 300 dpi with PDFium, then the PNGs are turned back into an
// image-only PDF with `images_to_pdf` — a true picture-of-text page
// with no text layer, like a scanner produces. Searchability of the
// output is checked with PDFium's own text extraction (`page_text`),
// and pixel-identity of the display with a render comparison.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::png::PngEncoder;
use image::ImageEncoder;
use lopdf::{Dictionary, Document, Object, Stream};
use pdf_core::{
    OcrOptions, merge_pdfs, ocr_pdf, open_and_validate, protect_pdf,
    render::{page_text, render_page_rgba},
    EncryptionStrength,
};

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-ocr-{}-{}-{}",
        tag,
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Encode a string to WinAnsi bytes (ASCII only in these tests).
fn winansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| {
            assert!(c.is_ascii(), "test text must be ASCII: {c:?}");
            c as u8
        })
        .collect()
}

/// Escape bytes for a PDF literal string.
fn escape_pdf_string(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for b in bytes {
        match b {
            b'\\' | b'(' | b')' => {
                out.push(b'\\');
                out.push(*b);
            }
            _ => out.push(*b),
        }
    }
    out
}

/// Build a one-line-per-page text PDF (Helvetica, WinAnsi), Letter.
fn make_text_pdf(path: &Path, pages: &[&str]) {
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
        content.extend_from_slice(&escape_pdf_string(&winansi(text)));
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
                    Object::Integer(612),
                    Object::Integer(792),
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
    doc.save(path).expect("save text pdf");
}

/// Render one page to a PNG file at `dpi`.
fn render_page_png(pdf: &Path, page_index: u32, dpi: f32, out: &Path) {
    let bitmap = render_page_rgba(pdf, page_index, dpi).expect("render page");
    let mut buf = Vec::new();
    PngEncoder::new(&mut buf)
        .write_image(
            &bitmap.rgba,
            bitmap.width,
            bitmap.height,
            image::ExtendedColorType::Rgba8,
        )
        .expect("encode png");
    std::fs::write(out, buf).expect("write png");
}

/// Build a scan PDF: render each page of a text PDF to PNG at 300
/// dpi, then draw each PNG full-page into a Letter (612x792 pt)
/// PDF — the way a real scanner produces a page: the picture fills
/// the page, there is no text layer. (An earlier version of this
/// helper used `images_to_pdf`, which sizes pages in pixels — a
/// 2550x3300 pt page — and OCR then rendered a 146-megapixel image
/// that exhausted the VM's memory and misread words.)
fn make_scan_pdf(dir: &Path, name: &str, texts: &[&str]) -> PathBuf {
    let text_pdf = dir.join(format!("{name}-text.pdf"));
    make_text_pdf(&text_pdf, texts);
    let mut doc = Document::with_version("1.7");
    let mut page_ids = Vec::new();
    for (i, _) in texts.iter().enumerate() {
        let png = dir.join(format!("{name}-p{}.png", i + 1));
        render_page_png(&text_pdf, i as u32, 300.0, &png);
        let image = image::open(&png).expect("decode rendered png");
        let rgb = image.to_rgb8();
        let (width_px, height_px) = rgb.dimensions();
        let mut img_dict = Dictionary::new();
        img_dict.set(b"Type", Object::Name(b"XObject".to_vec()));
        img_dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
        img_dict.set(b"Width", Object::Integer(width_px as i64));
        img_dict.set(b"Height", Object::Integer(height_px as i64));
        img_dict.set(b"BitsPerComponent", Object::Integer(8));
        img_dict.set(b"ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
        let mut img_stream = Stream::new(img_dict, rgb.into_raw());
        let _ = img_stream.compress();
        let image_id = doc.add_object(img_stream);
        let content = b"q 612 0 0 792 0 0 cm /Im1 Do Q".to_vec();
        let mut content_stream = Stream::new(Dictionary::new(), content);
        let _ = content_stream.compress();
        let content_id = doc.add_object(content_stream);
        let page_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Page".to_vec()));
            d.set(
                b"MediaBox",
                Object::Array(vec![
                    Object::Integer(0),
                    Object::Integer(0),
                    Object::Integer(612),
                    Object::Integer(792),
                ]),
            );
            d.set(
                b"Resources",
                Object::Dictionary({
                    let mut r = Dictionary::new();
                    r.set(
                        b"XObject",
                        Object::Dictionary({
                            let mut x = Dictionary::new();
                            x.set(b"Im1", Object::Reference(image_id));
                            x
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
    let scan_pdf = dir.join(format!("{name}.pdf"));
    doc.save(&scan_pdf).expect("save scan pdf");
    // The scan must have no text layer at all.
    for i in 0..texts.len() {
        assert!(
            page_text(&scan_pdf, i as u32).unwrap().trim().is_empty(),
            "scan fixture page {} must have no text",
            i + 1
        );
    }
    scan_pdf
}

/// Concatenated content-stream bytes of one page (1-based), for the
/// byte-identical check in V-02.
fn page_content_bytes(pdf: &Path, page_no: u32) -> Vec<u8> {
    let doc = Document::load(pdf).expect("load pdf");
    let pages = doc.get_pages();
    let page_id = pages[&page_no];
    let mut out = Vec::new();
    for content_id in doc.get_page_contents(page_id) {
        let stream = doc
            .get_object(content_id)
            .expect("content object")
            .as_stream()
            .expect("content stream");
        out.extend_from_slice(&stream.content);
    }
    out
}

fn run_ocr(input: &Path, output: &Path, options: &OcrOptions) -> pdf_core::OcrOutcome {
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    ocr_pdf(input, output, options, &mut progress, &cancel).expect("ocr run")
}

#[test]
fn ocr01_three_page_scan_gains_searchable_text() {
    // V-01: 3 clean printed scans, no text layer. Every page gains
    // a hidden layer; the page-2 word is searchable on page 2; the
    // pages display pixel-identical to the input.
    let dir = unique_temp_dir("v01");
    let input = make_scan_pdf(
        &dir,
        "scan3",
        &["alpha bravo charlie", "delta echo foxtrot", "golf hotel india"],
    );
    let output = dir.join("scan3-ocr.pdf");
    let outcome = run_ocr(&input, &output, &OcrOptions::default());
    assert_eq!(outcome.page_count, 3);
    assert_eq!(outcome.ocr_pages, vec![1, 2, 3]);
    assert!(outcome.words >= 9, "expected 9 words, got {}", outcome.words);
    assert!(outcome.failed_pages.is_empty(), "failed: {:?}", outcome.failed_pages);
    assert_eq!(open_and_validate(&output).unwrap().page_count, 3);
    let page2 = page_text(&output, 1).unwrap().to_lowercase();
    assert!(page2.contains("delta"), "page 2 text missing 'delta': {page2:?}");
    assert!(page2.contains("echo"), "page 2 text missing 'echo': {page2:?}");
    let page1 = page_text(&output, 0).unwrap().to_lowercase();
    assert!(page1.contains("alpha"), "page 1 text missing 'alpha': {page1:?}");
    // The pages must display exactly as before: same render pixels.
    for i in 0..3u32 {
        let before = render_page_rgba(&input, i, 150.0).unwrap();
        let after = render_page_rgba(&output, i, 150.0).unwrap();
        assert_eq!((before.width, before.height), (after.width, after.height));
        assert_eq!(before.rgba, after.rgba, "page {} render differs", i + 1);
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ocr01_mixed_text_and_scan_pages() {
    // V-02: page 1 already has real text, page 2 is a scan. Page 1
    // is byte-identical in content; page 2 gains a hidden layer.
    let dir = unique_temp_dir("v02");
    let text_pdf = dir.join("text1.pdf");
    make_text_pdf(&text_pdf, &["real text page one"]);
    let scan_pdf = make_scan_pdf(&dir, "scan1", &["scanned words page two"]);
    let input = dir.join("mixed.pdf");
    {
        let cancel = AtomicBool::new(false);
        let mut progress = |_done: usize, _total: usize| {};
        merge_pdfs(&[text_pdf.as_path(), scan_pdf.as_path()], &input, &mut progress, &cancel)
            .expect("merge mixed pdf");
    }
    let before_page1 = page_content_bytes(&input, 1);
    let output = dir.join("mixed-ocr.pdf");
    let outcome = run_ocr(&input, &output, &OcrOptions::default());
    assert_eq!(outcome.page_count, 2);
    assert_eq!(outcome.skipped_text_pages, vec![1]);
    assert_eq!(outcome.ocr_pages, vec![2]);
    assert_eq!(page_content_bytes(&output, 1), before_page1, "page 1 content must be untouched");
    let page2 = page_text(&output, 1).unwrap().to_lowercase();
    assert!(page2.contains("scanned"), "page 2 text missing 'scanned': {page2:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ocr01_single_page_scan_offline() {
    // V-03: a 1-page scan in an installed language succeeds with
    // the installed data (the CLI path makes no network call) and
    // its words are searchable.
    let dir = unique_temp_dir("v03");
    let input = make_scan_pdf(&dir, "scan1p", &["the quick brown fox jumps"]);
    let output = dir.join("scan1p-ocr.pdf");
    let outcome = run_ocr(&input, &output, &OcrOptions::default());
    assert_eq!(outcome.ocr_pages, vec![1]);
    let text = page_text(&output, 0).unwrap().to_lowercase();
    assert!(text.contains("quick"), "missing 'quick': {text:?}");
    assert!(text.contains("fox"), "missing 'fox': {text:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ocr01_already_searchable_is_noop() {
    // E-01: every page already has real text — no page needs
    // recognition; the output keeps the text.
    let dir = unique_temp_dir("e01");
    let input = dir.join("text.pdf");
    make_text_pdf(&input, &["alpha page one", "bravo page two"]);
    let output = dir.join("text-ocr.pdf");
    let outcome = run_ocr(&input, &output, &OcrOptions::default());
    assert!(outcome.ocr_pages.is_empty());
    assert_eq!(outcome.skipped_text_pages, vec![1, 2]);
    assert_eq!(open_and_validate(&output).unwrap().page_count, 2);
    assert!(page_text(&output, 0).unwrap().contains("alpha"));
    assert!(page_text(&output, 1).unwrap().contains("bravo"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ocr01_blank_page_copied_unchanged() {
    // Rule 4 / E-02: a page with no recognizable words is copied
    // unchanged and the run still succeeds.
    let dir = unique_temp_dir("blank");
    let white_png = dir.join("white.png");
    {
        // Letter at 72 dpi: with `images_to_pdf` the page stays
        // 612x792 pt, so the OCR render stays a sane 2550x3300 px.
        let img = image::RgbImage::new(612, 792);
        img.save(&white_png).expect("save white png");
    }
    let input = dir.join("blank.pdf");
    {
        let cancel = AtomicBool::new(false);
        let mut progress = |_done: usize, _total: usize| {};
        pdf_core::images_to_pdf(&[white_png.as_path()], &input, &mut progress, &cancel)
            .expect("build blank pdf");
    }
    let output = dir.join("blank-ocr.pdf");
    let outcome = run_ocr(&input, &output, &OcrOptions::default());
    assert!(outcome.ocr_pages.is_empty());
    assert_eq!(outcome.no_text_pages, vec![1]);
    assert!(outcome.failed_pages.is_empty());
    assert_eq!(open_and_validate(&output).unwrap().page_count, 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ocr01_unknown_language_fails_before_recognition() {
    // E-05: a picked language with no installed data fails the run
    // before any recognition, and nothing is written.
    let dir = unique_temp_dir("lang");
    let input = make_scan_pdf(&dir, "scan", &["some words here"]);
    let output = dir.join("scan-ocr.pdf");
    let mut options = OcrOptions::default();
    options.languages = vec!["zzz".to_string()];
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let err = ocr_pdf(&input, &output, &options, &mut progress, &cancel).unwrap_err();
    assert!(
        matches!(err, pdf_core::Error::EngineUnavailable { .. }),
        "expected EngineUnavailable, got {err:?}"
    );
    assert!(!output.exists(), "failed run must write nothing");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ocr01_missing_tesseract_fails_plainly() {
    let dir = unique_temp_dir("notess");
    let input = make_scan_pdf(&dir, "scan", &["some words here"]);
    let output = dir.join("scan-ocr.pdf");
    let mut options = OcrOptions::default();
    options.tesseract_binary = PathBuf::from("/nonexistent/tesseract");
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let err = ocr_pdf(&input, &output, &options, &mut progress, &cancel).unwrap_err();
    assert!(
        matches!(err, pdf_core::Error::EngineUnavailable { .. }),
        "expected EngineUnavailable, got {err:?}"
    );
    assert!(!output.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ocr01_encrypted_input_fails_before_recognition() {
    // E-06: an encrypted input fails before any recognition.
    let dir = unique_temp_dir("enc");
    let plain = make_scan_pdf(&dir, "scan", &["secret scanned words"]);
    let input = dir.join("protected.pdf");
    {
        let cancel = AtomicBool::new(false);
        let mut progress = |_done: usize, _total: usize| {};
        protect_pdf(
            &plain,
            "pw",
            None,
            EncryptionStrength::Aes256,
            &pdf_core::ProtectRestrictions::default(),
            None,
            &input,
            &mut progress,
            &cancel,
        )
        .expect("protect fixture");
    }
    let output = dir.join("scan-ocr.pdf");
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let err = ocr_pdf(&input, &output, &OcrOptions::default(), &mut progress, &cancel)
        .unwrap_err();
    assert!(
        matches!(err, pdf_core::Error::EncryptedNoPassword { .. }),
        "expected EncryptedNoPassword, got {err:?}"
    );
    assert!(!output.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ocr01_cancel_writes_nothing() {
    let dir = unique_temp_dir("cancel");
    let input = make_scan_pdf(&dir, "scan", &["words to cancel"]);
    let output = dir.join("scan-ocr.pdf");
    let cancel = AtomicBool::new(true);
    let mut progress = |_done: usize, _total: usize| {};
    let err = ocr_pdf(&input, &output, &OcrOptions::default(), &mut progress, &cancel)
        .unwrap_err();
    assert!(
        matches!(err, pdf_core::Error::Cancelled),
        "expected Cancelled, got {err:?}"
    );
    assert!(!output.exists());
    std::fs::remove_dir_all(&dir).ok();
}
