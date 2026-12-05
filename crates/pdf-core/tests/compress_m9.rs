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

// Compress tests (M9d, T-CMP-01..06).
//
// Fixtures are built here with lopdf + the `image` crate: smooth
// photographic JPEGs (gradient + sine waves + a little noise, so
// they behave like photos but compress predictably), a duplicated
// image shared across two pages as two separate XObjects, and plain
// text PDFs.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use lopdf::{Dictionary, Document, Object, Stream};
use pdf_core::{
    CompressOptions, CompressQuality, compress_pdf, compress_pdf_to_target, open_and_validate,
    page_size_pt,
};
use pdf_core::render::page_text;

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-compress-{}-{}-{}",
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

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

/// Deterministic smooth "photograph": a gradient with sine waves and
/// a little noise. Different seeds give different pixels.
fn photo_jpeg(width: u32, height: u32, seed: u64, quality: u8) -> Vec<u8> {
    let mut state = seed ^ 0x9E3779B97F4A7C15;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            let fx = x as f32 / width as f32;
            let fy = y as f32 / height as f32;
            let wave = 40.0 * (fx * 6.0).sin() + 30.0 * (fy * 9.0 + fx * 4.0).sin();
            let noise = (next() % 21) as f32 - 10.0;
            let base = 90.0 + 90.0 * fx + 60.0 * fy + wave + noise;
            let r = (base).clamp(0.0, 255.0) as u8;
            let g = (base * 0.85 + 20.0).clamp(0.0, 255.0) as u8;
            let b = (base * 0.7 + 40.0).clamp(0.0, 255.0) as u8;
            rgb.extend_from_slice(&[r, g, b]);
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    let mut encoder = JpegEncoder::new_with_quality(&mut out, quality);
    encoder
        .encode(
            &rgb,
            width,
            height,
            image::ExtendedColorType::Rgb8,
        )
        .expect("encode photo jpeg");
    out.into_inner()
}

/// Build a PDF with `pages` full-page photo pages (Letter). Each page
/// gets its own image XObject; `same_image` reuses the same JPEG
/// bytes on every page (the duplicated-image case), otherwise each
/// page gets its own seed.
fn make_photo_pdf(path: &Path, pages: usize, img_w: u32, img_h: u32, same_image: bool) {
    let mut doc = Document::with_version("1.7");
    let shared = if same_image {
        Some(photo_jpeg(img_w, img_h, 1, 90))
    } else {
        None
    };
    let mut page_ids = Vec::new();
    for index in 0..pages {
        let jpeg = match &shared {
            Some(bytes) => bytes.clone(),
            None => photo_jpeg(img_w, img_h, 1000 + index as u64, 90),
        };
        let mut dict = Dictionary::new();
        dict.set(b"Type", Object::Name(b"XObject".to_vec()));
        dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
        dict.set(b"Width", Object::Integer(img_w as i64));
        dict.set(b"Height", Object::Integer(img_h as i64));
        dict.set(b"ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
        dict.set(b"BitsPerComponent", Object::Integer(8));
        dict.set(b"Filter", Object::Name(b"DCTDecode".to_vec()));
        let image_id = doc.add_object(Stream::new(dict, jpeg));
        let content = format!("q 612 0 0 792 0 0 cm /Im{index} Do Q");
        let content_id = doc.add_object(Stream::new(Dictionary::new(), content.into_bytes()));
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
                            x.set(
                                format!("Im{index}").as_bytes(),
                                Object::Reference(image_id),
                            );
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
    doc.save(path).expect("save photo pdf");
}

/// Distinct image object ids across all pages of a document.
fn distinct_image_ids(path: &Path) -> HashSet<(u32, u32)> {
    let doc = Document::load(path).expect("load output");
    let mut ids = HashSet::new();
    for (_, page_id) in doc.get_pages() {
        if let Ok(images) = doc.get_page_images(page_id) {
            for image in images {
                ids.insert((image.id.0, image.id.1 as u32));
            }
        }
    }
    ids
}

fn run_compress(input: &Path, options: &CompressOptions, out: &Path) -> pdf_core::CompressOutcome {
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    compress_pdf(input, options, out, &mut progress, &cancel).expect("compress run")
}

fn run_target(input: &Path, target: u64, out: &Path) -> pdf_core::CompressOutcome {
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    compress_pdf_to_target(input, target, out, &mut progress, &cancel).expect("target run")
}

#[test]
fn cmp01_photo_medium_smaller_same_pages() {
    let dir = unique_temp_dir("cmp01photo");
    let input = dir.join("photos.pdf");
    make_photo_pdf(&input, 10, 1600, 1200, false);
    let input_size = std::fs::metadata(&input).unwrap().len();
    assert!(input_size > 1_000_000, "fixture must be photo-heavy, got {input_size}");
    let out = dir.join("photos-compressed.pdf");
    let outcome = run_compress(&input, &CompressOptions::default(), &out);
    assert_eq!(outcome.input_size, input_size);
    assert!(
        outcome.output_size < input_size,
        "Medium must shrink a photo PDF: {input_size} -> {}",
        outcome.output_size
    );
    assert!(outcome.note.is_none(), "note: {:?}", outcome.note);
    let info = open_and_validate(&out).expect("output opens");
    assert_eq!(info.page_count, 10);
    assert_eq!(page_size_pt(&out, 1).unwrap(), (612.0, 792.0));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cmp01_text_low_not_larger_text_identical() {
    let dir = unique_temp_dir("cmp01text");
    let input = fixture("spike-b-base-3page.pdf");
    let input_size = std::fs::metadata(&input).unwrap().len();
    let out = dir.join("text-compressed.pdf");
    let mut options = CompressOptions::default();
    options.quality = CompressQuality::Low;
    let outcome = run_compress(&input, &options, &out);
    assert!(
        outcome.output_size <= input_size,
        "output must never be larger than input"
    );
    let info = open_and_validate(&out).expect("output opens");
    assert_eq!(info.page_count, 3);
    for page in 1..=3u32 {
        let before = page_text(&input, page - 1).unwrap();
        let after = page_text(&out, page - 1).unwrap();
        assert_eq!(after, before, "page {page} text must be identical");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cmp01_duplicated_image_high_smaller_and_deduped() {
    let dir = unique_temp_dir("cmp01dup");
    let input = dir.join("dup.pdf");
    // Two pages, two separate XObjects, identical JPEG bytes.
    make_photo_pdf(&input, 2, 1600, 1200, true);
    assert_eq!(distinct_image_ids(&input).len(), 2, "fixture has 2 image objects");
    let input_size = std::fs::metadata(&input).unwrap().len();
    let out = dir.join("dup-compressed.pdf");
    let mut options = CompressOptions::default();
    options.quality = CompressQuality::High;
    let outcome = run_compress(&input, &options, &out);
    assert!(
        outcome.output_size < input_size,
        "High must shrink the duplicated-image PDF: {input_size} -> {}",
        outcome.output_size
    );
    assert_eq!(
        distinct_image_ids(&out).len(),
        1,
        "the two pages must share one image object after dedup"
    );
    assert_eq!(open_and_validate(&out).unwrap().page_count, 2);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cmp02_target_100kb_reached() {
    let dir = unique_temp_dir("cmp02");
    let input = dir.join("photos.pdf");
    make_photo_pdf(&input, 4, 1600, 1200, false);
    let input_size = std::fs::metadata(&input).unwrap().len();
    assert!(input_size > 1_000_000, "fixture must be ~2 MB, got {input_size}");
    let out = dir.join("photos-100k.pdf");
    let outcome = run_target(&input, 100 * 1024, &out);
    assert_eq!(outcome.target, Some(100 * 1024));
    assert_eq!(outcome.target_reached, Some(true));
    assert!(
        outcome.output_size <= 100 * 1024,
        "output must reach 100 KB, got {}",
        outcome.output_size
    );
    assert_eq!(open_and_validate(&out).unwrap().page_count, 4);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cmp02_target_already_met_delivers_copy() {
    let dir = unique_temp_dir("cmp02met");
    let input = fixture("spike-b-base-3page.pdf");
    let input_size = std::fs::metadata(&input).unwrap().len();
    assert!(input_size <= 100 * 1024, "fixture must be under 100 KB");
    let out = dir.join("small-100k.pdf");
    let outcome = run_target(&input, 100 * 1024, &out);
    assert_eq!(outcome.target_reached, Some(true));
    assert_eq!(outcome.output_size, input_size);
    let note = outcome.note.expect("target-met note");
    assert!(note.contains("already"), "note: {note}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cmp02_target_unreachable_delivers_smallest() {
    let dir = unique_temp_dir("cmp02unreach");
    let input = dir.join("photos.pdf");
    make_photo_pdf(&input, 4, 1600, 1200, false);
    let input_size = std::fs::metadata(&input).unwrap().len();
    let out = dir.join("photos-10k.pdf");
    let outcome = run_target(&input, 10_000, &out);
    assert_eq!(outcome.target_reached, Some(false));
    assert!(
        outcome.output_size < input_size,
        "smallest output must still be smaller than input"
    );
    assert!(outcome.output_size > 10_000, "10 KB must be unreachable here");
    let note = outcome.note.expect("target-missed note");
    assert!(note.contains("10000"), "note must state the target: {note}");
    assert!(note.contains(&outcome.output_size.to_string()), "note: {note}");
    assert_eq!(open_and_validate(&out).unwrap().page_count, 4);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cmp01_text_only_high_no_reduction_delivers_copy() {
    // A text PDF whose streams are already Flate-compressed and which
    // has no unused objects: nothing can shrink, so the input is
    // delivered as a copy with a note.
    let dir = unique_temp_dir("cmp01nored");
    let input = dir.join("tiny.pdf");
    {
        let mut doc = Document::with_version("1.7");
        let font_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Font".to_vec()));
            d.set(b"Subtype", Object::Name(b"Type1".to_vec()));
            d.set(b"BaseFont", Object::Name(b"Helvetica".to_vec()));
            d.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
            d
        }));
        let mut content = Stream::new(
            Dictionary::new(),
            b"BT /F1 24 Tf 72 720 Td (hello) Tj ET".to_vec(),
        );
        let _ = content.compress();
        let content_id = doc.add_object(content);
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
        let pages_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Pages".to_vec()));
            d.set(b"Kids", Object::Array(vec![Object::Reference(page_id)]));
            d.set(b"Count", Object::Integer(1));
            d
        }));
        if let Ok(page) = doc.get_dictionary_mut(page_id) {
            page.set(b"Parent", Object::Reference(pages_id));
        }
        let catalog_id = doc.add_object(Object::Dictionary({
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Catalog".to_vec()));
            d.set(b"Pages", Object::Reference(pages_id));
            d
        }));
        doc.trailer.set(b"Root", Object::Reference(catalog_id));
        doc.save(&input).expect("save tiny pdf");
    }
    let input_size = std::fs::metadata(&input).unwrap().len();
    let input_bytes = std::fs::read(&input).unwrap();
    let out = dir.join("tiny-compressed.pdf");
    let mut options = CompressOptions::default();
    options.quality = CompressQuality::High;
    let outcome = run_compress(&input, &options, &out);
    assert_eq!(outcome.output_size, input_size);
    assert_eq!(std::fs::read(&out).unwrap(), input_bytes, "output is the input copy");
    assert!(outcome.note.unwrap().contains("no reduction"), "note must say so");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cmp01_cancel_and_corrupt_write_nothing() {
    let dir = unique_temp_dir("cmp01err");
    let input = dir.join("photos.pdf");
    make_photo_pdf(&input, 2, 800, 600, false);
    let out = dir.join("out.pdf");
    // Cancelled before any page is processed.
    let cancelled = AtomicBool::new(true);
    let mut progress = |_done: usize, _total: usize| {};
    let err = compress_pdf(
        &input,
        &CompressOptions::default(),
        &out,
        &mut progress,
        &cancelled,
    )
    .expect_err("cancelled run must fail");
    assert!(matches!(err, pdf_core::Error::Cancelled), "got {err:?}");
    assert!(!out.exists(), "cancelled run must write nothing");
    // Corrupt input: no output file.
    let bad = dir.join("bad.pdf");
    std::fs::write(&bad, b"%PDF-1.7 not really a pdf").unwrap();
    let cancel = AtomicBool::new(false);
    let err = compress_pdf(&bad, &CompressOptions::default(), &out, &mut progress, &cancel)
        .expect_err("corrupt input must fail");
    assert!(!out.exists(), "failed run must write nothing: {err:?}");
    std::fs::remove_dir_all(&dir).ok();
}
