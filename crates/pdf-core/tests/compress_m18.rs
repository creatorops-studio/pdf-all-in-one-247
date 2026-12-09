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

// Compress tests (M18, T-CMP-01): the three quality levels, the
// custom quality / DPI options, and the target-size runs (T-CMP-02..06).
//
// The photo-PDF builders are the same deterministic fixtures as
// `compress_m9.rs` (smooth photographic JPEGs, so they compress
// predictably); the assertions here are about the M18 options,
// not the M9 engine paths.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use lopdf::{Dictionary, Document, Object, Stream};
use pdf_core::{
    CompressOptions, CompressQuality, compress_pdf, compress_pdf_to_target,
};

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-compress-m18-{}-{}-{}",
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

/// Deterministic smooth "photograph" (same generator as compress_m9.rs).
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
        .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .expect("encode photo jpeg");
    out.into_inner()
}

/// Build a PDF with `pages` full-page photo pages (Letter), one
/// image XObject per page (same builder as compress_m9.rs).
fn make_photo_pdf(path: &Path, pages: usize, img_w: u32, img_h: u32) {
    let mut doc = Document::with_version("1.7");
    let mut page_ids = Vec::new();
    for index in 0..pages {
        let jpeg = photo_jpeg(img_w, img_h, 1000 + index as u64, 90);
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

fn run_quality(input: &Path, options: &CompressOptions, out: &Path) -> pdf_core::CompressOutcome {
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    compress_pdf(input, options, out, &mut noop, &cancel).expect("compress run")
}

/// The three levels order strictly on a photo PDF: High (JPEG 85)
/// keeps the most bytes, Medium (70) less, Low (45) least — and
/// every level reports its input/output sizes so the UI can show
/// the reduction percentage.
#[test]
fn cmp18_three_levels_order_by_size() {
    let dir = unique_temp_dir("levels");
    let input = dir.join("photo.pdf");
    make_photo_pdf(&input, 2, 1200, 1600);
    let input_size = std::fs::metadata(&input).unwrap().len();
    let mut sizes = Vec::new();
    for (name, quality) in [
        ("high", CompressQuality::High),
        ("medium", CompressQuality::Medium),
        ("low", CompressQuality::Low),
    ] {
        let out = dir.join(format!("{name}.pdf"));
        let outcome = run_quality(
            &input,
            &CompressOptions {
                quality,
                ..Default::default()
            },
            &out,
        );
        assert_eq!(outcome.input_size, input_size);
        assert_eq!(
            outcome.output_size,
            std::fs::metadata(&out).unwrap().len(),
            "{name}: reported size must match the file"
        );
        assert!(
            outcome.output_size <= input_size,
            "{name}: output must never be larger than the input"
        );
        assert_eq!(outcome.target, None);
        assert_eq!(outcome.target_reached, None);
        sizes.push(outcome.output_size);
    }
    assert!(
        sizes[0] > sizes[1],
        "High ({}) must be larger than Medium ({})",
        sizes[0],
        sizes[1]
    );
    assert!(
        sizes[1] > sizes[2],
        "Medium ({}) must be larger than Low ({})",
        sizes[1],
        sizes[2]
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Custom quality 90 keeps more bytes than custom quality 20, and
/// a custom max DPI of 72 shrinks more than the default 150 at the
/// same quality.
#[test]
fn cmp18_custom_quality_and_dpi() {
    let dir = unique_temp_dir("custom");
    let input = dir.join("photo.pdf");
    make_photo_pdf(&input, 2, 1200, 1600);
    let out90 = dir.join("q90.pdf");
    let outcome90 = run_quality(
        &input,
        &CompressOptions {
            quality: CompressQuality::Custom(90),
            ..Default::default()
        },
        &out90,
    );
    let out20 = dir.join("q20.pdf");
    let outcome20 = run_quality(
        &input,
        &CompressOptions {
            quality: CompressQuality::Custom(20),
            ..Default::default()
        },
        &out20,
    );
    assert!(
        outcome90.output_size > outcome20.output_size,
        "custom 90 ({}) must be larger than custom 20 ({})",
        outcome90.output_size,
        outcome20.output_size
    );
    let out_dpi72 = dir.join("dpi72.pdf");
    let outcome72 = run_quality(
        &input,
        &CompressOptions {
            quality: CompressQuality::Custom(90),
            max_dpi: 72,
            ..Default::default()
        },
        &out_dpi72,
    );
    assert!(
        outcome72.output_size < outcome90.output_size,
        "max DPI 72 ({}) must shrink more than max DPI 150 ({}) at the same quality",
        outcome72.output_size,
        outcome90.output_size
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Target-size runs (T-CMP-02..06): a reachable target is reported
/// reached with an output at or below it; an unreachable target
/// still delivers the smallest output and says so.
#[test]
fn cmp18_target_size_reached_and_not_reached() {
    let dir = unique_temp_dir("target");
    let input = dir.join("photo.pdf");
    make_photo_pdf(&input, 2, 1200, 1600);
    let input_size = std::fs::metadata(&input).unwrap().len();
    // A generous target (the input size itself): reached at once.
    let out_easy = dir.join("easy.pdf");
    let cancel = AtomicBool::new(false);
    let mut noop = |_, _| {};
    let easy = compress_pdf_to_target(&input, input_size, &out_easy, &mut noop, &cancel)
        .expect("target run");
    assert_eq!(easy.target, Some(input_size));
    assert_eq!(easy.target_reached, Some(true));
    assert!(easy.output_size <= input_size);
    assert!(easy.note.as_deref().unwrap_or("").contains("target"));
    // An impossible target (1 byte): the smallest output is
    // delivered, reported not reached.
    let out_hard = dir.join("hard.pdf");
    let hard =
        compress_pdf_to_target(&input, 1, &out_hard, &mut noop, &cancel).expect("target run");
    assert_eq!(hard.target, Some(1));
    assert_eq!(hard.target_reached, Some(false));
    assert!(hard.output_size <= input_size);
    assert!(hard.output_size > 1);
    assert!(hard.note.as_deref().unwrap_or("").contains("not reached"));
    // One of the real T-CMP-02..06 targets (500 KB): the outcome
    // names the target either way.
    let out_500k = dir.join("500k.pdf");
    let mid = compress_pdf_to_target(&input, 500 * 1024, &out_500k, &mut noop, &cancel)
        .expect("target run");
    assert_eq!(mid.target, Some(500 * 1024));
    assert!(mid.target_reached.is_some());
    std::fs::remove_dir_all(&dir).ok();
}
