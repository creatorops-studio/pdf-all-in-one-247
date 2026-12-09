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

//! egui_kittest tests for M20 (boss order 9/12/2026 16:21): the
//! Office tools (PDF to Word / Excel / PowerPoint, Word / Excel /
//! PowerPoint to PDF), PDF to PDF/A and HTML to PDF. Each test
//! drives the options panel and the runner end to end: the engine
//! panel shows the installed LibreOffice (or the first-use download
//! when the cached status says Missing), the run writes a real
//! output, and the output is read back (OOXML structure for
//! docx/pptx, extracted text for xlsx, XMP + embedded fonts for
//! PDF/A, text for HTML→PDF). The engine-level proofs (OOXML text
//! content, PDF/A font embedding, HTML page sizes, download
//! verification) live in `crates/pdf-core/tests/office_m20.rs` and
//! `pdfa_m20.rs`.
//!
//! The output renders need PDFIUM_LIB pointing at a libpdfium.so,
//! as in the rest of the suite.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_kittest::{Harness, kittest::Queryable};
use pdf_all_in_one_247::app::PdfApp;
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M20";

fn evidence_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    dir
}

fn harness_800x500() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([800.0, 500.0])
        .with_accessibility_check(false)
        .build_eframe(|cc| {
            cc.egui_ctx
                .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            let _report = pdf_all_in_one_247::i18n::install_spike_fonts(&cc.egui_ctx);
            PdfApp::default()
        })
}

/// A taller harness for the long panels (Office engine + options,
/// PDF/A's eight levels, HTML's source + page options): at 800x500
/// their lower half is clipped, so panel screenshots run at
/// 800x1000 to get the whole panel in one shot.
fn harness_800x1000() -> Harness<'static, PdfApp> {
    Harness::builder()
        .with_size([800.0, 1000.0])
        .with_accessibility_check(false)
        .build_eframe(|cc| {
            cc.egui_ctx
                .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            let _report = pdf_all_in_one_247::i18n::install_spike_fonts(&cc.egui_ctx);
            PdfApp::default()
        })
}

fn step_until(
    harness: &mut Harness<'_, PdfApp>,
    timeout: Duration,
    cond: impl Fn(&PdfApp) -> bool,
) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        harness.step();
        if cond(harness.state()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    cond(harness.state())
}

fn copy_fixture(dir: &TempDir, name: &str) -> PathBuf {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    assert!(src.exists(), "fixture missing: {}", src.display());
    let dest = dir.path().join(name);
    std::fs::copy(&src, &dest).expect("copy fixture");
    dest
}

fn save_shot(harness: &mut Harness<'_, PdfApp>, name: &str) {
    let image = harness.render().expect("kittest render must succeed");
    let path = evidence_dir().join(name);
    image.save(&path).expect("screenshot save must succeed");
    eprintln!("M20 evidence screenshot saved: {}", path.display());
}

/// Scroll the tool page down so the panel / result below the fold
/// at 800x500 is visible (M16/M17 shape).
fn scroll_down(harness: &mut Harness<'_, PdfApp>, steps: usize) {
    for _ in 0..steps {
        harness.event(egui::Event::PointerMoved(egui::pos2(300.0, 250.0)));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -300.0),
            modifiers: egui::Modifiers::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        harness.step();
    }
}

fn wait_for_result(harness: &mut Harness<'_, PdfApp>, tool_id: &str) {
    let done = step_until(harness, Duration::from_secs(90), |app| {
        app.result_for(tool_id).is_some()
    });
    assert!(done, "result panel did not appear within 90 s");
    assert!(!harness.state().job_running());
}

fn open_tool_with_files(
    harness: &mut Harness<'_, PdfApp>,
    dir: &TempDir,
    tool_id: &'static str,
    files: Vec<PathBuf>,
) {
    harness.step();
    {
        let app = harness.state_mut();
        app.use_test_settings(dir.path().join("settings.json"));
        app.use_test_usage(dir.path().join("usage.json"));
        app.set_output_dir_for_test(dir.path().to_path_buf());
        app.open_tool(tool_id);
        app.add_paths(tool_id, files);
    }
    harness.step();
    harness.step();
}

/// Render one output page to a PNG in the evidence dir (needs
/// PDFIUM_LIB, as in the rest of the suite).
fn render_page_png(path: &Path, page_index: u32, name: &str) {
    let bitmap = pdf_core::render::render_page_rgba(path, page_index, 72.0)
        .expect("render output page");
    let image = image::RgbaImage::from_raw(bitmap.width, bitmap.height, bitmap.rgba)
        .expect("bitmap bytes must match width*height*4");
    let out = evidence_dir().join(name);
    image.save(&out).expect("render save must succeed");
    eprintln!("M20 evidence render saved: {}", out.display());
}

/// Extracted text of a PDF output, via the engine's PDF-to-Text.
fn output_text(path: &Path) -> String {
    let dir = path.parent().unwrap().to_path_buf();
    let txt = dir.join("m20-check.txt");
    let mut sink = |_: usize, _: usize| {};
    let cancel = std::sync::atomic::AtomicBool::new(false);
    pdf_core::pdf_to_text(
        path,
        &pdf_core::PageSelection::All,
        &txt,
        &mut sink,
        &cancel,
    )
    .expect("extract output text");
    std::fs::read_to_string(&txt).expect("read extracted text")
}

/// M20 PDF to Word (T-CFP-07): the panel shows the ready engine,
/// the run writes a real .docx (OOXML: word/document.xml present).
#[test]
fn pdf_to_word_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-CFP-07", vec![pdf.clone()]);
    assert!(
        harness.state().options_ready_for_test("T-CFP-07").is_none(),
        "Run must be enabled with the engine installed"
    );
    save_shot(&mut harness, "m20-office-panel.png");
    assert!(harness.state_mut().start_run(), "word run must start");
    wait_for_result(&mut harness, "T-CFP-07");
    let out = dir.path().join("spike-b-base-2page-word.docx");
    assert!(out.exists(), "docx output missing: {}", out.display());
    assert!(
        pdf_core::zip_has_entry(&out, "word/document.xml").expect("read docx zip"),
        "output must be real OOXML, not a misnamed file"
    );
}

/// M20 Office panel, engine missing: the panel shows the
/// first-use download (pinned size + licences + Download button)
/// and the run stays blocked. The cached status is forced to
/// Missing after `open_tool` — no env manipulation, so parallel
/// tests are unaffected; the real refresh path is covered by the
/// job-level test `start_job_office_tool_without_engine_refuses`.
#[test]
fn office_panel_missing_engine_shows_download() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-CFP-07", vec![pdf.clone()]);
    harness
        .state_mut()
        .set_office_status_for_test(pdf_core::OfficeStatus::Missing);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m20-office-download-panel.png");
    let reason = harness
        .state()
        .options_ready_for_test("T-CFP-07")
        .expect("Run must be blocked without the engine");
    assert!(
        reason.contains("Install LibreOffice first"),
        "reason: {reason}"
    );
}

/// M20 PDF to Excel (T-CFP-08): one sheet per page, and the
/// workbook holds the extracted text (stored ZIP entries, so the
/// raw bytes carry it).
#[test]
fn pdf_to_excel_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-CFP-08", vec![pdf.clone()]);
    harness.state_mut().set_excel_layout_for_test(true);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m20-excel-panel.png");
    assert!(harness.state_mut().start_run(), "excel run must start");
    wait_for_result(&mut harness, "T-CFP-08");
    let out = dir.path().join("spike-b-base-2page-excel.xlsx");
    assert!(out.exists(), "xlsx output missing: {}", out.display());
    let raw = std::fs::read(&out).unwrap();
    let text = String::from_utf8_lossy(&raw);
    assert!(
        text.contains("Spike B page four delta"),
        "workbook must hold the extracted text"
    );
    assert!(
        text.contains("Page 1") && text.contains("Page 2"),
        "multi-sheet layout must name both sheets"
    );
}

/// M20 PDF to PowerPoint (T-CFP-16): the run writes a real .pptx
/// (OOXML: presentation + first slide present).
#[test]
fn pdf_to_powerpoint_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-CFP-16", vec![pdf.clone()]);
    assert!(harness.state_mut().start_run(), "ppt run must start");
    wait_for_result(&mut harness, "T-CFP-16");
    let out = dir
        .path()
        .join("spike-b-base-2page-powerpoint.pptx");
    assert!(out.exists(), "pptx output missing: {}", out.display());
    assert!(
        pdf_core::zip_has_entry(&out, "ppt/presentation.xml").expect("read pptx zip"),
        "output must be real OOXML"
    );
    assert!(
        pdf_core::zip_has_entry(&out, "ppt/slides/slide1.xml").expect("read pptx zip"),
        "output must hold a first slide"
    );
}

/// Build a real .docx with the engine itself (txt → docx), the
/// same fixture the job-level test uses.
fn make_docx(dir: &TempDir) -> PathBuf {
    let txt = dir.path().join("note.txt");
    std::fs::write(&txt, "Hello from the M20 kittest").unwrap();
    let binary = pdf_core::resolve_office_binary().expect("libreoffice on the test VM");
    let mut cmd = std::process::Command::new(&binary);
    cmd.args([
        &format!(
            "-env:UserInstallation=file://{}/profile",
            dir.path().display()
        ),
        "--headless",
        "--convert-to",
        "docx",
        "--outdir",
    ]);
    cmd.arg(dir.path());
    cmd.arg(&txt);
    assert!(cmd.output().unwrap().status.success());
    let docx = dir.path().join("note.docx");
    assert!(docx.exists());
    docx
}

/// M20 Word to PDF (T-C2P-01): the run writes a one-page PDF
/// holding the document's text.
#[test]
fn word_to_pdf_run() {
    let dir = TempDir::new().expect("tempdir");
    let docx = make_docx(&dir);
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-C2P-01", vec![docx]);
    assert!(harness.state_mut().start_run(), "word to pdf must start");
    wait_for_result(&mut harness, "T-C2P-01");
    let out = dir.path().join("note-pdf.pdf");
    assert!(out.exists(), "pdf output missing: {}", out.display());
    assert_eq!(pdf_core::open_and_validate(&out).unwrap().page_count, 1);
    assert!(
        output_text(&out).contains("Hello from the M20 kittest"),
        "output must hold the document text"
    );
}

/// M20 PDF to PDF/A (T-CMP-08): the panel lists all eight levels,
/// the run writes a PDF/A-2b whose XMP carries the identifier and
/// whose fonts are all embedded.
#[test]
fn pdfa_run() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-CMP-08", vec![pdf.clone()]);
    harness
        .state_mut()
        .set_pdfa_options_for_test(pdf_core::PdfALevel::A2b, false);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m20-pdfa-panel.png");
    assert!(harness.state_mut().start_run(), "pdfa run must start");
    wait_for_result(&mut harness, "T-CMP-08");
    let out = dir.path().join("spike-b-base-2page-pdfa.pdf");
    assert!(out.exists(), "pdf/a output missing: {}", out.display());
    let note = harness
        .state()
        .result_for("T-CMP-08")
        .expect("result")
        .notes_by_file
        .as_ref()
        .map(|notes| notes.first().map(|(_, n)| n.clone()))
        .flatten()
        .unwrap_or_default();
    assert!(note.contains("PDF/A-2b"), "note: {note}");
    let doc = lopdf::Document::load(&out).expect("load pdf/a output");
    let cat = doc.catalog().expect("catalog");
    let meta = cat.get(b"Metadata").expect("metadata ref");
    let lopdf::Object::Reference(meta_id) = meta else {
        panic!("Metadata must be a reference");
    };
    let lopdf::Object::Stream(stream) = doc.get_object(*meta_id).expect("metadata stream")
    else {
        panic!("Metadata must be a stream");
    };
    let xmp_bytes = stream.decompressed_content().expect("xmp bytes");
    let xmp = String::from_utf8_lossy(&xmp_bytes);
    assert!(
        xmp.contains("<pdfaid:part>2</pdfaid:part>"),
        "xmp must carry the PDF/A-2b identifier"
    );
    assert!(
        pdf_core::unembedded_fonts(&out).unwrap().is_empty(),
        "every font must be embedded"
    );
    render_page_png(&out, 0, "m20-pdfa-output-page1.png");
}

/// M20 HTML to PDF (T-C2P-34), file source: the run writes a PDF
/// holding the page's text.
#[test]
fn html_to_pdf_file_run() {
    let dir = TempDir::new().expect("tempdir");
    let html = dir.path().join("page.html");
    std::fs::write(
        &html,
        "<html><body><h1>M20 HTML test</h1><p>Hello, PDF.</p></body></html>",
    )
    .unwrap();
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-C2P-34", vec![html]);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m20-html-panel.png");
    assert!(harness.state_mut().start_run(), "html run must start");
    wait_for_result(&mut harness, "T-C2P-34");
    let out = dir.path().join("page-html.pdf");
    assert!(out.exists(), "pdf output missing: {}", out.display());
    assert!(
        output_text(&out).contains("M20 HTML test"),
        "output must hold the page text"
    );
    render_page_png(&out, 0, "m20-html-output-page1.png");
}

/// M20 HTML to PDF, paste source: pasted HTML becomes the input
/// (synced by `show_tool_page`) and the run writes a PDF.
#[test]
fn html_to_pdf_paste_run() {
    let dir = TempDir::new().expect("tempdir");
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-C2P-34", vec![]);
    harness.state_mut().set_html_source_for_test(
        "paste",
        "<html><body><h1>Pasted M20</h1></body></html>",
    );
    harness.step();
    harness.step();
    assert_eq!(
        harness.state().files_for("T-C2P-34").len(),
        1,
        "pasted HTML must become the tool input"
    );
    assert!(harness.state_mut().start_run(), "paste run must start");
    wait_for_result(&mut harness, "T-C2P-34");
    let out = dir.path().join("pasted-html.pdf");
    assert!(out.exists(), "pdf output missing: {}", out.display());
    assert!(
        output_text(&out).contains("Pasted M20"),
        "output must hold the pasted text"
    );
}

/// M20 chaining: after Word to PDF the result panel suggests
/// Compress, and clicking it carries the PDF to the Compress page.
#[test]
fn chaining_office_to_pdf_suggests_compress() {
    let dir = TempDir::new().expect("tempdir");
    let docx = make_docx(&dir);
    let mut harness = harness_800x500();
    open_tool_with_files(&mut harness, &dir, "T-C2P-01", vec![docx]);
    assert!(harness.state_mut().start_run(), "word to pdf must start");
    wait_for_result(&mut harness, "T-C2P-01");
    let out = dir.path().join("note-pdf.pdf");
    assert!(out.exists(), "pdf output missing");
    scroll_down(&mut harness, 3);
    save_shot(&mut harness, "m20-chaining-result.png");
    let button = harness
        .query_by_label("Compress PDF")
        .expect("Compress continue button must be visible");
    button.click();
    harness.step();
    harness.step();
    harness.step();
    let files = harness.state().files_for("T-CMP-01");
    assert_eq!(files.len(), 1, "Compress must list exactly the carried file");
    assert_eq!(files[0].path, out, "carried file must be the PDF output");
}
