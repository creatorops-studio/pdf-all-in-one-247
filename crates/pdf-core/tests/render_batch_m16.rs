//! M16: `render_all_pages_rgba` (batch thumbnail render) must
//! produce exactly the same bitmaps as the old per-page
//! `render_page_rgba` loop, in page order.

use pdf_core::render::{render_all_pages_rgba, render_page_rgba};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn pdfium_available() -> bool {
    std::env::var("PDFIUM_LIB")
        .map(|p| std::path::Path::new(&p).exists())
        .unwrap_or(false)
}

#[test]
fn batch_render_matches_per_page_renders() {
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let input = fixture("text-4rot.pdf");
    let mut order = Vec::new();
    let mut batch = Vec::new();
    let count = render_all_pages_rgba(&input, 48.0, |page, bm| {
        order.push(page);
        batch.push(bm);
    })
    .expect("batch render must succeed");
    assert_eq!(count, 4, "text-4rot has 4 pages");
    assert_eq!(order, vec![0, 1, 2, 3], "callback fires in page order");
    for (page, bm) in batch.iter().enumerate() {
        let single = render_page_rgba(&input, page as u32, 48.0)
            .expect("single render must succeed");
        assert_eq!(bm.width, single.width, "page {page} width");
        assert_eq!(bm.height, single.height, "page {page} height");
        assert_eq!(bm.rgba, single.rgba, "page {page} pixels must match");
    }
}

#[test]
fn batch_render_rejects_missing_file() {
    let missing = fixture("does-not-exist.pdf");
    let mut seen = 0;
    let err = render_all_pages_rgba(&missing, 48.0, |_, _| seen += 1)
        .expect_err("missing file must fail");
    assert_eq!(seen, 0, "no page is delivered before the failure");
    let _ = err;
}
