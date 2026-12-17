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

//! egui_kittest for the Auto-Rotate weak-page fixes (boss order
//! 2026-12-17 14:50): the results table must visibly mark a page
//! saved by the 300 dpi retry (`osd-retry`), a page rotated by the
//! confident majority (`osd-majority`), and a skipped weak page
//! (`unchanged` with its low confidence), and the notice must name
//! the majority and skipped pages with their reasons.
//!
//! The rows are synthetic (injected via
//! `PdfApp::set_rotation_result_for_test`) because a real scan's OSD
//! confidences are machine-dependent; the rendering path, the
//! method labels and the notice text are the real ones. The
//! screenshot is saved as evidence under
//! ~/workspace/your_files/PDF-M11-test-evidence/AUTOROTATE-FIX/.

use std::path::PathBuf;

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::PdfApp;
use pdf_all_in_one_247::i18n::{self, Language, RotationNoteEntry};
use pdf_core::{DetectionMethod, PageRotationResult};
use tempfile::TempDir;

fn row(
    page: u32,
    rotation: u16,
    confidence: Option<f32>,
    guessed_rotation: Option<u16>,
    initial_confidence: Option<f32>,
    method: DetectionMethod,
) -> PageRotationResult {
    PageRotationResult {
        page,
        rotation,
        confidence,
        guessed_rotation,
        initial_confidence,
        method,
    }
}

/// Six synthetic rows: two confident OSD pages, one saved by the
/// 300 dpi retry, one rotated by majority, one skipped weak page,
/// one failed page.
fn synthetic_rows() -> Vec<PageRotationResult> {
    vec![
        row(1, 270, Some(12.40), Some(270), None, DetectionMethod::Osd),
        row(2, 270, Some(8.44), Some(270), None, DetectionMethod::Osd),
        row(
            3,
            270,
            Some(2.41),
            Some(270),
            Some(0.22),
            DetectionMethod::OsdRetry,
        ),
        row(
            4,
            270,
            Some(1.10),
            Some(270),
            Some(0.80),
            DetectionMethod::OsdMajority,
        ),
        row(
            5,
            0,
            Some(0.85),
            Some(90),
            Some(0.40),
            DetectionMethod::Unchanged,
        ),
        row(6, 0, None, None, None, DetectionMethod::Failed),
    ]
}

fn synthetic_notice(lang: Language) -> String {
    let done = i18n::done_notice(lang, 1);
    let entries = vec![
        RotationNoteEntry::Majority {
            file: None,
            page: 4,
            angle: 270,
            confidence: 1.10,
        },
        RotationNoteEntry::SkippedLowConfidence {
            file: None,
            page: 5,
            guessed_angle: 90,
            confidence: 0.85,
        },
        RotationNoteEntry::Failed {
            file: None,
            page: 6,
        },
    ];
    format!("{done}{}", i18n::rotation_detail_note(lang, &entries))
}

fn harness_with_rows(lang: Language) -> (TempDir, Harness<'static, PdfApp>) {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = Harness::builder()
        .with_size([1280.0, 800.0])
        .with_accessibility_check(false)
        .build_eframe(move |cc| {
            let _report = i18n::install_spike_fonts(&cc.egui_ctx);
            PdfApp::with_language(lang)
        });
    harness
        .state_mut()
        .use_test_usage(dir.path().join("usage.json"));
    harness
        .state_mut()
        .set_output_dir_for_test(dir.path().to_path_buf());
    harness
        .state_mut()
        .set_rotation_result_for_test(synthetic_rows(), synthetic_notice(lang));
    harness.step();
    harness.step();
    (dir, harness)
}

#[test]
fn autorotate_table_marks_retry_majority_and_skipped_pages() {
    let (_dir, mut harness) = harness_with_rows(Language::English);
    // Method column: retry and majority pages are marked as such,
    // the skipped weak page shows its low confidence.
    harness.get_by_label("osd-retry");
    harness.get_by_label("osd-majority");
    harness.get_by_label("unchanged");
    harness.get_by_label("failed");
    harness.get_by_label("2.41");
    harness.get_by_label("1.10");
    harness.get_by_label("0.85");
    // The notice names the majority page and the skipped page with
    // the reason (guessed angle + confidence), not just a count.
    let notice = harness.state().notice().to_string();
    assert!(
        notice.contains("Page 4 was rotated to 270° by majority vote"),
        "notice must name the majority page: {notice}"
    );
    assert!(
        notice.contains(
            "Page 5 was left unchanged — orientation confidence too low (best guess 90°, confidence 0.85, below 2.00)"
        ),
        "notice must name the skipped page with its reason: {notice}"
    );
    assert!(
        notice.contains("Page 6 was left unchanged — detection failed"),
        "notice must name the failed page: {notice}"
    );
    // Evidence screenshot (synthetic rows, real rendering).
    let home = std::env::var("HOME").expect("HOME must be set");
    let evidence = PathBuf::from(home)
        .join("workspace/your_files/PDF-M11-test-evidence/AUTOROTATE-FIX");
    std::fs::create_dir_all(&evidence).expect("create evidence dir");
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence.join("rotation-table-en.png");
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("evidence screenshot saved: {}", path.display());
}

#[test]
fn autorotate_method_labels_and_notice_in_arabic_and_german() {
    // German: translated majority label + notice sentence.
    let (_dir, harness) = harness_with_rows(Language::German);
    harness.get_by_label("osd-retry");
    harness.get_by_label("osd-Mehrheit");
    let notice = harness.state().notice().to_string();
    assert!(
        notice.contains("Seite 4 wurde per Mehrheitsentscheid"),
        "German notice must name the majority page: {notice}"
    );
    assert!(
        notice.contains("Seite 5 blieb unverändert"),
        "German notice must name the skipped page: {notice}"
    );
    // Arabic: translated majority label + notice sentence.
    let (_dir, harness) = harness_with_rows(Language::Arabic);
    harness.get_by_label("osd-retry");
    harness.get_by_label("osd-بالأغلبية");
    let notice = harness.state().notice().to_string();
    assert!(
        notice.contains("الصفحة 4 دُوّرت إلى 270° بأغلبية"),
        "Arabic notice must name the majority page: {notice}"
    );
    assert!(
        notice.contains("الصفحة 5 بقيت دون تغيير"),
        "Arabic notice must name the skipped page: {notice}"
    );
}
