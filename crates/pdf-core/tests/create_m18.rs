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

// Images-to-PDF tests (M18, T-C2P-04/11): fixed page sizes,
// orientation, margins, fit-vs-fill placement, and per-file manual
// rotation. Assertions read the output file back with lopdf:
// MediaBox sizes, the drawn image rectangle in the content stream,
// and the Fill clip operator.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use image::{DynamicImage, ImageBuffer, ImageFormat, Rgb};
use lopdf::Document;
use pdf_core::{
    ImagesFit, ImagesMargin, ImagesOrientation, ImagesPageSize, ImagesToPdfOptions,
    images_to_pdf_with_options,
};

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-images2pdf-m18-{}-{}-{}",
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

fn solid_rgb(w: u32, h: u32, color: [u8; 3]) -> DynamicImage {
    DynamicImage::ImageRgb8(ImageBuffer::from_pixel(w, h, Rgb(color)))
}

fn save_image(dir: &Path, name: &str, image: &DynamicImage, format: ImageFormat) -> PathBuf {
    let path = dir.join(name);
    image
        .save_with_format(&path, format)
        .expect("save test image");
    path
}

/// MediaBox sizes of every page, in order.
fn page_sizes(path: &Path) -> Vec<(f32, f32)> {
    let doc = Document::load(path).expect("load output");
    doc.get_pages()
        .values()
        .map(|id| {
            let dict = doc.get_dictionary(*id).expect("page dict");
            let media = dict.get(b"MediaBox").expect("mediabox");
            let items = media.as_array().expect("mediabox array");
            let num = |o: &lopdf::Object| match o {
                lopdf::Object::Integer(n) => *n as f32,
                lopdf::Object::Real(r) => *r,
                _ => panic!("bad mediabox number"),
            };
            (num(&items[2]), num(&items[3]))
        })
        .collect()
}

/// The drawn image rectangle (w, h) from the page's content stream
/// (`q w 0 0 h x y cm`), plus whether it clips (`re W n`).
fn drawn_rect(path: &Path, page: u32) -> (f32, f32, bool) {
    let doc = Document::load(path).expect("load output");
    let pages = doc.get_pages();
    let id = pages[&page];
    let bytes = doc.get_page_content(id);
    let text = String::from_utf8_lossy(&bytes).to_string();
    let clipped = text.contains("re W n");
    let cm = text.find(" cm ").expect("content must draw the image");
    let before = &text[..cm];
    let nums: Vec<f32> = before
        .split_whitespace()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .iter()
        .rev()
        .map(|t| t.parse::<f32>().expect("cm number"))
        .collect();
    (nums[0], nums[3], clipped)
}

fn run(
    inputs: &[&Path],
    options: &ImagesToPdfOptions,
    out: &Path,
) -> pdf_core::ImagesToPdfOutcome {
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    images_to_pdf_with_options(inputs, options, out, &mut progress, &cancel)
        .expect("images_to_pdf run")
}

fn approx(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 0.01
}

/// Fixed A4 portrait: the page is 595.28 x 841.89 pt and a wide
/// image fills the width, centred vertically (Fit).
#[test]
fn c2p18_a4_portrait_fit() {
    let dir = unique_temp_dir("a4");
    let img = save_image(
        &dir,
        "wide.png",
        &solid_rgb(400, 200, [200, 0, 0]),
        ImageFormat::Png,
    );
    let out = dir.join("a4.pdf");
    let outcome = run(
        &[img.as_path()],
        &ImagesToPdfOptions {
            page_size: ImagesPageSize::A4,
            ..Default::default()
        },
        &out,
    );
    assert_eq!(outcome.page_count, 1);
    let sizes = page_sizes(&out);
    assert!(approx(sizes[0].0, 595.28), "A4 width: {:?}", sizes[0]);
    assert!(approx(sizes[0].1, 841.89), "A4 height: {:?}", sizes[0]);
    let (w, h, clipped) = drawn_rect(&out, 1);
    assert!(approx(w, 595.28), "wide image fills the A4 width: {w}");
    assert!(approx(h, 297.64), "height scales with the image: {h}");
    assert!(!clipped, "Fit must not clip");
    std::fs::remove_dir_all(&dir).ok();
}

/// US Letter landscape: the page is 792 x 612 pt.
#[test]
fn c2p18_letter_landscape() {
    let dir = unique_temp_dir("letter");
    let img = save_image(
        &dir,
        "wide.png",
        &solid_rgb(400, 200, [0, 200, 0]),
        ImageFormat::Png,
    );
    let out = dir.join("letter.pdf");
    run(
        &[img.as_path()],
        &ImagesToPdfOptions {
            page_size: ImagesPageSize::Letter,
            orientation: ImagesOrientation::Landscape,
            ..Default::default()
        },
        &out,
    );
    let sizes = page_sizes(&out);
    assert!(approx(sizes[0].0, 792.0), "Letter landscape width: {:?}", sizes[0]);
    assert!(approx(sizes[0].1, 612.0), "Letter landscape height: {:?}", sizes[0]);
    std::fs::remove_dir_all(&dir).ok();
}

/// Small margins (36 pt each side) shrink the content box: the
/// drawn image is 72 pt narrower than the A4 page.
#[test]
fn c2p18_small_margins_shrink_content_box() {
    let dir = unique_temp_dir("margins");
    let img = save_image(
        &dir,
        "wide.png",
        &solid_rgb(400, 200, [0, 0, 200]),
        ImageFormat::Png,
    );
    let out = dir.join("margins.pdf");
    run(
        &[img.as_path()],
        &ImagesToPdfOptions {
            page_size: ImagesPageSize::A4,
            margin: ImagesMargin::Small,
            ..Default::default()
        },
        &out,
    );
    let sizes = page_sizes(&out);
    assert!(approx(sizes[0].0, 595.28), "page stays A4: {:?}", sizes[0]);
    let (w, _h, _) = drawn_rect(&out, 1);
    assert!(
        approx(w, 595.28 - 72.0),
        "drawn width must be the page minus 2 x 36 pt margins: {w}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Fill covers the content box and clips: a wide image on a
/// portrait A4 page is drawn wider than the box, with a clip path;
/// Fit draws it inside the box without clipping.
#[test]
fn c2p18_fill_covers_and_clips_fit_does_not() {
    let dir = unique_temp_dir("fill");
    let img = save_image(
        &dir,
        "wide.png",
        &solid_rgb(400, 200, [200, 200, 0]),
        ImageFormat::Png,
    );
    let out_fill = dir.join("fill.pdf");
    run(
        &[img.as_path()],
        &ImagesToPdfOptions {
            page_size: ImagesPageSize::A4,
            fit: ImagesFit::Fill,
            ..Default::default()
        },
        &out_fill,
    );
    let (w, h, clipped) = drawn_rect(&out_fill, 1);
    assert!(clipped, "Fill must clip the overflow");
    assert!(
        w > 595.28,
        "Fill draws the image wider than the page width: {w}"
    );
    assert!(approx(h, 841.89), "Fill covers the page height: {h}");
    let out_fit = dir.join("fit.pdf");
    run(
        &[img.as_path()],
        &ImagesToPdfOptions {
            page_size: ImagesPageSize::A4,
            fit: ImagesFit::Fit,
            ..Default::default()
        },
        &out_fit,
    );
    let (w, _h, clipped) = drawn_rect(&out_fit, 1);
    assert!(!clipped, "Fit must not clip");
    assert!(approx(w, 595.28), "Fit stays inside the box: {w}");
    std::fs::remove_dir_all(&dir).ok();
}

/// Manual rotation: one quarter-turn on a Fit page swaps the page
/// dimensions (400x200 image becomes a 200x400 page).
#[test]
fn c2p18_manual_rotation_swaps_fit_page() {
    let dir = unique_temp_dir("rotate");
    let img = save_image(
        &dir,
        "wide.png",
        &solid_rgb(400, 200, [200, 0, 200]),
        ImageFormat::Png,
    );
    let out = dir.join("rotated.pdf");
    run(
        &[img.as_path()],
        &ImagesToPdfOptions {
            rotations: vec![1],
            ..Default::default()
        },
        &out,
    );
    let sizes = page_sizes(&out);
    assert!(approx(sizes[0].0, 200.0), "rotated width: {:?}", sizes[0]);
    assert!(approx(sizes[0].1, 400.0), "rotated height: {:?}", sizes[0]);
    std::fs::remove_dir_all(&dir).ok();
}

/// Manual rotation on a fixed page keeps the page size (the image
/// turns inside the A4 page, it does not resize the page).
#[test]
fn c2p18_manual_rotation_keeps_fixed_page() {
    let dir = unique_temp_dir("rotate-fixed");
    let img = save_image(
        &dir,
        "wide.png",
        &solid_rgb(400, 200, [0, 200, 200]),
        ImageFormat::Png,
    );
    let out = dir.join("rotated.pdf");
    run(
        &[img.as_path()],
        &ImagesToPdfOptions {
            page_size: ImagesPageSize::A4,
            rotations: vec![1],
            ..Default::default()
        },
        &out,
    );
    let sizes = page_sizes(&out);
    assert!(approx(sizes[0].0, 595.28), "page stays A4: {:?}", sizes[0]);
    assert!(approx(sizes[0].1, 841.89), "page stays A4: {:?}", sizes[0]);
    // The turned image is tall, so on a portrait page it fits the
    // height instead of the width.
    let (w, h, _) = drawn_rect(&out, 1);
    assert!(approx(h, 841.89), "turned image fills the height: {h}");
    assert!(w < 595.28, "turned image is narrower than the page: {w}");
    std::fs::remove_dir_all(&dir).ok();
}
