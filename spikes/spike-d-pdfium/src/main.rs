// Spike D — pdfium-render 0.9.6 binding verification.
// Fresh code written for this spike from the spec + public crate docs.
// Usage (run from spikes/spike-d-pdfium):
//   PDFIUM_LIB=./pdfium/lib/libpdfium.so ./target/release/spike-d-pdfium
// Outputs: out/*.png, out/form-filled.pdf, stdout log (also tee'd by caller).
use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

fn fixtures() -> PathBuf {
    PathBuf::from("../../fixtures")
}

fn out_dir() -> PathBuf {
    let d = PathBuf::from("out");
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// FNV-1a 64-bit hash of bytes (stability comparison without extra deps).
fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Non-white pixel stats for an RGB8 image: (non_white, total, mean_luma).
fn image_stats(img: &image::DynamicImage) -> (u64, u64, f64) {
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let total = w as u64 * h as u64;
    let mut non_white = 0u64;
    let mut luma_sum: u64 = 0;
    for p in rgb.pixels() {
        let [r, g, b] = p.0;
        if r != 255 || g != 255 || b != 255 {
            non_white += 1;
        }
        luma_sum += (r as u64 + g as u64 + b as u64) / 3;
    }
    (non_white, total, luma_sum as f64 / total as f64)
}

fn render_page(
    pdfium: &Pdfium,
    pdf: &Path,
    page_index: i32,
    dpi: f32,
    tag: &str,
) -> (i32, i32, u64, u64, f64, u128, PathBuf) {
    let doc = pdfium
        .load_pdf_from_file(pdf, None)
        .unwrap_or_else(|e| panic!("load {:?} failed: {:?}", pdf, e));
    let pages = doc.pages();
    let page = pages.get(page_index).expect("page missing");
    let (w_pt, h_pt) = (page.width().value, page.height().value);
    let t0 = Instant::now();
    let bitmap = page
        .render_with_config(&PdfRenderConfig::new().scale_page_by_factor(dpi / 72.0))
        .expect("render failed");
    let ms = t0.elapsed().as_millis();
    let img = bitmap.as_image().expect("as_image failed");
    let (w, h) = (bitmap.width(), bitmap.height());
    let (non_white, total, mean_luma) = image_stats(&img);
    let raw = img.to_rgb8().into_raw();
    let hash = fnv(&raw);
    let png = out_dir().join(format!("{}.png", tag));
    img.save(&png).expect("png save failed");
    println!(
        "  RENDER {} dpi={} page_pt={}x{} -> bitmap {}x{} (expect {}x{}) ms={} non_white={}/{} ({:.2}%) mean_luma={:.1} fnv={:#x} png={} ({} B)",
        tag,
        dpi,
        w_pt,
        h_pt,
        w,
        h,
        (w_pt * dpi / 72.0).round() as u32,
        (h_pt * dpi / 72.0).round() as u32,
        ms,
        non_white,
        total,
        100.0 * non_white as f64 / total as f64,
        mean_luma,
        hash,
        png.display(),
        std::fs::metadata(&png).unwrap().len()
    );
    (w, h, non_white, hash, mean_luma, ms, png)
}

fn main() {
    let lib = std::env::var("PDFIUM_LIB")
        .unwrap_or_else(|_| "./pdfium/lib/libpdfium.so".to_string());
    println!("== Spike D: pdfium-render 0.9.6 / rustc 1.100.1 / edition 2024");
    println!("== lib path: {}", lib);

    // --- 0. Missing binary must fail cleanly (startup-fail requirement) ---
    println!("-- 0. missing-binary bind --");
    match Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(
        "./does-not-exist/",
    )) {
        Ok(_) => println!("  UNEXPECTED: bind to missing path succeeded"),
        Err(e) => println!("  bind to missing path -> Err({:?}) [clean, typed]", e),
    }

    let pdfium = Arc::new(Pdfium::new(
        Pdfium::bind_to_library(Path::new(&lib)).expect("bind to libpdfium failed"),
    ));
    println!("-- bind OK: {:?}", lib);
    let fx = fixtures();

    // --- 1. Render: thumbnail 150 dpi + full page 300 dpi, stability x2 ---
    println!("-- 1. render text-4rot.pdf p1 --");
    let a = render_page(&pdfium, &fx.join("text-4rot.pdf"), 0, 150.0, "text4rot-p1-150dpi");
    let b = render_page(&pdfium, &fx.join("text-4rot.pdf"), 0, 150.0, "text4rot-p1-150dpi-run2");
    println!(
        "  STABILITY 150dpi: dims equal={} fnv equal={} ({:#x} vs {:#x})",
        a.0 == b.0 && a.1 == b.1,
        a.3 == b.3,
        a.3,
        b.3
    );
    let _ = render_page(&pdfium, &fx.join("text-4rot.pdf"), 0, 300.0, "text4rot-p1-300dpi");

    // --- 2. Render one page of the 200-page fixture, timed; page count ---
    println!("-- 2. render spike-b-big-200page.pdf --");
    let big = fx.join("spike-b-big-200page.pdf");
    let doc = pdfium.load_pdf_from_file(&big, None).expect("load big");
    println!("  page count = {} (expect 200)", doc.pages().len());
    let _ = render_page(&pdfium, &big, 0, 150.0, "big200-p1-150dpi");
    let _ = render_page(&pdfium, &big, 199, 150.0, "big200-p200-150dpi");
    // All 200 pages at 150 dpi, timed.
    let t0 = Instant::now();
    let doc = pdfium.load_pdf_from_file(&big, None).expect("load big 2");
    let mut total_ms = 0u128;
    for (i, page) in doc.pages().iter().enumerate() {
        let s = Instant::now();
        let _ = page
            .render_with_config(&PdfRenderConfig::new().scale_page_by_factor(150.0 / 72.0))
            .expect("render");
        total_ms += s.elapsed().as_millis();
        if i == 0 || i == 199 {
            println!("  big200 page {} rendered", i + 1);
        }
    }
    println!(
        "  ALL 200 pages @150dpi: wall={}ms sum-per-page={}ms mean={:.2}ms/page",
        t0.elapsed().as_millis(),
        total_ms,
        total_ms as f64 / 200.0
    );

    // --- 3. Text with positions vs pdftotext -bbox ---
    println!("-- 3. text+positions text-4rot.pdf p1 (PDF pts, origin bottom-left) --");
    let doc = pdfium
        .load_pdf_from_file(&fx.join("text-4rot.pdf"), None)
        .expect("load text4rot");
    let page = doc.pages().get(0).expect("p1");
    println!("  page size pts: {} x {}", page.width().value, page.height().value);
    let text = page.text().expect("page.text()");
    println!("  chars={} all_text_len={}", text.len(), text.all().len());
    for (i, seg) in text.segments().iter().enumerate().take(12) {
        let r = seg.bounds();
        println!(
            "  seg[{:02}] {:?} bounds L={:.3} B={:.3} R={:.3} T={:.3} (w={:.3} h={:.3})",
            i,
            seg.text(),
            r.left().value,
            r.bottom().value,
            r.right().value,
            r.top().value,
            r.width().value,
            r.height().value
        );
    }
    // First char bounds (tight vs loose).
    let chars = text.chars();
    if let Ok(c0) = chars.get(0) {
        let tb = c0.tight_bounds().unwrap();
        let lb = c0.loose_bounds().unwrap();
        println!(
            "  char[0] {:?} tight L={:.3} B={:.3} R={:.3} T={:.3} | loose L={:.3} B={:.3} R={:.3} T={:.3}",
            c0.unicode_char(),
            tb.left().value,
            tb.bottom().value,
            tb.right().value,
            tb.top().value,
            lb.left().value,
            lb.bottom().value,
            lb.right().value,
            lb.top().value,
        );
    }

    // --- 4. Form fill ---
    println!("-- 4. form fill spike-d-form-1field.pdf --");
    let form_path = fx.join("spike-d-form-1field.pdf");
    let mut doc = pdfium
        .load_pdf_from_file(&form_path, None)
        .expect("load form fixture");
    println!("  document.form() present = {}", doc.form().is_some());
    let filled_path = out_dir().join("form-filled.pdf");
    {
        let pages = doc.pages();
        let page = pages.get(0).expect("form p1");
        let annots = page.annotations();
        println!("  annotations on p1 = {}", annots.len());
        let mut found = false;
        for i in 0..annots.len() {
            let mut annot = annots.get(i).expect("annot get");
            if let Some(field) = annot.as_form_field_mut() {
                let ftype = field.field_type();
                let name = field.name();
                println!("  field[{}] type={:?} name={:?}", i, ftype, name);
                if let Some(tf) = field.as_text_field_mut() {
                    println!("    value before = {:?}", tf.value());
                    tf.set_value("Ada Lovelace").expect("set_value");
                    println!("    value after  = {:?}", tf.value());
                    found = true;
                }
            } else {
                println!("  annot[{}] is not a form field", i);
            }
        }
        println!("  text field found+filled = {}", found);
    }
    doc.save_to_file(&filled_path).expect("save filled");
    println!(
        "  saved {} ({} B)",
        filled_path.display(),
        std::fs::metadata(&filled_path).unwrap().len()
    );
    // Re-open and re-read.
    let doc2 = pdfium
        .load_pdf_from_file(&filled_path, None)
        .expect("reload filled");
    let pages2 = doc2.pages();
    let page2 = pages2.get(0).expect("filled p1");
    for i in 0..page2.annotations().len() {
        let annot = page2.annotations().get(i).expect("annot get 2");
        if let Some(field) = annot.as_form_field() {
            if let Some(tf) = field.as_text_field() {
                println!("  re-read field {:?} value = {:?}", field.name(), tf.value());
            }
        }
    }
    let raw = std::fs::read(&filled_path).unwrap();
    println!(
        "  raw bytes contain 'Ada Lovelace' = {}",
        raw.windows(12).any(|w| w == b"Ada Lovelace")
    );

    // --- 5. Encrypted input, no password ---
    println!("-- 5. encrypted input, no password --");
    let enc_dir = PathBuf::from("../spike-b-lopdf/out");
    for name in [
        "enc-v1-rc4-40.pdf",
        "enc-v2-rc4-128.pdf",
        "enc-v4-aes-128.pdf",
        "enc-v5-aes-256-r6.pdf",
    ] {
        let p = enc_dir.join(name);
        match pdfium.load_pdf_from_file(&p, None) {
            Ok(d) => println!("  {} -> UNEXPECTED Ok, pages={}", name, d.pages().len()),
            Err(e) => println!("  {} -> Err({:?}) [typed, no panic]", name, e),
        }
    }
    match pdfium.load_pdf_from_file(&enc_dir.join("enc-v2-rc4-128.pdf"), Some("user-pass")) {
        Ok(d) => println!(
            "  enc-v2-rc4-128 with user-pass -> Ok, pages={} (sanity)",
            d.pages().len()
        ),
        Err(e) => println!("  enc-v2-rc4-128 with user-pass -> Err({:?})", e),
    }
    match pdfium.load_pdf_from_file(&enc_dir.join("enc-v2-rc4-128.pdf"), Some("wrong-pass")) {
        Ok(_) => println!("  enc-v2 with wrong-pass -> UNEXPECTED Ok"),
        Err(e) => println!("  enc-v2 with wrong-pass -> Err({:?})", e),
    }

    // --- 6. Thread safety: 4 threads render different pages concurrently ---
    println!("-- 6. threads: 4 threads x render big200 pages @150dpi --");
    let shared = Arc::clone(&pdfium);
    let big_path = fx.join("spike-b-big-200page.pdf");
    let t0 = Instant::now();
    std::thread::scope(|s| {
        let mut handles = vec![];
        for t in 0..4i32 {
            let pdfium = Arc::clone(&shared);
            let path = big_path.clone();
            handles.push(s.spawn(move || {
                let doc = pdfium.load_pdf_from_file(&path, None).expect("load in thread");
                let mut ms = 0u128;
                for idx in [t * 50, t * 50 + 25] {
                    let page = doc.pages().get(idx).expect("page in thread");
                    let s0 = Instant::now();
                    let bmp = page
                        .render_with_config(
                            &PdfRenderConfig::new().scale_page_by_factor(150.0 / 72.0),
                        )
                        .expect("render in thread");
                    ms += s0.elapsed().as_millis();
                    assert_eq!((bmp.width(), bmp.height()), (1275, 1650));
                }
                println!("  thread {} done, render ms={}", t, ms);
                ms
            }));
        }
        let mut sum = 0u128;
        for h in handles {
            sum += h.join().expect("thread panicked");
        }
        println!(
            "  threads wall={}ms sum-render={}ms (serialised gateway: no panic)",
            t0.elapsed().as_millis(),
            sum
        );
    });

    println!("== Spike D run complete ==");
}
