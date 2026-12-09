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

//! Engine tests for M21 (boss order 9/12/2026 18:33): Redact
//! (T-SEC-11), Compare (T-VEW-02), Repair (T-CMP-13), Edit (T-EDT-01)
//! and Sign (T-EDT-07). Scan to PDF (T-C2P-35) reuses the M18
//! images-to-PDF engine — the test below pins its A4 page size.
//!
//! The redact tests prove TRUE removal, not a black cover: the
//! sensitive text must be absent from the output file's raw bytes
//! and from its content streams, and the extracted text must not
//! contain it either. The compare tests pin page-pair results
//! (identical / changed / added page) and the report + overlay
//! outputs. The repair tests use the spike-B broken-xref fixture
//! plus freshly damaged copies of a generated PDF.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use lopdf::{Dictionary, Document, Object, Stream};
use pdf_core::{
    CompareChangeKind, CompareMode, CompareOptions, EditItem, EditOptions, ImagesToPdfOptions,
    ImagesPageSize, PageSelection, RedactOptions, RedactRect, SignField, SignFieldKind,
    SignOptions, SignatureFont, SignatureKind, SignaturePlacement, compare_pdfs, edit_pdf,
    find_redact_matches, images_to_pdf_with_options, list_form_fields, open_and_validate,
    page_size_pt, redact_pdf, repair_pdf, sign_pdf,
};
use tempfile::TempDir;

fn dir() -> TempDir {
    TempDir::new().expect("tempdir")
}

fn out(dir: &TempDir, name: &str) -> PathBuf {
    dir.path().join(name)
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

fn no_progress(_done: usize, _total: usize) {}

/// Build a text PDF: one Helvetica line per page, Letter 612x792.
/// Each page's line is drawn with a single `(text) Tj` so the
/// content-stream scrubbing in Redact has exactly one string per
/// line to work on (the same shape the app's own stamp layer
/// produces).
fn make_text_pdf(path: &Path, pages: &[&str]) {
    make_text_pdf_size(path, pages, 24.0);
}

fn make_text_pdf_size(path: &Path, pages: &[&str], size: f32) {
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
        content.extend_from_slice(
            format!("BT /F1 {size} Tf 72 720 Td (").as_bytes(),
        );
        content.extend_from_slice(text.as_bytes());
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
    doc.save(path).expect("save fixture pdf");
}

/// Raw bytes of a file.
fn raw(path: &Path) -> Vec<u8> {
    std::fs::read(path).expect("read file")
}

/// The decoded content bytes of every page, concatenated.
fn all_content(path: &Path) -> Vec<u8> {
    let doc = Document::load(path).expect("load pdf");
    let mut out = Vec::new();
    for page_id in doc.get_pages().values() {
        out.extend_from_slice(&doc.get_page_content(*page_id));
    }
    out
}

/// Extracted text of one page (PDFium — needs PDFIUM_LIB, as in the
/// rest of the suite).
fn page_text(path: &Path, page_index: u32) -> String {
    pdf_core::render::page_text(path, page_index).expect("page text")
}

// ---------------------------------------------------------------------------
// Redact
// ---------------------------------------------------------------------------

#[test]
fn redact_search_text_is_really_gone() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["My secret is hunter2, keep it safe"]);
    let output = out(&d, "out.pdf");
    let options = RedactOptions {
        search_text: "hunter2".to_string(),
        ..Default::default()
    };
    let outcome = redact_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("redact runs");
    assert_eq!(outcome.matches.len(), 1, "one match for hunter2");
    assert_eq!(outcome.pages_redacted, vec![1]);
    assert!(outcome.strings_scrubbed >= 1, "a content string was scrubbed");
    // TRUE removal: the secret is gone from the file bytes, from the
    // content streams, and from the extracted text — not just covered.
    assert!(
        !raw(&output).windows(7).any(|w| w == b"hunter2"),
        "hunter2 must not appear in the output file bytes"
    );
    assert!(
        !all_content(&output).windows(7).any(|w| w == b"hunter2"),
        "hunter2 must not appear in any content stream"
    );
    assert!(
        !page_text(&output, 0).contains("hunter2"),
        "hunter2 must not be extractable from the output"
    );
    // The innocent words survive, and the match was painted black.
    assert!(page_text(&output, 0).contains("secret"), "other text survives");
    assert!(
        all_content(&output).windows(8).any(|w| w == b"0 0 0 rg"),
        "a black rectangle was painted over the match"
    );
    let _ = open_and_validate(&output).expect("output still opens");
}

#[test]
fn redact_preview_matches_the_run() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Call 0912-345-678 or mail boss@example.com today"]);
    let options = RedactOptions {
        find_phone: true,
        find_email: true,
        ..Default::default()
    };
    let preview = find_redact_matches(&input, &options).expect("preview runs");
    assert_eq!(preview.len(), 2, "one phone + one email: {preview:?}");
    assert!(preview.iter().any(|m| m.text.contains("0912-345-678")));
    assert!(preview.iter().any(|m| m.text.contains("boss@example.com")));
    let output = out(&d, "out.pdf");
    let outcome = redact_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("redact runs");
    assert_eq!(outcome.matches.len(), preview.len());
    assert!(
        !raw(&output).windows(12).any(|w| w == b"0912-345-678"),
        "phone must be gone from the output bytes"
    );
    assert!(
        !raw(&output).windows(16).any(|w| w == b"boss@example.com"),
        "email must be gone from the output bytes"
    );
    assert!(page_text(&output, 0).contains("Call"), "other text survives");
}

#[test]
fn redact_manual_rect_from_preview() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Code word SECRET42 on this line"]);
    // The honest flow: preview first, then redact the rectangle the
    // preview found for the word.
    let search = RedactOptions {
        search_text: "SECRET42".to_string(),
        ..Default::default()
    };
    let preview = find_redact_matches(&input, &search).expect("preview runs");
    assert_eq!(preview.len(), 1);
    let rect = preview[0].rect;
    let manual = RedactOptions {
        rects: vec![RedactRect {
            page: 1,
            x0: rect[0] - 2.0,
            y0: rect[1] - 2.0,
            x1: rect[2] + 2.0,
            y1: rect[3] + 2.0,
        }],
        ..Default::default()
    };
    let output = out(&d, "out.pdf");
    redact_pdf(&input, &manual, &output, &mut no_progress, &no_cancel())
        .expect("redact runs");
    assert!(
        !raw(&output).windows(8).any(|w| w == b"SECRET42"),
        "SECRET42 must be gone after a manual-rect redact"
    );
    assert!(
        !page_text(&output, 0).contains("SECRET42"),
        "SECRET42 must not be extractable after a manual-rect redact"
    );
    assert!(page_text(&output, 0).contains("Code word"), "other text survives");
}

#[test]
fn redact_whole_page_keeps_other_pages() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["TOPSECRET page one", "Ordinary page two"]);
    let options = RedactOptions {
        whole_pages: vec![1],
        ..Default::default()
    };
    let output = out(&d, "out.pdf");
    let outcome = redact_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("redact runs");
    assert_eq!(outcome.pages_redacted, vec![1]);
    assert!(
        !page_text(&output, 0).contains("TOPSECRET"),
        "page 1 text must be gone"
    );
    assert!(
        page_text(&output, 1).contains("Ordinary page two"),
        "page 2 must be untouched"
    );
}

#[test]
fn redact_nothing_to_do_fails() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Nothing here"]);
    let output = out(&d, "out.pdf");
    let err = redact_pdf(&input, &RedactOptions::default(), &output, &mut no_progress, &no_cancel())
        .expect_err("empty redact options must fail");
    assert!(err.to_string().contains("nothing to redact"));
    assert!(!output.exists(), "no output on failure");
}

// ---------------------------------------------------------------------------
// Compare
// ---------------------------------------------------------------------------

#[test]
fn compare_identical_files_find_nothing() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Page one", "Page two"]);
    let options = CompareOptions::default();
    let outcome = compare_pdfs(
        &input,
        &input,
        &options,
        d.path(),
        "in",
        &mut no_progress,
        &no_cancel(),
    )
    .expect("compare runs");
    assert_eq!(outcome.different_pages, 0);
    assert_eq!(outcome.identical_pages, 2);
    assert!(outcome.pages.iter().all(|p| p.kind == CompareChangeKind::Identical));
    let report = std::fs::read_to_string(&outcome.report_path).expect("report written");
    assert!(report.contains("0 different"), "report says nothing differs: {report}");
    // The overlay is just the summary page.
    let overlay = open_and_validate(&outcome.overlay_path).expect("overlay opens");
    assert_eq!(overlay.page_count, 1);
}

#[test]
fn compare_one_word_changed_on_page_two() {
    let d = dir();
    let old = out(&d, "old.pdf");
    make_text_pdf(&old, &["Page one", "The cat sits", "Page three"]);
    let new = out(&d, "new.pdf");
    make_text_pdf(&new, &["Page one", "The dog sits", "Page three"]);
    let outcome = compare_pdfs(
        &old,
        &new,
        &CompareOptions::default(),
        d.path(),
        "old",
        &mut no_progress,
        &no_cancel(),
    )
    .expect("compare runs");
    assert_eq!(outcome.identical_pages, 2);
    assert_eq!(outcome.different_pages, 1);
    let changed = outcome
        .pages
        .iter()
        .find(|p| p.page == 2)
        .expect("page 2 compared");
    assert!(
        changed.kind == CompareChangeKind::Both || changed.kind == CompareChangeKind::TextOnly,
        "page 2 is marked changed, got {:?}",
        changed.kind
    );
    assert!(changed.removed.iter().any(|l| l.contains("cat")), "old line listed");
    assert!(changed.added.iter().any(|l| l.contains("dog")), "new line listed");
    assert!(outcome.pages.iter().find(|p| p.page == 1).unwrap().kind == CompareChangeKind::Identical);
    assert!(outcome.pages.iter().find(|p| p.page == 3).unwrap().kind == CompareChangeKind::Identical);
    let report = std::fs::read_to_string(&outcome.report_path).expect("report written");
    assert!(report.contains("Page 2:"), "report names page 2: {report}");
    // Overlay: summary + one side-by-side page.
    let overlay = open_and_validate(&outcome.overlay_path).expect("overlay opens");
    assert_eq!(overlay.page_count, 2);
}

#[test]
fn compare_added_page_is_listed() {
    let d = dir();
    let old = out(&d, "old.pdf");
    make_text_pdf(&old, &["Page one", "Page two"]);
    let new = out(&d, "new.pdf");
    make_text_pdf(&new, &["Page one", "Page two", "Brand new page"]);
    let outcome = compare_pdfs(
        &old,
        &new,
        &CompareOptions::default(),
        d.path(),
        "old",
        &mut no_progress,
        &no_cancel(),
    )
    .expect("compare runs");
    let added = outcome
        .pages
        .iter()
        .find(|p| p.page == 3)
        .expect("page 3 compared");
    assert_eq!(added.kind, CompareChangeKind::AddedPage);
    assert!(added.added.iter().any(|l| l.contains("Brand new page")));
    let report = std::fs::read_to_string(&outcome.report_path).expect("report written");
    assert!(report.contains("page added"), "report lists the added page: {report}");
}

#[test]
fn compare_visual_only_change() {
    let d = dir();
    let old = out(&d, "old.pdf");
    make_text_pdf_size(&old, &["Same words here"], 24.0);
    let new = out(&d, "new.pdf");
    make_text_pdf_size(&new, &["Same words here"], 40.0);
    let outcome = compare_pdfs(
        &old,
        &new,
        &CompareOptions::default(),
        d.path(),
        "old",
        &mut no_progress,
        &no_cancel(),
    )
    .expect("compare runs");
    let changed = outcome.pages.iter().find(|p| p.page == 1).expect("page 1");
    assert_eq!(
        changed.kind,
        CompareChangeKind::VisualOnly,
        "same text at a bigger size is a visual-only change, got {:?} (diff {:.1}%)",
        changed.kind,
        changed.visual_diff_pct
    );
    assert!(changed.visual_diff_pct > 0.0);
    assert!(!changed.diff_cells.is_empty(), "changed regions are boxed");
}

#[test]
fn compare_overlay_mode_writes_overlay_pdf() {
    let d = dir();
    let old = out(&d, "old.pdf");
    make_text_pdf(&old, &["Alpha"]);
    let new = out(&d, "new.pdf");
    make_text_pdf(&new, &["Beta"]);
    let options = CompareOptions {
        mode: CompareMode::Overlay,
        ..Default::default()
    };
    let outcome = compare_pdfs(&old, &new, &options, d.path(), "old", &mut no_progress, &no_cancel())
        .expect("compare runs");
    assert_eq!(outcome.different_pages, 1);
    let _ = open_and_validate(&outcome.overlay_path).expect("overlay opens");
    assert!(outcome.report_path.exists());
}

// ---------------------------------------------------------------------------
// Repair
// ---------------------------------------------------------------------------

#[test]
fn repair_broken_xref_fixture() {
    let d = dir();
    let input = fixture("spike-b-broken-xref.pdf");
    assert!(input.exists(), "spike-B broken-xref fixture missing");
    let output = out(&d, "repaired.pdf");
    let outcome = repair_pdf(&input, &output, &mut no_progress, &no_cancel())
        .expect("repair runs on the broken-xref fixture");
    assert!(outcome.verified, "output verified to open");
    assert!(outcome.pages_recovered >= 1);
    let info = open_and_validate(&output).expect("repaired file opens");
    assert_eq!(info.page_count, outcome.pages_recovered);
}

#[test]
fn repair_garbage_prefix_and_missing_trailer() {
    let d = dir();
    let base = out(&d, "base.pdf");
    make_text_pdf(&base, &["Page one", "Page two", "Page three"]);
    // Damage 1: garbage before the header.
    let mut bytes = raw(&base);
    let mut damaged = b"GARBAGEGARBAGE".to_vec();
    damaged.extend_from_slice(&bytes);
    let input = out(&d, "garbage.pdf");
    std::fs::write(&input, &damaged).unwrap();
    let output = out(&d, "fixed1.pdf");
    let outcome = repair_pdf(&input, &output, &mut no_progress, &no_cancel())
        .expect("repair strips the garbage prefix");
    assert_eq!(outcome.pages_recovered, 3);
    assert!(page_text(&output, 2).contains("Page three"));
    // Damage 2: cut the file at the xref table (trailer gone).
    bytes = raw(&base);
    let xref_at = bytes
        .windows(4)
        .position(|w| w == b"xref")
        .expect("xref present");
    let input2 = out(&d, "noxref.pdf");
    std::fs::write(&input2, &bytes[..xref_at]).unwrap();
    let output2 = out(&d, "fixed2.pdf");
    let outcome2 = repair_pdf(&input2, &output2, &mut no_progress, &no_cancel())
        .expect("repair rebuilds a missing xref table");
    assert_eq!(outcome2.pages_recovered, 3);
    assert!(outcome2.damage_found.iter().any(|m| m.contains("cross-reference")));
}

#[test]
fn repair_truncated_file_salvages_early_pages() {
    let d = dir();
    let base = out(&d, "base.pdf");
    make_text_pdf(&base, &["Page one", "Page two", "Page three"]);
    let bytes = raw(&base);
    // Cut the file in half: the later pages cannot survive, the
    // first page's objects are all before the cut. (The truncated
    // file keeps no Pages node, so the repair cannot know the
    // original page count — it reports what it recovered.)
    let input = out(&d, "cut.pdf");
    std::fs::write(&input, &bytes[..bytes.len() / 2]).unwrap();
    let output = out(&d, "fixed.pdf");
    let outcome = repair_pdf(&input, &output, &mut no_progress, &no_cancel())
        .expect("a truncated file still repairs to its early pages");
    assert!(
        outcome.pages_recovered >= 1 && outcome.pages_recovered < 3,
        "some but not all pages survive: {outcome:?}"
    );
    assert!(outcome.verified, "salvaged file verified to open");
    let info = open_and_validate(&output).expect("salvaged file opens");
    assert_eq!(info.page_count, outcome.pages_recovered);
    assert!(page_text(&output, 0).contains("Page one"), "page 1 survived");
}

#[test]
fn repair_missing_content_stream_reports_the_lost_page() {
    let d = dir();
    let base = out(&d, "base.pdf");
    make_text_pdf(&base, &["Page one", "Page two", "Page three"]);
    let bytes = raw(&base);
    // Delete the whole object holding page 3's content stream (the
    // object whose body contains "(Page three)"): the page dict
    // survives but its content is gone, so the repair must report
    // page 3 as lost and keep pages 1–2.
    let text = String::from_utf8_lossy(&bytes);
    let anchor = text.find("(Page three)").expect("page 3 text in file");
    let obj_start = text[..anchor].rfind(" obj").expect("object header");
    let obj_num_start = text[..obj_start].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let end = text[obj_start..]
        .find("endobj")
        .map(|p| obj_start + p + 6)
        .expect("endobj");
    let mut damaged = bytes[..obj_num_start].to_vec();
    damaged.extend_from_slice(&bytes[end..]);
    let input = out(&d, "nocontent.pdf");
    std::fs::write(&input, &damaged).unwrap();
    let output = out(&d, "fixed.pdf");
    let outcome = repair_pdf(&input, &output, &mut no_progress, &no_cancel())
        .expect("repair reports the lost page");
    assert_eq!(outcome.pages_recovered, 2, "pages 1-2 survive: {outcome:?}");
    assert_eq!(outcome.pages_lost, vec![3], "page 3 is reported lost");
    let info = open_and_validate(&output).expect("repaired file opens");
    assert_eq!(info.page_count, 2);
    assert!(page_text(&output, 1).contains("Page two"));
}

#[test]
fn repair_random_bytes_produces_no_output() {
    let d = dir();
    let input = out(&d, "random.pdf");
    std::fs::write(&input, b"this is not a pdf at all, just random bytes 12345").unwrap();
    let output = out(&d, "fixed.pdf");
    let err = repair_pdf(&input, &output, &mut no_progress, &no_cancel())
        .expect_err("random bytes must not repair");
    assert!(err.to_string().contains("nothing could be recovered"));
    assert!(!output.exists(), "no output file on unrecoverable input");
}

// ---------------------------------------------------------------------------
// Edit
// ---------------------------------------------------------------------------

fn png_fixture(dir: &TempDir, name: &str) -> PathBuf {
    // A 20x10 red PNG, written with the image crate.
    let path = dir.path().join(name);
    let img = image::RgbImage::from_fn(20, 10, |_, _| image::Rgb([200, 30, 30]));
    img.save(&path).expect("write png fixture");
    path
}

#[test]
fn edit_adds_text_and_keeps_original() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Original words here"]);
    let output = out(&d, "out.pdf");
    let options = EditOptions {
        items: vec![EditItem::Text {
            page: 1,
            x_mm: 20.0,
            y_mm: 100.0,
            text: "HELLO-ADDED".to_string(),
            font: "Arial".to_string(),
            size_pt: 14.0,
            color: (1.0, 0.0, 0.0),
        }],
        form_values: vec![],
    };
    let outcome = edit_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("edit runs");
    assert_eq!(outcome.items_applied, 1);
    let content = all_content(&output);
    assert!(
        content.windows(11).any(|w| w == b"HELLO-ADDED"),
        "added text is in the output content"
    );
    assert!(
        page_text(&output, 0).contains("Original words here"),
        "original text is untouched"
    );
    assert!(page_text(&output, 0).contains("HELLO-ADDED"));
}

#[test]
fn edit_shapes_and_image() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Base page"]);
    let png = png_fixture(&d, "red.png");
    let output = out(&d, "out.pdf");
    let options = EditOptions {
        items: vec![
            EditItem::Rect {
                page: 1,
                x_mm: 10.0,
                y_mm: 10.0,
                w_mm: 30.0,
                h_mm: 20.0,
                color: (0.0, 0.0, 1.0),
                fill: false,
                width_pt: 1.0,
            },
            EditItem::Ellipse {
                page: 1,
                x_mm: 50.0,
                y_mm: 10.0,
                w_mm: 30.0,
                h_mm: 20.0,
                color: (0.0, 0.5, 0.0),
                fill: true,
                width_pt: 1.0,
            },
            EditItem::Line {
                page: 1,
                x1_mm: 10.0,
                y1_mm: 50.0,
                x2_mm: 60.0,
                y2_mm: 50.0,
                color: (0.0, 0.0, 0.0),
                width_pt: 1.0,
            },
            EditItem::Arrow {
                page: 1,
                x1_mm: 10.0,
                y1_mm: 60.0,
                x2_mm: 60.0,
                y2_mm: 60.0,
                color: (0.0, 0.0, 0.0),
                width_pt: 1.0,
            },
            EditItem::Freehand {
                page: 1,
                points_mm: vec![(10.0, 70.0), (20.0, 75.0), (30.0, 70.0)],
                color: (0.0, 0.0, 0.0),
                width_pt: 1.5,
            },
            EditItem::Highlight {
                page: 1,
                x_mm: 10.0,
                y_mm: 80.0,
                w_mm: 40.0,
                h_mm: 8.0,
                color: (1.0, 1.0, 0.0),
            },
            EditItem::WhiteOut {
                page: 1,
                x_mm: 10.0,
                y_mm: 90.0,
                w_mm: 40.0,
                h_mm: 8.0,
            },
            EditItem::Image {
                page: 1,
                x_mm: 100.0,
                y_mm: 10.0,
                w_mm: 20.0,
                h_mm: 10.0,
                path: png,
            },
        ],
        form_values: vec![],
    };
    let outcome = edit_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("edit runs");
    assert_eq!(outcome.items_applied, 8);
    let content = all_content(&output);
    let text = String::from_utf8_lossy(&content);
    assert!(text.contains(" re S"), "rectangle stroked");
    assert!(text.contains(" c "), "ellipse uses Bezier curves");
    assert!(text.contains(" l S"), "line stroked");
    assert!(text.contains(" h f"), "arrow head filled");
    assert!(text.contains("/GS-ED gs") || text.contains(" gs"), "highlight is translucent");
    assert!(text.contains("1 1 1 rg"), "white-out paints white");
    let doc = Document::load(&output).expect("load output");
    let raw_bytes = raw(&output);
    assert!(
        raw_bytes.windows(6).any(|w| w == b"/Image"),
        "image XObject embedded"
    );
    let _ = doc;
    let _ = open_and_validate(&output).expect("output opens");
}

#[test]
fn edit_form_fill() {
    let d = dir();
    let input = fixture("spike-d-form-1field.pdf");
    assert!(input.exists(), "form fixture missing");
    let fields = list_form_fields(&input).expect("list form fields");
    assert_eq!(fields.len(), 1, "the fixture has one text field: {fields:?}");
    let output = out(&d, "out.pdf");
    let options = EditOptions {
        items: vec![],
        form_values: vec![(fields[0].clone(), "Filled value".to_string())],
    };
    let outcome = edit_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("edit runs");
    assert_eq!(outcome.fields_filled, vec![fields[0].clone()]);
    assert!(outcome.fields_missing.is_empty());
    let raw_bytes = raw(&output);
    assert!(
        raw_bytes.windows(12).any(|w| w == b"Filled value"),
        "the filled value is stored in the output"
    );
    // A missing field is reported, not silently dropped.
    let options2 = EditOptions {
        items: vec![],
        form_values: vec![("NoSuchField".to_string(), "x".to_string())],
    };
    let output2 = out(&d, "out2.pdf");
    let outcome2 = edit_pdf(&input, &options2, &output2, &mut no_progress, &no_cancel())
        .expect("edit runs with a missing field");
    assert_eq!(outcome2.fields_missing, vec!["NoSuchField".to_string()]);
}

#[test]
fn edit_empty_fails() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Base"]);
    let output = out(&d, "out.pdf");
    let err = edit_pdf(
        &input,
        &EditOptions::default(),
        &output,
        &mut no_progress,
        &no_cancel(),
    )
    .expect_err("an edit with nothing to add must fail");
    assert!(err.to_string().contains("nothing to add"));
}

// ---------------------------------------------------------------------------
// Sign
// ---------------------------------------------------------------------------

#[test]
fn sign_typed_signature_lands_on_the_page() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Contract page"]);
    let output = out(&d, "out.pdf");
    let options = SignOptions {
        signature: Some(SignaturePlacement {
            page: 1,
            x_mm: 100.0,
            y_mm: 200.0,
            width_mm: 60.0,
            kind: SignatureKind::Typed {
                text: "Nguyen Duc Tuyen".to_string(),
                font: SignatureFont::Script,
            },
            color: (0.0, 0.0, 0.8),
        }),
        fields: vec![SignField {
            kind: SignFieldKind::Name,
            page: 1,
            x_mm: 100.0,
            y_mm: 220.0,
            width_mm: 60.0,
            text: "Nguyen Duc Tuyen".to_string(),
        }],
    };
    let outcome = sign_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("sign runs");
    assert!(outcome.placed);
    assert_eq!(outcome.fields_placed, 1);
    assert!(
        page_text(&output, 0).contains("Nguyen Duc Tuyen"),
        "the signature is extractable text on the page"
    );
    let content = all_content(&output);
    assert!(
        raw(&output).windows(12).any(|w| w == b"Times-Italic"),
        "the typed signature uses the script font (in the font dictionary)"
    );
    let _ = content;
    let _ = open_and_validate(&output).expect("output opens");
}

#[test]
fn sign_drawn_and_image_signatures() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Sign here"]);
    let png = png_fixture(&d, "sig.png");
    let output = out(&d, "out.pdf");
    let options = SignOptions {
        signature: Some(SignaturePlacement {
            page: 1,
            x_mm: 20.0,
            y_mm: 200.0,
            width_mm: 60.0,
            kind: SignatureKind::Drawn {
                strokes: vec![vec![(0.0, 0.5), (0.3, 0.1), (0.6, 0.9), (1.0, 0.5)]],
            },
            color: (0.0, 0.0, 0.0),
        }),
        fields: vec![],
    };
    let outcome = sign_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("drawn sign runs");
    assert!(outcome.placed);
    let content = all_content(&output);
    assert!(
        String::from_utf8_lossy(&content).contains(" l\n"),
        "the drawn strokes are path operators"
    );
    // Image signature.
    let output2 = out(&d, "out2.pdf");
    let options2 = SignOptions {
        signature: Some(SignaturePlacement {
            page: 1,
            x_mm: 20.0,
            y_mm: 200.0,
            width_mm: 40.0,
            kind: SignatureKind::Image { path: png },
            color: (0.0, 0.0, 0.0),
        }),
        fields: vec![],
    };
    sign_pdf(&input, &options2, &output2, &mut no_progress, &no_cancel())
        .expect("image sign runs");
    assert!(
        raw(&output2).windows(6).any(|w| w == b"/Image"),
        "the uploaded signature image is embedded"
    );
}

#[test]
fn sign_empty_name_fails() {
    let d = dir();
    let input = out(&d, "in.pdf");
    make_text_pdf(&input, &["Contract"]);
    let output = out(&d, "out.pdf");
    let options = SignOptions {
        signature: Some(SignaturePlacement {
            page: 1,
            x_mm: 20.0,
            y_mm: 200.0,
            width_mm: 60.0,
            kind: SignatureKind::Typed {
                text: "   ".to_string(),
                font: SignatureFont::Script,
            },
            color: (0.0, 0.0, 0.0),
        }),
        fields: vec![],
    };
    let err = sign_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect_err("an empty typed signature must fail");
    assert!(err.to_string().contains("type a name"));
}

// ---------------------------------------------------------------------------
// Scan to PDF (T-C2P-35): the checkable part — images in, page size,
// order and rotation, one PDF out (M18 engine).
// ---------------------------------------------------------------------------

#[test]
fn scan_to_pdf_a4_page_size() {
    let d = dir();
    let png = png_fixture(&d, "scan.png");
    let output = out(&d, "scan.pdf");
    let options = ImagesToPdfOptions {
        page_size: ImagesPageSize::A4,
        ..Default::default()
    };
    let outcome = images_to_pdf_with_options(
        &[png.as_path()],
        &options,
        &output,
        &mut no_progress,
        &no_cancel(),
    )
    .expect("scan engine runs");
    assert_eq!(outcome.page_count, 1);
    // A4 = 595 x 842 pt.
    let (w, h) = page_size_pt(&output, 1).expect("page size reads back");
    assert!((w - 595.0).abs() < 1.0 && (h - 842.0).abs() < 1.0, "A4 page: {w}x{h}");
}
