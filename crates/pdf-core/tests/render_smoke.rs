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

//! Render smoke test for `pdf-core::render` (spike E, spike D's binary).
//!
//! Proves the real thumbnail path end to end: `pdf-core` asks the
//! rendering adapter (PDFium via `pdfium-render` 0.9.6) for a page bitmap
//! and hands RGBA bytes back. Run with `PDFIUM_LIB` pointing at a
//! PDFium library — on this VM, spike D's downloaded binary:
//!
//! ```sh
//! PDFIUM_LIB=$PWD/spikes/spike-d-pdfium/pdfium/lib/libpdfium.so \
//!   cargo test -p pdf-core --test render_smoke
//! ```
//!
//! The test is skipped (not failed) when `PDFIUM_LIB` is unset, because
//! the binary is a packaging artifact, not a build input.

use std::path::PathBuf;

#[test]
fn render_first_page_of_fixture() {
    let Ok(_lib) = std::env::var("PDFIUM_LIB") else {
        eprintln!("SKIPPED: set PDFIUM_LIB to a libpdfium.so to run this test");
        return;
    };
    let pdf: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/text-4rot.pdf");
    assert!(pdf.exists(), "fixture missing: {}", pdf.display());

    let pages = pdf_core::render::page_count(&pdf).expect("page_count");
    assert!(pages >= 1, "fixture should have at least 1 page");

    let bm = pdf_core::render::render_page_rgba(&pdf, 0, 72.0).expect("render page 1");
    assert!(bm.width > 0 && bm.height > 0);
    assert_eq!(bm.rgba.len(), (bm.width * bm.height * 4) as usize);
    let non_white = bm
        .rgba
        .chunks_exact(4)
        .filter(|px| px[0] != 255 || px[1] != 255 || px[2] != 255)
        .count();
    assert!(non_white > 100, "page 1 should have visible text");
    println!(
        "pages={} bitmap={}x{} non_white_px={}",
        pages, bm.width, bm.height, non_white
    );

    // Out-of-range page is a typed error, never a panic.
    assert!(pdf_core::render::render_page_rgba(&pdf, 9999, 72.0).is_err());
}
