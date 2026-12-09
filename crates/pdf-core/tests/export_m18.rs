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

// PDF-to-Images tests (M18, T-CFP-01): the Extract images mode and
// the page selection (the render path already had selection support
// in the engine — M18 wires it to the UI; these tests pin it).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use image::codecs::jpeg::JpegEncoder;
use image::GenericImageView;
use lopdf::{Dictionary, Document, Object, Stream};
use pdf_core::{
    ExportImageFormat, PageSelection, PdfToImagesOptions, extract_embedded_images, pdf_to_images,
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
        "pdf-all-in-one-247-export-m18-{}-{}-{}",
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

fn no_progress() -> impl FnMut(usize, usize) {
    |_done: usize, _total: usize| {}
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

/// Build a PDF with one full-page photo per page (Letter), one
/// image XObject per page — the same builder as compress_m9.rs.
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

/// Build a 1-page PDF with one FlateDecode RGB image (100x50, a
/// red/green split), via lopdf's own stream compression.
fn make_flate_pdf(path: &Path) {
    let mut doc = Document::with_version("1.7");
    let (w, h) = (100u32, 50u32);
    let mut raw = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            if x < w / 2 {
                raw.extend_from_slice(&[200, 30, 30]);
            } else {
                raw.extend_from_slice(&[30, 200, 30]);
            }
            let _ = y;
        }
    }
    let mut dict = Dictionary::new();
    dict.set(b"Type", Object::Name(b"XObject".to_vec()));
    dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
    dict.set(b"Width", Object::Integer(w as i64));
    dict.set(b"Height", Object::Integer(h as i64));
    dict.set(b"ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    dict.set(b"BitsPerComponent", Object::Integer(8));
    let mut stream = Stream::new(dict, raw);
    stream.compress().expect("flate-compress image");
    let image_id = doc.add_object(stream);
    let content = "q 100 0 0 50 0 0 cm /Im0 Do Q";
    let content_id = doc.add_object(Stream::new(Dictionary::new(), content.as_bytes().to_vec()));
    let page_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Page".to_vec()));
        d.set(
            b"MediaBox",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(100),
                Object::Integer(50),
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
                        x.set(b"Im0", Object::Reference(image_id));
                        x
                    }),
                );
                r
            }),
        );
        d.set(b"Contents", Object::Reference(content_id));
        d
    }));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(
            b"Kids",
            Object::Array(vec![Object::Reference(page_id)]),
        );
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
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    doc.save(path).expect("save flate pdf");
}

/// Extract from a 2-page photo PDF: two JPEGs, byte-for-byte the
/// stored images, in page order — nothing is rendered.
#[test]
fn cfp18_extract_jpeg_images() {
    let dir = unique_temp_dir("extract-jpg");
    let input = dir.join("photo.pdf");
    make_photo_pdf(&input, 2, 400, 300);
    let cancel = AtomicBool::new(false);
    let outcome =
        extract_embedded_images(&input, &mut no_progress(), &cancel).expect("extract run");
    assert_eq!(outcome.images.len(), 2, "one image per page");
    assert!(outcome.skipped.is_empty());
    for (index, image) in outcome.images.iter().enumerate() {
        assert_eq!(image.ext, "jpg");
        assert_eq!(image.page, (index + 1) as u32);
        assert_eq!(&image.data[..2], &[0xFF, 0xD8], "JPEG magic bytes");
        // Byte-for-byte the stored JPEG: the extract does not
        // re-encode.
        let expected = photo_jpeg(400, 300, 1000 + index as u64, 90);
        assert_eq!(image.data, expected, "page {} JPEG bytes must match", index + 1);
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Extract from a FlateDecode PDF: one PNG with the right pixels.
#[test]
fn cfp18_extract_flate_image_as_png() {
    let dir = unique_temp_dir("extract-png");
    let input = dir.join("flate.pdf");
    make_flate_pdf(&input);
    let cancel = AtomicBool::new(false);
    let outcome =
        extract_embedded_images(&input, &mut no_progress(), &cancel).expect("extract run");
    assert_eq!(outcome.images.len(), 1);
    assert!(outcome.skipped.is_empty());
    let image = &outcome.images[0];
    assert_eq!(image.ext, "png");
    assert_eq!(image.page, 1);
    assert_eq!(&image.data[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let decoded = image::load_from_memory(&image.data).expect("decode extracted PNG");
    assert_eq!(decoded.dimensions(), (100, 50));
    let rgb = decoded.to_rgb8();
    assert_eq!(rgb.get_pixel(0, 0).0, [200, 30, 30]);
    assert_eq!(rgb.get_pixel(99, 0).0, [30, 200, 30]);
    std::fs::remove_dir_all(&dir).ok();
}

/// A text-only PDF has no embedded images: an empty list, nothing
/// skipped, no error.
#[test]
fn cfp18_extract_text_only_pdf_is_empty() {
    let dir = unique_temp_dir("extract-none");
    let input = fixture("spike-b-base-3page.pdf");
    let cancel = AtomicBool::new(false);
    let outcome =
        extract_embedded_images(&input, &mut no_progress(), &cancel).expect("extract run");
    assert!(outcome.images.is_empty());
    assert!(outcome.skipped.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

/// Page selection on the render path: only page 2 of 3 is exported.
#[test]
fn cfp18_render_page_selection() {
    let dir = unique_temp_dir("render-sel");
    let input = fixture("spike-b-base-3page.pdf");
    let out2 = dir.join("page-2.jpg");
    let cancel = AtomicBool::new(false);
    let options = PdfToImagesOptions {
        selection: PageSelection::Ranges(vec![(2, 2)]),
        ..Default::default()
    };
    let count = pdf_to_images(
        &input,
        ExportImageFormat::Jpeg,
        &options,
        std::slice::from_ref(&out2),
        &mut no_progress(),
        &cancel,
    )
    .expect("render run");
    assert_eq!(count, 1);
    assert!(out2.exists());
    assert!(std::fs::metadata(&out2).unwrap().len() > 0);
    std::fs::remove_dir_all(&dir).ok();
}
