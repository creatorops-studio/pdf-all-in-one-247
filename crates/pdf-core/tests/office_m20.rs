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

//! Office engine tests (M20, boss order 9/12/2026 16:21).
//!
//! The real-conversion tests need a LibreOffice on PATH (the VM's
//! apt install, `soffice`) and — for the text round-trips — PDFium
//! (`PDFIUM_LIB` set to an absolute path, as in the rest of the
//! suite). When an engine is missing the test prints SKIP and
//! passes, so a machine without LibreOffice still runs the suite;
//! the pure tests (pins, parsing, ZIP writer, download over
//! `file://`) always run.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use pdf_core::{
    ExcelLayout, HtmlMargin, HtmlOrientation, HtmlPageSize, HtmlToPdfOptions, OFFICE_ENV_OVERRIDE,
    PINNED_LIBREOFFICE_VERSION, PINNED_LIBREOFFICE_WINDOWS_SHA256,
    PINNED_LIBREOFFICE_WINDOWS_SIZE_BYTES, PINNED_LIBREOFFICE_WINDOWS_URL, build_xlsx,
    download_file, html_to_pdf, inject_page_css, office_status, office_to_pdf, office_version,
    parse_office_version, parse_stable_versions, pdf_to_excel, pdf_to_powerpoint, pdf_to_word,
    resolve_office_binary, sha256_hex, write_zip_stored, zip_entries, zip_has_entry,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn fixture(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(path.exists(), "fixture missing: {}", path.display());
    path
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "pdf-all-in-one-247-office-{}-{}-{}",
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

fn office_available() -> bool {
    resolve_office_binary().is_some()
}

fn pdfium_available() -> bool {
    std::env::var("PDFIUM_LIB")
        .map(|v| Path::new(&v).is_absolute() && Path::new(&v).exists())
        .unwrap_or(false)
}

fn cancel() -> AtomicBool {
    AtomicBool::new(false)
}

fn no_progress(_: usize, _: usize) {}

#[test]
fn pin_constants_are_sane() {
    assert_eq!(PINNED_LIBREOFFICE_VERSION, "25.8.7");
    assert!(
        PINNED_LIBREOFFICE_WINDOWS_URL.contains("25.8.7"),
        "URL must name the pinned version: {PINNED_LIBREOFFICE_WINDOWS_URL}"
    );
    assert!(
        PINNED_LIBREOFFICE_WINDOWS_URL.ends_with("LibreOffice_25.8.7_Win_x86-64.msi"),
        "URL must be the x86-64 MSI"
    );
    assert_eq!(PINNED_LIBREOFFICE_WINDOWS_SIZE_BYTES, 366_170_112);
    assert!(PINNED_LIBREOFFICE_WINDOWS_SIZE_BYTES > 300_000_000);
    assert_eq!(PINNED_LIBREOFFICE_WINDOWS_SHA256.len(), 64);
    assert!(
        PINNED_LIBREOFFICE_WINDOWS_SHA256
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "SHA-256 must be 64 lowercase hex chars"
    );
}

#[test]
fn parse_office_version_samples() {
    assert_eq!(
        parse_office_version("LibreOffice 24.2.7.2 420(Build:2)"),
        Some("24.2.7.2".to_string())
    );
    assert_eq!(
        parse_office_version("LibreOffice 25.8.7.1"),
        Some("25.8.7.1".to_string())
    );
    assert_eq!(parse_office_version(""), None);
    assert_eq!(parse_office_version("Something else 1.2.3"), None);
}

#[test]
fn parse_stable_versions_samples() {
    let listing = r#"<html><body>
<a href="/libreoffice/">..</a>
<a href="25.8.7/">25.8.7/</a>
<a href="26.2.7/">26.2.7/</a>
<a href="26.8.2/">26.8.2/</a>
<a href="26.8.3/">26.8.3/</a>
<a href="mirrorbrain.css">css</a>
</body></html>"#;
    assert_eq!(
        parse_stable_versions(listing),
        vec![
            "26.8.3".to_string(),
            "26.8.2".to_string(),
            "26.2.7".to_string(),
            "25.8.7".to_string()
        ]
    );
}

#[test]
fn parse_stable_versions_newest_first() {
    let listing = "<a href=\"25.8.7/\">x</a><a href=\"26.8.3/\">x</a><a href=\"26.2.7/\">x</a><a href=\"26.8.2/\">x</a>";
    assert_eq!(
        parse_stable_versions(listing),
        vec![
            "26.8.3".to_string(),
            "26.8.2".to_string(),
            "26.2.7".to_string(),
            "25.8.7".to_string()
        ]
    );
    assert!(parse_stable_versions("<html>no versions here</html>").is_empty());
}

#[test]
fn sha256_hex_known_vector() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn zip_writer_stores_entries_readable_without_inflate() {
    let bytes = write_zip_stored(&[
        ("a.txt", b"hello" as &[u8]),
        ("dir/b.txt", b"world!" as &[u8]),
    ]);
    assert_eq!(zip_entries(&bytes), vec!["a.txt", "dir/b.txt"]);
    // Stored entries: the payloads are visible verbatim.
    assert!(bytes.windows(5).any(|w| w == b"hello"));
    assert!(bytes.windows(6).any(|w| w == b"world!"));
    // CRC-32 of "123456789" is the standard check value 0xCBF43926.
    let check = write_zip_stored(&[("c.txt", b"123456789" as &[u8])]);
    let crc = u32::from_le_bytes([check[14], check[15], check[16], check[17]]);
    assert_eq!(crc, 0xCBF4_3926);
}

#[test]
fn build_xlsx_one_sheet_contains_text() {
    let pages = vec![
        vec!["Hello world".to_string(), "Second line".to_string()],
        vec!["Page two text".to_string()],
    ];
    let bytes = build_xlsx(&pages, ExcelLayout::OneSheet);
    let names = zip_entries(&bytes);
    assert!(names.contains(&"xl/sharedStrings.xml".to_string()));
    assert!(names.contains(&"xl/workbook.xml".to_string()));
    assert!(names.contains(&"xl/worksheets/sheet1.xml".to_string()));
    assert_eq!(names.iter().filter(|n| n.starts_with("xl/worksheets/")).count(), 1);
    // Stored entries: the text is readable in the raw bytes.
    assert!(bytes.windows(11).any(|w| w == b"Hello world"));
    assert!(bytes.windows(13).any(|w| w == b"Page two text"));
    assert!(bytes.windows(6).any(|w| w == b"Page 1"));
    assert!(bytes.windows(6).any(|w| w == b"Page 2"));
}

#[test]
fn build_xlsx_multiple_sheets_has_one_sheet_per_page() {
    let pages = vec![
        vec!["First".to_string()],
        vec!["Second".to_string()],
        vec!["Third".to_string()],
    ];
    let bytes = build_xlsx(&pages, ExcelLayout::MultipleSheets);
    assert_eq!(
        bytes
            .windows(6)
            .filter(|w| *w == b"Page 1" || *w == b"Page 2" || *w == b"Page 3")
            .count(),
        3
    );
    assert_eq!(
        zip_entries(&bytes)
            .iter()
            .filter(|n| n.starts_with("xl/worksheets/"))
            .count(),
        3
    );
}

#[test]
fn env_override_wins_and_missing_override_means_missing() {
    let _guard = ENV_LOCK.lock().unwrap();
    let old = std::env::var_os(OFFICE_ENV_OVERRIDE);
    unsafe { std::env::set_var(OFFICE_ENV_OVERRIDE, "/bin/true") };
    assert_eq!(
        resolve_office_binary(),
        Some(PathBuf::from("/bin/true")),
        "a set override to an existing file must win"
    );
    unsafe { std::env::set_var(OFFICE_ENV_OVERRIDE, "/nonexistent/soffice-xyz") };
    assert_eq!(
        resolve_office_binary(),
        None,
        "an override pointing at nothing must resolve to Missing, not fall through to PATH"
    );
    match old {
        Some(v) => unsafe { std::env::set_var(OFFICE_ENV_OVERRIDE, v) },
        None => unsafe { std::env::remove_var(OFFICE_ENV_OVERRIDE) },
    }
}

#[test]
fn office_version_reports_installed_engine() {
    if !office_available() {
        println!("SKIPPED: no LibreOffice on PATH");
        return;
    }
    let status = office_status();
    match status {
        pdf_core::OfficeStatus::Ready { version, .. } => {
            assert!(
                version.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false),
                "version must start with a digit: {version}"
            );
            let binary = resolve_office_binary().unwrap();
            assert_eq!(office_version(&binary).unwrap(), version);
        }
        pdf_core::OfficeStatus::Missing => panic!("binary resolved but status is Missing"),
    }
}

#[test]
fn office_missing_binary_fails_clearly() {
    let bogus = PathBuf::from("/nonexistent/soffice-xyz");
    let dir = unique_temp_dir("missing");
    let out = dir.join("out.pdf");
    let err = office_to_pdf(&bogus, &fixture("spike-b-base-2page.pdf"), &out, &cancel())
        .expect_err("a bogus binary must fail, not panic");
    assert!(!out.exists(), "no output on engine failure");
    let _ = err;
}

#[test]
fn download_file_via_file_url_verifies_hash_and_reports_progress() {
    let dir = unique_temp_dir("dl-ok");
    let src = dir.join("source.bin");
    let content = b"libreoffice-download-test-payload-0123456789";
    std::fs::write(&src, content).expect("write source");
    let url = format!("file://{}", src.display());
    let dest = dir.join("downloaded.bin");
    let mut seen: Vec<(u64, Option<u64>)> = Vec::new();
    let size = download_file(
        &url,
        &dest,
        Some(&sha256_hex(content)),
        Some(content.len() as u64),
        &mut |d, t| seen.push((d, t)),
        &cancel(),
    )
    .expect("file:// download must succeed");
    assert_eq!(size, content.len() as u64);
    assert_eq!(std::fs::read(&dest).unwrap(), content);
    assert!(!seen.is_empty(), "progress must fire at least once");
    assert!(
        seen.iter().any(|(d, _)| *d > 0),
        "progress must report bytes"
    );
}

#[test]
fn download_file_wrong_hash_discards_partial_file() {
    let dir = unique_temp_dir("dl-hash");
    let src = dir.join("source.bin");
    std::fs::write(&src, b"payload").expect("write source");
    let url = format!("file://{}", src.display());
    let dest = dir.join("downloaded.bin");
    let err = download_file(
        &url,
        &dest,
        Some("0000000000000000000000000000000000000000000000000000000000000000"),
        Some(7),
        &mut |_, _| {},
        &cancel(),
    )
    .expect_err("a hash mismatch must fail");
    assert!(!dest.exists(), "a failed download must not leave a file");
    assert!(
        err.to_string().contains("checksum"),
        "the error must say checksum: {err}"
    );
}

#[test]
fn download_file_unreachable_host_fails_plainly() {
    let dir = unique_temp_dir("dl-net");
    let dest = dir.join("downloaded.bin");
    let err = download_file(
        "http://127.0.0.1:9/no-such-file.msi",
        &dest,
        None,
        None,
        &mut |_, _| {},
        &cancel(),
    )
    .expect_err("an unreachable host must fail");
    assert!(!dest.exists());
    let _ = err;
}

fn round_trip_text(pdf: &Path) -> String {
    let dir = unique_temp_dir("rt-text");
    let out = dir.join("text.txt");
    pdf_core::pdf_to_text(pdf, &pdf_core::PageSelection::All, &out, &mut no_progress, &cancel())
        .expect("extract round-trip text");
    std::fs::read_to_string(&out).expect("read text")
}

#[test]
fn pdf_to_word_produces_real_docx_with_text() {
    if !office_available() {
        println!("SKIPPED: no LibreOffice on PATH");
        return;
    }
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let binary = resolve_office_binary().unwrap();
    let dir = unique_temp_dir("docx");
    let out = dir.join("report.docx");
    pdf_to_word(
        &binary,
        &fixture("spike-b-base-2page.pdf"),
        &out,
        false,
        &mut no_progress,
        &cancel(),
    )
    .expect("PDF to Word must succeed");
    assert!(out.is_file());
    assert!(
        zip_has_entry(&out, "word/document.xml").unwrap(),
        "output must be a real OOXML docx, not a misnamed ODF file"
    );
    // Round trip: Word must open it (LibreOffice converts it back
    // to PDF) and the text must survive.
    let back = dir.join("back.pdf");
    office_to_pdf(&binary, &out, &back, &cancel()).expect("docx back to PDF");
    let text = round_trip_text(&back);
    assert!(
        text.contains("Spike B page four delta"),
        "round-tripped text missing: {text}"
    );
}

#[test]
fn pdf_to_powerpoint_produces_real_pptx_with_text() {
    if !office_available() {
        println!("SKIPPED: no LibreOffice on PATH");
        return;
    }
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let binary = resolve_office_binary().unwrap();
    let dir = unique_temp_dir("pptx");
    let out = dir.join("deck.pptx");
    pdf_to_powerpoint(
        &binary,
        &fixture("spike-b-base-2page.pdf"),
        &out,
        false,
        &mut no_progress,
        &cancel(),
    )
    .expect("PDF to PowerPoint must succeed");
    assert!(out.is_file());
    assert!(
        zip_has_entry(&out, "ppt/presentation.xml").unwrap(),
        "output must be a real OOXML pptx"
    );
    let back = dir.join("back.pdf");
    office_to_pdf(&binary, &out, &back, &cancel()).expect("pptx back to PDF");
    let text = round_trip_text(&back);
    assert!(
        text.contains("Spike B page four delta"),
        "round-tripped text missing: {text}"
    );
}

#[test]
fn pdf_to_excel_produces_real_xlsx_with_text() {
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let dir = unique_temp_dir("xlsx");
    let out = dir.join("table.xlsx");
    pdf_to_excel(
        &fixture("spike-b-base-2page.pdf"),
        &out,
        ExcelLayout::OneSheet,
        false,
        &mut no_progress,
        &cancel(),
    )
    .expect("PDF to Excel must succeed");
    assert!(out.is_file());
    assert!(zip_has_entry(&out, "xl/sharedStrings.xml").unwrap());
    let raw = std::fs::read(&out).unwrap();
    assert!(
        raw.windows(23).any(|w| w == b"Spike B page four delta"),
        "the extracted text must be in the workbook"
    );
    // Excel must open it: LibreOffice converts it back to PDF.
    if !office_available() {
        println!("SKIPPED round-trip: no LibreOffice on PATH");
        return;
    }
    let binary = resolve_office_binary().unwrap();
    let back = dir.join("back.pdf");
    office_to_pdf(&binary, &out, &back, &cancel()).expect("xlsx back to PDF");
    let text = round_trip_text(&back);
    assert!(
        text.contains("Spike B page four delta"),
        "round-tripped text missing: {text}"
    );
}

#[test]
fn pdf_to_excel_multiple_sheets_layout() {
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let dir = unique_temp_dir("xlsx-multi");
    let out = dir.join("table.xlsx");
    pdf_to_excel(
        &fixture("spike-b-base-2page.pdf"),
        &out,
        ExcelLayout::MultipleSheets,
        false,
        &mut no_progress,
        &cancel(),
    )
    .expect("PDF to Excel (multiple sheets) must succeed");
    let raw = std::fs::read(&out).unwrap();
    let names = zip_entries(&raw);
    assert_eq!(
        names.iter().filter(|n| n.starts_with("xl/worksheets/")).count(),
        2,
        "one sheet per page"
    );
}

#[test]
fn office_to_pdf_from_docx_and_xlsx() {
    if !office_available() {
        println!("SKIPPED: no LibreOffice on PATH");
        return;
    }
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let binary = resolve_office_binary().unwrap();
    let dir = unique_temp_dir("office2pdf");
    // Word: plain text -> docx (LibreOffice) -> PDF.
    let txt = dir.join("hello.txt");
    std::fs::write(&txt, "Hello Word\nSecond line").expect("write txt");
    let docx = dir.join("hello.docx");
    let work = dir.join("w1");
    std::fs::create_dir_all(&work).unwrap();
    let mut cmd = std::process::Command::new(&binary);
    cmd.args([
        &format!("-env:UserInstallation=file://{}/profile", dir.display()),
        "--headless",
        "--convert-to",
        "docx",
        "--outdir",
    ]);
    cmd.arg(&work);
    cmd.arg(&txt);
    let status = cmd.output().expect("run soffice").status;
    assert!(status.success(), "txt to docx fixture must convert");
    let made = work.join("hello.docx");
    assert!(made.is_file());
    std::fs::rename(&made, &docx).unwrap();
    let pdf = dir.join("hello.pdf");
    let outcome = office_to_pdf(&binary, &docx, &pdf, &cancel()).expect("docx to PDF");
    assert_eq!(outcome.page_count, Some(1));
    let text = round_trip_text(&pdf);
    assert!(text.contains("Hello Word"), "docx text missing: {text}");
    // Excel: csv -> xlsx (LibreOffice) -> PDF.
    let csv = dir.join("t.csv");
    std::fs::write(&csv, "a,b,c\n1,2,3\n").expect("write csv");
    let work2 = dir.join("w2");
    std::fs::create_dir_all(&work2).unwrap();
    let mut cmd2 = std::process::Command::new(&binary);
    cmd2.args([
        &format!("-env:UserInstallation=file://{}/profile2", dir.display()),
        "--headless",
        "--convert-to",
        "xlsx",
        "--outdir",
    ]);
    cmd2.arg(&work2);
    cmd2.arg(&csv);
    assert!(cmd2.output().expect("run soffice").status.success());
    let xlsx = dir.join("t.xlsx");
    std::fs::rename(work2.join("t.xlsx"), &xlsx).unwrap();
    let pdf2 = dir.join("t.pdf");
    office_to_pdf(&binary, &xlsx, &pdf2, &cancel()).expect("xlsx to PDF");
    let text2 = round_trip_text(&pdf2);
    assert!(text2.contains('1'), "xlsx cell missing: {text2}");
}

#[test]
fn inject_page_css_variants() {
    let html = "<html><head><title>t</title></head><body>Hi</body></html>";
    let css = inject_page_css(
        html,
        HtmlToPdfOptions {
            page_size: HtmlPageSize::A5,
            orientation: HtmlOrientation::Portrait,
            margin: HtmlMargin::Big,
            single_long_page: false,
        },
        210.0,
    );
    assert!(css.contains("@page { size: 148mm 210mm; margin: 25mm; }"));
    assert!(css.contains("<title>t</title>"));
    // Landscape swaps width/height.
    let css_land = inject_page_css(
        html,
        HtmlToPdfOptions {
            page_size: HtmlPageSize::A4,
            orientation: HtmlOrientation::Landscape,
            margin: HtmlMargin::Small,
            single_long_page: false,
        },
        210.0,
    );
    assert!(css_land.contains("size: 297mm 210mm; margin: 10mm;"));
    // No <head>: the rule goes at the top.
    let bare = inject_page_css(
        "<p>Hi</p>",
        HtmlToPdfOptions::default(),
        297.0,
    );
    assert!(bare.starts_with("<style>@page"));
}

#[test]
fn html_to_pdf_respects_size_margin_and_long_page() {
    if !office_available() {
        println!("SKIPPED: no LibreOffice on PATH");
        return;
    }
    if !pdfium_available() {
        println!("SKIPPED: PDFIUM_LIB not set");
        return;
    }
    let binary = resolve_office_binary().unwrap();
    let dir = unique_temp_dir("html");
    let html = dir.join("page.html");
    let mut body = String::from(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body><h1>HTML to PDF test</h1>",
    );
    for i in 0..80 {
        body.push_str(&format!("<p>Paragraph {i} alpha bravo charlie delta echo foxtrot.</p>"));
    }
    body.push_str("</body></html>");
    std::fs::write(&html, &body).expect("write html");
    // Paged A5 portrait, 25 mm margins.
    let paged = dir.join("paged.pdf");
    let outcome = html_to_pdf(
        &binary,
        &html,
        &paged,
        HtmlToPdfOptions {
            page_size: HtmlPageSize::A5,
            orientation: HtmlOrientation::Portrait,
            margin: HtmlMargin::Big,
            single_long_page: false,
        },
        &cancel(),
    )
    .expect("HTML to PDF must succeed");
    let pages = outcome.page_count.expect("page count");
    assert!(pages >= 2, "the sample must paginate, got {pages} pages");
    let info = pdf_core::open_and_validate(&paged).unwrap();
    assert_eq!(info.page_count, pages);
    let (w, h) = pdf_core::page_size_pt(&paged, 1).unwrap();
    assert!(
        (w - 419.5).abs() < 1.0 && (h - 595.3).abs() < 1.0,
        "A5 must be 419.5x595.3 pt, got {w:.1}x{h:.1}"
    );
    let text = round_trip_text(&paged);
    assert!(text.contains("HTML to PDF test"), "heading missing: {text}");
    assert!(text.contains("Paragraph 79"), "last paragraph missing");
    // Single long page: the same content becomes one tall page.
    let long = dir.join("long.pdf");
    let outcome2 = html_to_pdf(
        &binary,
        &html,
        &long,
        HtmlToPdfOptions {
            page_size: HtmlPageSize::A5,
            orientation: HtmlOrientation::Portrait,
            margin: HtmlMargin::Big,
            single_long_page: true,
        },
        &cancel(),
    )
    .expect("HTML to PDF (long page) must succeed");
    assert_eq!(outcome2.page_count, Some(1), "long page must be one page");
    let (_, h2) = pdf_core::page_size_pt(&long, 1).unwrap();
    assert!(
        h2 > 595.3 * 2.0,
        "long page must be taller than two A5 pages, got {h2:.1} pt"
    );
}
