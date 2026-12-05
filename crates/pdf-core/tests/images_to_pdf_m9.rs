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

// Images to PDF tests (M9, T-C2P-04..11).
//
// Image fixtures are generated in the test with the `image` crate
// (no committed binary fixtures): coloured rectangles of distinct
// sizes, so page order and page size pin the conversion. Page sizes
// and embedded-image dimensions are read back with lopdf.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use image::{DynamicImage, ImageBuffer, ImageFormat, Rgb, Rgba};
use lopdf::Document;
use pdf_core::{images_to_pdf, open_and_validate};

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-images2pdf-{}-{}-{}",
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

fn solid_rgba(w: u32, h: u32, color: [u8; 4]) -> DynamicImage {
    DynamicImage::ImageRgba8(ImageBuffer::from_pixel(w, h, Rgba(color)))
}

fn save_image(dir: &Path, name: &str, image: &DynamicImage, format: ImageFormat) -> PathBuf {
    let path = dir.join(name);
    image
        .save_with_format(&path, format)
        .expect("save test image");
    path
}

/// A JPEG whose bytes carry an EXIF orientation tag (little-endian
/// TIFF header, one IFD entry: tag 0x0112, SHORT, value `orientation`).
/// Inserted as an APP1 segment right after SOI.
fn jpeg_with_exif_orientation(jpeg: &[u8], orientation: u16) -> Vec<u8> {
    assert_eq!(&jpeg[0..2], b"\xff\xd8", "not a JPEG");
    let mut exif: Vec<u8> = Vec::new();
    exif.extend_from_slice(b"Exif\0\0");
    exif.extend_from_slice(b"II*\0"); // little-endian TIFF magic
    exif.extend_from_slice(&8u32.to_le_bytes()); // IFD offset
    exif.extend_from_slice(&1u16.to_le_bytes()); // one entry
    exif.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation tag
    exif.extend_from_slice(&3u16.to_le_bytes()); // SHORT
    exif.extend_from_slice(&1u32.to_le_bytes()); // count 1
    exif.extend_from_slice(&orientation.to_le_bytes());
    exif.extend_from_slice(&[0, 0]); // value padding
    exif.extend_from_slice(&0u32.to_le_bytes()); // next IFD: none
    let mut out = Vec::with_capacity(jpeg.len() + exif.len() + 4);
    out.extend_from_slice(&jpeg[0..2]);
    out.extend_from_slice(b"\xff\xe1");
    out.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&exif);
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// Write a 3-frame TIFF (frames of distinct sizes, in order) with the
/// `tiff` crate encoder.
fn write_3frame_tiff(path: &Path) {
    use tiff::encoder::colortype::RGB8;
    let mut file = std::fs::File::create(path).expect("create tiff");
    let mut encoder = tiff::encoder::TiffEncoder::new(&mut file).expect("tiff encoder");
    for (w, h, color) in [(100u32, 100u32, [200u8, 0, 0]), (200, 100, [0, 200, 0]), (100, 200, [0, 0, 200])] {
        let data: Vec<u8> = (0..(w * h) as usize)
            .flat_map(|_| color)
            .collect();
        encoder
            .write_image::<RGB8>(w, h, &data)
            .expect("write tiff frame");
    }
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
            let x1 = match items[2] {
                lopdf::Object::Integer(n) => n as f32,
                lopdf::Object::Real(r) => r,
                _ => panic!("bad mediabox"),
            };
            let y1 = match items[3] {
                lopdf::Object::Integer(n) => n as f32,
                lopdf::Object::Real(r) => r,
                _ => panic!("bad mediabox"),
            };
            (x1, y1)
        })
        .collect()
}

/// (Width, Height, Filter) of the image XObject of every page.
fn page_images(path: &Path) -> Vec<(i64, i64, Option<String>)> {
    let doc = Document::load(path).expect("load output");
    doc.get_pages()
        .values()
        .map(|id| {
            let dict = doc.get_dictionary(*id).expect("page dict");
            let res = dict.get(b"Resources").expect("resources");
            let res = doc.dereference(res).expect("deref resources").1;
            let res = res.as_dict().expect("resources dict");
            let xobj = res.get(b"XObject").expect("xobject");
            let xobj = doc.dereference(xobj).expect("deref xobject").1;
            let xobj = xobj.as_dict().expect("xobject dict");
            let im = xobj.get(b"Im0").expect("Im0");
            let (im_id, _) = doc.dereference(im).expect("deref Im0");
            let im_id = im_id.expect("Im0 object id");
            let stream = doc.get_object(im_id).expect("image object");
            let stream = stream.as_stream().expect("image stream");
            let w = stream.dict.get(b"Width").expect("width").as_i64().expect("width int");
            let h = stream.dict.get(b"Height").expect("height").as_i64().expect("height int");
            let filter = stream
                .dict
                .get(b"Filter")
                .ok()
                .and_then(|f| f.as_name().ok())
                .map(|n| String::from_utf8_lossy(n).to_string());
            (w, h, filter)
        })
        .collect()
}

fn run(inputs: &[&Path], out: &Path) -> pdf_core::ImagesToPdfOutcome {
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    images_to_pdf(inputs, out, &mut progress, &cancel).expect("images_to_pdf run")
}

#[test]
fn c2p04_vector_normal_three_jpgs() {
    let dir = unique_temp_dir("c2p04");
    // One portrait, two landscape, in a chosen order.
    let portrait = save_image(
        &dir,
        "portrait.jpg",
        &solid_rgb(100, 200, [200, 0, 0]),
        ImageFormat::Jpeg,
    );
    let land1 = save_image(
        &dir,
        "land1.jpg",
        &solid_rgb(200, 100, [0, 200, 0]),
        ImageFormat::Jpeg,
    );
    let land2 = save_image(
        &dir,
        "land2.jpg",
        &solid_rgb(300, 150, [0, 0, 200]),
        ImageFormat::Jpeg,
    );
    let out = dir.join("out.pdf");
    let outcome = run(
        &[portrait.as_path(), land1.as_path(), land2.as_path()],
        &out,
    );
    assert_eq!(outcome.page_count, 3);
    assert!(outcome.failed.is_empty());
    assert_eq!(open_and_validate(&out).unwrap().page_count, 3);
    // Page sizes follow the images (portrait first, then landscape).
    let sizes = page_sizes(&out);
    assert!(sizes[0].1 > sizes[0].0, "portrait page must be taller");
    assert!(sizes[1].0 > sizes[1].1, "landscape page must be wider");
    assert!((sizes[0].0 - 100.0).abs() < 0.01 && (sizes[0].1 - 200.0).abs() < 0.01);
    assert!((sizes[2].0 - 300.0).abs() < 0.01 && (sizes[2].1 - 150.0).abs() < 0.01);
    // JPEG passthrough: the embedded images keep their pixel sizes.
    let images = page_images(&out);
    assert_eq!(images[0].0, 100);
    assert_eq!(images[0].1, 200);
    assert_eq!(images[0].2.as_deref(), Some("DCTDecode"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn c2p04_vector_edge_corrupt_jpg() {
    let dir = unique_temp_dir("c2p04e");
    let good = save_image(
        &dir,
        "good.jpg",
        &solid_rgb(100, 100, [200, 0, 0]),
        ImageFormat::Jpeg,
    );
    let corrupt = dir.join("corrupt.jpg");
    std::fs::write(&corrupt, b"this is not a jpeg at all, just text").unwrap();
    let out = dir.join("out.pdf");
    let outcome = run(&[good.as_path(), corrupt.as_path()], &out);
    assert_eq!(outcome.page_count, 1);
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].path, corrupt);
    assert_eq!(open_and_validate(&out).unwrap().page_count, 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn c2p05_two_pngs_and_transparency() {
    let dir = unique_temp_dir("c2p05");
    let shot1 = save_image(
        &dir,
        "shot1.png",
        &solid_rgb(200, 100, [200, 0, 0]),
        ImageFormat::Png,
    );
    // A PNG with a transparent background: half the pixels fully
    // transparent. The content must stay fully visible (flattened
    // onto white), never lost to transparency handling.
    let mut transparent = ImageBuffer::from_pixel(100, 100, Rgba([0u8, 0, 200, 0]));
    for y in 0..50 {
        for x in 0..100 {
            transparent.put_pixel(x, y, Rgba([200, 0, 0, 255]));
        }
    }
    let shot2 = save_image(
        &dir,
        "transparent.png",
        &DynamicImage::ImageRgba8(transparent),
        ImageFormat::Png,
    );
    let out = dir.join("out.pdf");
    let outcome = run(&[shot1.as_path(), shot2.as_path()], &out);
    assert_eq!(outcome.page_count, 2);
    assert!(outcome.failed.is_empty());
    // PNGs are stored lossless (FlateDecode), not re-encoded as JPEG.
    let images = page_images(&out);
    assert_eq!(images[0].2.as_deref(), Some("FlateDecode"));
    assert_eq!(images[1].2.as_deref(), Some("FlateDecode"));
    assert_eq!((images[1].0, images[1].1), (100, 100));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn c2p06_two_webps() {
    let dir = unique_temp_dir("c2p06");
    let a = save_image(&dir, "a.webp", &solid_rgb(200, 100, [200, 0, 0]), ImageFormat::WebP);
    let b = save_image(&dir, "b.webp", &solid_rgb(100, 200, [0, 200, 0]), ImageFormat::WebP);
    let out = dir.join("out.pdf");
    let outcome = run(&[a.as_path(), b.as_path()], &out);
    assert_eq!(outcome.page_count, 2);
    assert!(outcome.failed.is_empty());
    assert_eq!(open_and_validate(&out).unwrap().page_count, 2);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn c2p08_two_bmps_and_empty_file() {
    let dir = unique_temp_dir("c2p08");
    let a = save_image(&dir, "a.bmp", &solid_rgb(200, 100, [200, 0, 0]), ImageFormat::Bmp);
    let b = save_image(&dir, "b.bmp", &solid_rgb(100, 200, [0, 200, 0]), ImageFormat::Bmp);
    let empty = dir.join("empty.bmp");
    std::fs::write(&empty, b"").unwrap();
    let out = dir.join("out.pdf");
    let outcome = run(&[a.as_path(), b.as_path(), empty.as_path()], &out);
    assert_eq!(outcome.page_count, 2);
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].path, empty);
    assert!(outcome.failed[0].reason.contains("empty"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn c2p10_three_page_tiff() {
    let dir = unique_temp_dir("c2p10");
    let tiff = dir.join("scan.tiff");
    write_3frame_tiff(&tiff);
    let out = dir.join("out.pdf");
    let outcome = run(&[tiff.as_path()], &out);
    assert_eq!(outcome.page_count, 3);
    assert!(outcome.failed.is_empty());
    // Frames in scan order, each page whole at its own size.
    assert_eq!(
        page_images(&out)
            .iter()
            .map(|(w, h, _)| (*w, *h))
            .collect::<Vec<_>>(),
        vec![(100, 100), (200, 100), (100, 200)]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn c2p11_mixed_jpg_png_gif() {
    let dir = unique_temp_dir("c2p11");
    let jpg = save_image(&dir, "a.jpg", &solid_rgb(200, 100, [200, 0, 0]), ImageFormat::Jpeg);
    let png = save_image(&dir, "b.png", &solid_rgb(100, 200, [0, 200, 0]), ImageFormat::Png);
    let gif = save_image(&dir, "c.gif", &solid_rgb(150, 150, [0, 0, 200]), ImageFormat::Gif);
    let out = dir.join("out.pdf");
    let outcome = run(&[jpg.as_path(), png.as_path(), gif.as_path()], &out);
    assert_eq!(outcome.page_count, 3);
    assert!(outcome.failed.is_empty());
    assert_eq!(
        page_images(&out)
            .iter()
            .map(|(w, h, _)| (*w, *h))
            .collect::<Vec<_>>(),
        vec![(200, 100), (100, 200), (150, 150)]
    );
    assert!(
        outcome.notes.iter().any(|n| n.contains("first frame")),
        "GIF first-frame note missing: {:?}",
        outcome.notes
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn c2p11_edge_valid_corrupt_unsupported() {
    let dir = unique_temp_dir("c2p11e");
    let jpg = save_image(&dir, "a.jpg", &solid_rgb(100, 100, [200, 0, 0]), ImageFormat::Jpeg);
    let corrupt = dir.join("bad.png");
    std::fs::write(&corrupt, b"PNG bytes that are not a PNG").unwrap();
    let raw = dir.join("data.raw");
    std::fs::write(&raw, (0..500).map(|i| (i % 251) as u8).collect::<Vec<u8>>()).unwrap();
    let out = dir.join("out.pdf");
    let outcome = run(&[jpg.as_path(), corrupt.as_path(), raw.as_path()], &out);
    assert_eq!(outcome.page_count, 1);
    assert_eq!(outcome.failed.len(), 2);
    assert_eq!(outcome.failed[0].path, corrupt);
    assert_eq!(outcome.failed[1].path, raw);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn exif_orientation_is_honoured() {
    // A landscape JPEG (200x100) stored with EXIF orientation 6
    // (rotate 90° clockwise) must come out as a portrait page.
    let dir = unique_temp_dir("exif");
    let mut buf = Vec::new();
    solid_rgb(200, 100, [200, 0, 0])
        .write_to(&mut std::io::Cursor::new(&mut buf), ImageFormat::Jpeg)
        .expect("encode jpeg");
    let oriented = jpeg_with_exif_orientation(&buf, 6);
    let path = dir.join("photo.jpg");
    std::fs::File::create(&path)
        .unwrap()
        .write_all(&oriented)
        .unwrap();
    let out = dir.join("out.pdf");
    let outcome = run(&[path.as_path()], &out);
    assert_eq!(outcome.page_count, 1);
    let sizes = page_sizes(&out);
    assert!(
        sizes[0].1 > sizes[0].0,
        "EXIF-rotated page must be portrait, got {sizes:?}"
    );
    assert_eq!(
        page_images(&out)
            .iter()
            .map(|(w, h, _)| (*w, *h))
            .collect::<Vec<_>>(),
        vec![(100, 200)]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn extension_mismatch_converts_by_content() {
    // PNG bytes in a file named .jpg: detected by content, converted.
    let dir = unique_temp_dir("mismatch");
    let path = dir.join("photo.jpg");
    solid_rgb(120, 80, [200, 0, 0])
        .save_with_format(&path, ImageFormat::Png)
        .expect("save png as jpg");
    let out = dir.join("out.pdf");
    let outcome = run(&[path.as_path()], &out);
    assert_eq!(outcome.page_count, 1);
    assert!(outcome.failed.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn heic_and_svg_are_reported_not_blank() {
    // U6/U7: no HEIC decoder or SVG renderer is bundled. Both files
    // are reported with a plain reason; the valid file still converts.
    let dir = unique_temp_dir("unsupported");
    let jpg = save_image(&dir, "a.jpg", &solid_rgb(100, 100, [200, 0, 0]), ImageFormat::Jpeg);
    let mut heic = Vec::new();
    heic.extend_from_slice(&[0, 0, 0, 24]);
    heic.extend_from_slice(b"ftypheic");
    heic.extend_from_slice(&[0u8; 64]);
    let heic_path = dir.join("photo.heic");
    std::fs::write(&heic_path, &heic).unwrap();
    let svg_path = dir.join("logo.svg");
    std::fs::write(
        &svg_path,
        b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\"><rect width=\"100\" height=\"100\" fill=\"red\"/></svg>",
    )
    .unwrap();
    let out = dir.join("out.pdf");
    let outcome = run(&[jpg.as_path(), heic_path.as_path(), svg_path.as_path()], &out);
    assert_eq!(outcome.page_count, 1);
    assert_eq!(outcome.failed.len(), 2);
    assert!(
        outcome.failed.iter().any(|f| f.reason.contains("HEIC")),
        "HEIC reason missing: {:?}",
        outcome.failed
    );
    assert!(
        outcome.failed.iter().any(|f| f.reason.contains("SVG")),
        "SVG reason missing: {:?}",
        outcome.failed
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn all_failed_is_error_writes_nothing() {
    let dir = unique_temp_dir("allfail");
    let bad = dir.join("bad.jpg");
    std::fs::write(&bad, b"not an image").unwrap();
    let out = dir.join("out.pdf");
    let cancel = AtomicBool::new(false);
    let mut progress = |_done: usize, _total: usize| {};
    let err = images_to_pdf(&[bad.as_path()], &out, &mut progress, &cancel)
        .expect_err("all-failed run must fail");
    assert!(!out.exists(), "failed run must write nothing: {err:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn images_to_pdf_cancel_writes_nothing() {
    let dir = unique_temp_dir("cancel");
    let jpg = save_image(&dir, "a.jpg", &solid_rgb(100, 100, [200, 0, 0]), ImageFormat::Jpeg);
    let out = dir.join("out.pdf");
    let cancelled = AtomicBool::new(true);
    let mut progress = |_done: usize, _total: usize| {};
    let err = images_to_pdf(&[jpg.as_path()], &out, &mut progress, &cancelled)
        .expect_err("cancelled run must fail");
    assert!(
        matches!(err, pdf_core::Error::Cancelled),
        "expected Cancelled, got {err:?}"
    );
    assert!(!out.exists());
    std::fs::remove_dir_all(&dir).ok();
}
