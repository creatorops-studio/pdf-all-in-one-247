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

// PDF to Images + PDF to Text tests (M9, T-CFP-01..05, T-CFP-12).
//
// Image dimensions are checked against the Letter fixtures at the
// chosen DPI (612x792 pt: 1275x1650 px at 150 dpi, 2550x3300 at 300).
// Text is checked with substring/order assertions on the extracted
// `.txt`. The accents fixture is built here with lopdf (WinAnsi
// encoding) so the test does not depend on a committed binary.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use image::GenericImageView;
use lopdf::{Dictionary, Document, Object, Stream};
use pdf_core::{
    ExportImageFormat, PageSelection, PdfToImagesOptions, images_to_pdf, merge_pdfs,
    open_and_validate, pdf_to_images, pdf_to_text,
};

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-export-{}-{}-{}",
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

/// Encode a string to WinAnsi bytes (the characters this test uses).
fn winansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match c {
            'é' => 0xE9,
            'è' => 0xE8,
            'ê' => 0xEA,
            'ë' => 0xEB,
            'ï' => 0xEF,
            'î' => 0xEE,
            'ç' => 0xE7,
            'à' => 0xE0,
            'á' => 0xE1,
            'ô' => 0xF4,
            'ù' => 0xF9,
            'û' => 0xFB,
            '—' => 0x97,
            '–' => 0x96,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            c if (c as u32) < 128 => c as u8,
            c => panic!("no WinAnsi mapping for {c:?}"),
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

/// Build a one-line-per-page text PDF (Helvetica, WinAnsi).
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

/// Whether a decoded image has any pixel that is not (near-)white —
/// i.e. the page's text is visible in it.
fn has_non_white_pixels(path: &Path) -> bool {
    let image = image::open(path).expect("decode exported image");
    let rgba = image.to_rgba8();
    rgba.pixels()
        .any(|p| p[0] < 250 || p[1] < 250 || p[2] < 250)
}

fn run_export(
    input: &Path,
    format: ExportImageFormat,
    options: &PdfToImagesOptions,
    outputs: &[PathBuf],
) -> usize {
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    pdf_to_images(input, format, options, outputs, &mut progress, &cancel).expect("export run")
}

#[test]
fn cfp01_jpg_default_150dpi() {
    let dir = unique_temp_dir("cfp01");
    let input = fixture("spike-b-base-3page.pdf");
    let outputs: Vec<PathBuf> = (1..=3).map(|n| dir.join(format!("report-{n}.jpg"))).collect();
    let count = run_export(&input, ExportImageFormat::Jpeg, &PdfToImagesOptions::default(), &outputs);
    assert_eq!(count, 3);
    for out in &outputs {
        assert!(out.exists(), "missing {}", out.display());
        let image = image::open(out).expect("readable as JPG");
        assert_eq!(image.dimensions(), (1275, 1650), "A4/Letter at 150 dpi");
        assert!(has_non_white_pixels(out), "text must be visible in {out:?}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp01_jpg_higher_dpi_is_larger() {
    let dir = unique_temp_dir("cfp01hi");
    let input = fixture("spike-b-base-3page.pdf");
    let out150 = dir.join("p150.jpg");
    let out300 = dir.join("p300.jpg");
    let mut opt150 = PdfToImagesOptions::default();
    opt150.selection = PageSelection::Ranges(vec![(1, 1)]);
    run_export(
        &input,
        ExportImageFormat::Jpeg,
        &opt150,
        std::slice::from_ref(&out150),
    );
    let mut hi = PdfToImagesOptions::default();
    hi.dpi = 300.0;
    hi.selection = PageSelection::Ranges(vec![(1, 1)]);
    run_export(&input, ExportImageFormat::Jpeg, &hi, std::slice::from_ref(&out300));
    assert_eq!(
        image::open(&out300).unwrap().dimensions(),
        (2550, 3300),
        "Letter at 300 dpi"
    );
    assert!(
        std::fs::metadata(&out300).unwrap().len() > std::fs::metadata(&out150).unwrap().len(),
        "higher resolution must produce a larger file"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp01_scanned_two_pages() {
    // A scanned (image-only) 2-page PDF renders normally.
    let dir = unique_temp_dir("cfp01scan");
    let png = dir.join("scan.png");
    image::DynamicImage::ImageRgb8(image::ImageBuffer::from_pixel(
        200,
        100,
        image::Rgb([40u8, 40, 40]),
    ))
    .save_with_format(&png, image::ImageFormat::Png)
    .unwrap();
    let scanned = dir.join("scanned.pdf");
    {
        let cancel = AtomicBool::new(false);
        let mut progress = |_done: usize, _total: usize| {};
        let outcome = images_to_pdf(
            &[png.as_path(), png.as_path()],
            &scanned,
            &mut progress,
            &cancel,
        )
        .expect("build scanned pdf");
        assert_eq!(outcome.page_count, 2);
    }
    let outputs: Vec<PathBuf> = (1..=2).map(|n| dir.join(format!("scan-{n}.jpg"))).collect();
    let count = run_export(
        &scanned,
        ExportImageFormat::Jpeg,
        &PdfToImagesOptions::default(),
        &outputs,
    );
    assert_eq!(count, 2);
    for out in &outputs {
        assert!(has_non_white_pixels(out), "scanned content visible in {out:?}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp02_png_keeps_transparency() {
    let dir = unique_temp_dir("cfp02");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("page-1.png");
    let mut options = PdfToImagesOptions::default();
    options.selection = PageSelection::Ranges(vec![(1, 1)]);
    run_export(
        &input,
        ExportImageFormat::Png,
        &options,
        std::slice::from_ref(&out),
    );
    let image = image::open(&out).expect("readable as PNG");
    assert_eq!(image.dimensions(), (1275, 1650));
    // The fixture pages carry no background rect: the corner pixel
    // must stay transparent, and the text pixels opaque.
    let rgba = image.to_rgba8();
    assert_eq!(rgba.get_pixel(0, 0)[3], 0, "corner must be transparent");
    assert!(
        rgba.pixels().any(|p| p[3] == 255 && (p[0] < 250 || p[1] < 250 || p[2] < 250)),
        "text pixels must be opaque and visible"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp03_webp_lossless_smaller_than_png() {
    let dir = unique_temp_dir("cfp03");
    let input = fixture("spike-b-base-3page.pdf");
    let png = dir.join("page-1.png");
    let webp = dir.join("page-1.webp");
    let mut options = PdfToImagesOptions::default();
    options.selection = PageSelection::Ranges(vec![(1, 1)]);
    run_export(
        &input,
        ExportImageFormat::Png,
        &options,
        std::slice::from_ref(&png),
    );
    run_export(
        &input,
        ExportImageFormat::WebP,
        &options,
        std::slice::from_ref(&webp),
    );
    let webp_image = image::open(&webp).expect("readable as WebP");
    assert_eq!(webp_image.dimensions(), (1275, 1650));
    assert!(has_non_white_pixels(&webp), "text legible in WebP");
    assert!(
        std::fs::metadata(&webp).unwrap().len() < std::fs::metadata(&png).unwrap().len(),
        "lossless WebP must be smaller than PNG for the same page"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp04_bmp_and_cfp05_tiff() {
    let dir = unique_temp_dir("cfp0405");
    let input = fixture("spike-b-base-2page.pdf");
    let bmps: Vec<PathBuf> = (1..=2).map(|n| dir.join(format!("page-{n}.bmp"))).collect();
    let tiffs: Vec<PathBuf> = (1..=2).map(|n| dir.join(format!("page-{n}.tiff"))).collect();
    assert_eq!(
        run_export(&input, ExportImageFormat::Bmp, &PdfToImagesOptions::default(), &bmps),
        2
    );
    assert_eq!(
        run_export(&input, ExportImageFormat::Tiff, &PdfToImagesOptions::default(), &tiffs),
        2
    );
    for out in bmps.iter().chain(tiffs.iter()) {
        let image = image::open(out).expect("readable image");
        assert_eq!(image.dimensions(), (1275, 1650));
        assert!(has_non_white_pixels(out));
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn export_page_range_selection() {
    let dir = unique_temp_dir("cfprange");
    let input = fixture("spike-b-base-3page.pdf");
    let outputs: Vec<PathBuf> = (2..=3).map(|n| dir.join(format!("page-{n}.jpg"))).collect();
    let mut options = PdfToImagesOptions::default();
    options.selection = PageSelection::Ranges(vec![(2, 3)]);
    let count = run_export(&input, ExportImageFormat::Jpeg, &options, &outputs);
    assert_eq!(count, 2);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn export_errors_and_cancel_write_nothing() {
    let dir = unique_temp_dir("cfperr");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("page-1.jpg");
    // Bad DPI is an error before anything is written.
    let mut bad_dpi = PdfToImagesOptions::default();
    bad_dpi.dpi = 10.0;
    bad_dpi.selection = PageSelection::Ranges(vec![(1, 1)]);
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let err = pdf_to_images(
        &input,
        ExportImageFormat::Jpeg,
        &bad_dpi,
        std::slice::from_ref(&out),
        &mut progress,
        &cancel,
    )
    .expect_err("bad DPI must fail");
    assert!(!out.exists(), "failed run must write nothing: {err:?}");
    // A cancelled run writes nothing.
    let cancelled = AtomicBool::new(true);
    let mut page1 = PdfToImagesOptions::default();
    page1.selection = PageSelection::Ranges(vec![(1, 1)]);
    let err = pdf_to_images(
        &input,
        ExportImageFormat::Jpeg,
        &page1,
        std::slice::from_ref(&out),
        &mut progress,
        &cancelled,
    )
    .expect_err("cancelled run must fail");
    assert!(
        matches!(err, pdf_core::Error::Cancelled),
        "expected Cancelled, got {err:?}"
    );
    assert!(!out.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp12_text_three_pages_in_order() {
    let dir = unique_temp_dir("cfp12");
    let input = fixture("spike-b-base-3page.pdf");
    let out = dir.join("report.txt");
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let outcome = pdf_to_text(&input, &PageSelection::All, &out, &mut progress, &cancel)
        .expect("text run");
    assert_eq!(outcome.pages_with_text, vec![1, 2, 3]);
    assert!(outcome.pages_without_text.is_empty());
    let text = std::fs::read_to_string(&out).expect("read txt");
    let markers = [
        "Spike B page one alpha",
        "Spike B page two bravo",
        "Spike B page three charlie",
    ];
    let mut pos = 0;
    for marker in markers {
        let found = text[pos..].find(marker).expect("marker in text");
        pos += found + marker.len();
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp12_mixed_text_and_scan_reports_textless_page() {
    let dir = unique_temp_dir("cfp12mix");
    // Page 4 is a scan (no text layer).
    let png = dir.join("scan.png");
    image::DynamicImage::ImageRgb8(image::ImageBuffer::from_pixel(
        200,
        100,
        image::Rgb([40u8, 40, 40]),
    ))
    .save_with_format(&png, image::ImageFormat::Png)
    .unwrap();
    let scanned = dir.join("scanned.pdf");
    {
        let cancel = AtomicBool::new(false);
        let mut progress = |_done: usize, _total: usize| {};
        images_to_pdf(&[png.as_path()], &scanned, &mut progress, &cancel).unwrap();
    }
    let input = dir.join("mixed.pdf");
    {
        let cancel = AtomicBool::new(false);
        let mut progress = |_done: usize, _total: usize| {};
        merge_pdfs(
            &[fixture("spike-b-base-3page.pdf").as_path(), scanned.as_path()],
            &input,
            &mut progress,
            &cancel,
        )
        .unwrap();
    }
    let out = dir.join("mixed.txt");
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let outcome = pdf_to_text(&input, &PageSelection::All, &out, &mut progress, &cancel)
        .expect("text run");
    assert_eq!(outcome.pages_with_text, vec![1, 2, 3]);
    assert_eq!(outcome.pages_without_text, vec![4]);
    let text = std::fs::read_to_string(&out).expect("read txt");
    assert!(text.contains("Spike B page one alpha"));
    assert!(text.contains("Spike B page three charlie"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp12_accents_and_punctuation_utf8() {
    let dir = unique_temp_dir("cfp12acc");
    let input = dir.join("accents.pdf");
    make_text_pdf(&input, &["Café naïve façade — résumé, voilà!"]);
    let out = dir.join("accents.txt");
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let outcome = pdf_to_text(&input, &PageSelection::All, &out, &mut progress, &cancel)
        .expect("text run");
    assert_eq!(outcome.pages_with_text, vec![1]);
    let text = std::fs::read_to_string(&out).expect("read txt as UTF-8");
    assert!(
        text.contains("Café naïve façade — résumé, voilà!"),
        "accents must survive as UTF-8, got {text:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cfp12_image_only_pdf_writes_empty_file() {
    let dir = unique_temp_dir("cfp12empty");
    let png = dir.join("scan.png");
    image::DynamicImage::ImageRgb8(image::ImageBuffer::from_pixel(
        200,
        100,
        image::Rgb([40u8, 40, 40]),
    ))
    .save_with_format(&png, image::ImageFormat::Png)
    .unwrap();
    let input = dir.join("scanned.pdf");
    {
        let cancel = AtomicBool::new(false);
        let mut progress = |_done: usize, _total: usize| {};
        images_to_pdf(&[png.as_path()], &input, &mut progress, &cancel).unwrap();
    }
    let out = dir.join("scanned.txt");
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let outcome = pdf_to_text(&input, &PageSelection::All, &out, &mut progress, &cancel)
        .expect("text run");
    assert_eq!(outcome.pages_with_text, Vec::<u32>::new());
    assert_eq!(outcome.pages_without_text, vec![1]);
    assert!(out.exists(), "empty text file must still be written");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "");
    assert_eq!(open_and_validate(&input).unwrap().page_count, 1);
    std::fs::remove_dir_all(&dir).ok();
}
