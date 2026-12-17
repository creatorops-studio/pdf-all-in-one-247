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

//! M11f integration tests: the job runner, the registry palette and
//! the dialog labels actually render in the requested language —
//! end to end through the public API, not just the string tables.
//!
//! The English entry points (`start_job`, `search_tools_grouped`,
//! `empty_query_groups`, `pick_pdf_files_async`) keep their exact
//! pre-M11f wording; the `_in` variants render the same run in
//! Arabic / German. Needs PDFIUM_LIB pointing at a libpdfium.so for
//! the page-count paths (same as the other app tests).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pdf_all_in_one_247::i18n::{self, Language};
use pdf_all_in_one_247::job::{self, JobMsg, JobRequest};
use pdf_all_in_one_247::registry;

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-i18n-m11f-{}-{}-{}",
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

fn run_to_end(handle: job::JobHandle) -> JobMsg {
    use std::sync::mpsc::RecvTimeoutError;
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            panic!("job did not finish within 60s");
        }
        match handle.rx.recv_timeout(left) {
            Ok(JobMsg::Progress(_)) => continue,
            Ok(msg) => return msg,
            Err(RecvTimeoutError::Timeout) => panic!("job did not finish within 60s"),
            Err(RecvTimeoutError::Disconnected) => panic!("job channel closed early"),
        }
    }
}

fn base_request(tool_id: &'static str, inputs: Vec<PathBuf>, dir: &Path) -> JobRequest {
    JobRequest {
        tool_id,
        inputs,
        output_dir: dir.to_path_buf(),
        output_name: job::default_output_name(tool_id, Path::new("/tmp/in.pdf")),
        blank_separator: false,
        merge_ranges: Vec::new(),
        merge_rotations: Vec::new(),
        split_mode: None,
        split_compress: false,
        rotate: None,
        organize: None,
        pdf_to_images: None,
        pdf_to_text_selection: None,
        compress: None,
        compress_target: None,
        images_to_pdf: None,
        protect: None,
        unlock_password: None,
        ocr: None,
        watermark: None,
        page_numbers: None,
        delete_selection: None,
        extract: None,
        crop: None,
        header_footer: None,
        pdf_ocr_for_office: false,
        excel_layout: None,
        pdfa: None,
        html_options: None,
        redact: None,
        compare: None,
        edit: None,
        sign: None,
        sign_invite: None,
        svg: None,
        digital_sign: None,
        blank_page: None,
        alternate_mix: None,
    }
}

/// M11f: a guard failure comes back in the job's language, not
/// English — Arabic here, German below.
#[test]
fn start_job_in_arabic_split_guard_is_arabic() {
    let dir = unique_temp_dir("split-ar");
    let input = dir.join("in.pdf");
    std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
    // Two inputs for Split: the "exactly one" guard fires.
    let second = dir.join("in2.pdf");
    std::fs::copy(fixture("spike-b-base-3page.pdf"), &second).unwrap();
    let req = base_request("T-ORG-02", vec![input, second], &dir);
    match run_to_end(job::start_job_in(req, Language::Arabic)) {
        JobMsg::Failed { message } => {
            assert_eq!(
                message,
                "التقسيم يحتاج إلى ملف إدخال واحد بالضبط.",
                "message: {message}"
            );
        }
        other => panic!("split with two inputs must fail, got {other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn start_job_in_german_protect_guard_is_german() {
    let dir = unique_temp_dir("protect-de");
    let input = dir.join("in.pdf");
    std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
    let req = base_request("T-SEC-01", vec![input], &dir);
    match run_to_end(job::start_job_in(req, Language::German)) {
        JobMsg::Failed { message } => {
            assert_eq!(
                message,
                "Geben Sie ein Passwort ein, um diese Datei zu schützen.",
                "message: {message}"
            );
        }
        other => panic!("protect without a password must fail, got {other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// M11f: the English entry point is unchanged — the same guard in
/// English, byte for byte as before M11f.
#[test]
fn start_job_english_guard_unchanged() {
    let dir = unique_temp_dir("split-en");
    let input = dir.join("in.pdf");
    std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
    let second = dir.join("in2.pdf");
    std::fs::copy(fixture("spike-b-base-3page.pdf"), &second).unwrap();
    let req = base_request("T-ORG-02", vec![input, second], &dir);
    match run_to_end(job::start_job(req)) {
        JobMsg::Failed { message } => {
            assert_eq!(message, "Split needs exactly one input file.");
        }
        other => panic!("split with two inputs must fail, got {other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// M11f: a successful run's result note is translated too — the
/// Compress size report in Arabic (the note itself is not rendered
/// by the UI yet; see the M11f coverage report for that gap).
#[test]
fn start_job_in_arabic_compress_note_is_arabic() {
    let dir = unique_temp_dir("compress-ar");
    let input = dir.join("report.pdf");
    std::fs::copy(fixture("spike-b-base-3page.pdf"), &input).unwrap();
    let input_size = std::fs::metadata(&input).unwrap().len();
    let req = base_request("T-CMP-01", vec![input], &dir);
    match run_to_end(job::start_job_in(req, Language::Arabic)) {
        JobMsg::Done { outputs } => {
            assert_eq!(outputs.len(), 1);
            let note = outputs[0].note.as_ref().expect("compress note");
            assert!(
                note.starts_with("تم الضغط من "),
                "note must be the Arabic size report, got: {note}"
            );
            assert!(note.contains("بايت"), "note: {note}");
            assert!(note.contains(&input_size.to_string()), "note: {note}");
            assert!(
                note.contains(&outputs[0].size.to_string()),
                "note: {note}"
            );
        }
        other => panic!("compress job should succeed, got {other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// M11f: the per-file Images-to-PDF note names the corrupt file in
/// the job's language (German here).
#[test]
fn start_job_in_german_images_note_is_german() {
    let dir = unique_temp_dir("images-de");
    let a = dir.join("a.jpg");
    image::DynamicImage::ImageRgb8(image::ImageBuffer::from_pixel(
        100,
        100,
        image::Rgb([200u8, 0, 0]),
    ))
    .save_with_format(&a, image::ImageFormat::Jpeg)
    .unwrap();
    let corrupt = dir.join("bad.jpg");
    std::fs::write(&corrupt, b"not an image").unwrap();
    let req = base_request("T-C2P-11", vec![a, corrupt], &dir);
    match run_to_end(job::start_job_in(req, Language::German)) {
        JobMsg::Done { outputs } => {
            assert_eq!(outputs.len(), 1);
            let note = outputs[0].note.as_ref().expect("corrupt file must be noted");
            assert!(note.contains("bad.jpg"), "note: {note}");
            assert!(
                note.contains("konnte nicht umgewandelt werden"),
                "note must be the German sentence, got: {note}"
            );
        }
        other => panic!("images job should succeed, got {other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// M11f: `map_error_in` formats the per-kind messages in the
/// requested language; `map_error` stays English.
#[test]
fn map_error_in_localises_per_kind() {
    let pdf = PathBuf::from("/tmp/broken.pdf");
    assert_eq!(
        job::map_error_in(&pdf_core::Error::NotPdf { path: pdf.clone() }, Language::Arabic),
        "\"broken.pdf\" ليس ملف PDF."
    );
    assert_eq!(
        job::map_error_in(
            &pdf_core::Error::WrongPassword { path: pdf.clone() },
            Language::German
        ),
        "Das Passwort für \"broken.pdf\" ist falsch."
    );
    assert_eq!(
        job::map_error_in(
            &pdf_core::Error::EncryptedNoPassword { path: pdf.clone() },
            Language::Arabic
        ),
        "\"broken.pdf\" محمي بكلمة مرور. أضف كلمة المرور للمتابعة."
    );
    assert_eq!(
        job::map_error(&pdf_core::Error::NotPdf { path: pdf }),
        "\"broken.pdf\" is not a PDF file."
    );
}

/// M11f: the registry renders localised names, categories and
/// palette headings through the public API — and the English
/// variants are byte-identical to the pre-M11f functions.
#[test]
fn registry_localised_views_end_to_end() {
    let merge = registry::tool_by_id("T-ORG-01").unwrap();
    assert_eq!(registry::localized_name(Language::Arabic, merge), "دمج PDF");
    assert_eq!(
        registry::localized_name(Language::German, merge),
        "PDF-Dateien zusammenführen"
    );
    assert_eq!(
        registry::localized_run_label(Language::Arabic, merge),
        "دمج ملفات PDF"
    );
    assert_eq!(registry::localized_name(Language::English, merge), "Merge PDF");
    assert_eq!(
        registry::localized_category(Language::Arabic, "Secure & Share"),
        "الأمان والمشاركة"
    );
    assert_eq!(
        registry::localized_category(Language::German, "Secure & Share"),
        "Schützen und teilen"
    );
    // Palette headings: Arabic format groups + English parity.
    let en = registry::search_tools_grouped("pdf", 8, &[], &[]);
    let ar = registry::search_tools_grouped_in("pdf", 8, &[], &[], Language::Arabic);
    assert_eq!(en.len(), ar.len());
    assert_eq!(ar[0].heading, "إلى PDF");
    assert_eq!(ar[1].heading, "من PDF");
    assert_eq!(en[0].heading, "to PDF");
    assert_eq!(en[1].heading, "from PDF");
    // Empty-query groups: same tools, translated headings.
    let ar_empty =
        registry::empty_query_groups_in(&["T-ORG-01"], &["T-CMP-01"], Language::Arabic);
    assert_eq!(ar_empty[0].0, "المفضلة");
    assert_eq!(ar_empty[2].0, "الأكثر استخداماً");
    // i18n accessors used by the UI directly.
    assert_eq!(
        i18n::tool_display(Language::German, "T-CFP-06"),
        Some((
            "PDF in SVG umwandeln",
            "Speichern Sie jede Seite einer PDF-Datei als skalierbare Vektorgrafik."
        ))
    );
    assert_eq!(i18n::run_label(Language::Arabic, "T-OCR-01"), Some("تشغيل التعرف الضوئي"));
    assert_eq!(
        i18n::dialog_filter_labels(Language::German),
        ("PDF-Dateien", "Alle Dateien")
    );
    assert_eq!(
        i18n::dialog_filter_labels(Language::Arabic),
        ("ملفات PDF", "كل الملفات")
    );
}
