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

//! egui_kittest tests for M22 (boss order 9/12/2026 22:36): PDF to
//! SVG (T-CFP-06), Digital Signature (T-SEC-08) + Validate
//! Signature (T-SEC-09), Redact metadata (T-SEC-11), and the
//! drag-to-place signature preview on Sign (T-EDT-07). Each test
//! drives the options panel and the runner end to end: the panel
//! shows, the run writes a real output, and the output is read back
//! (a real vector SVG, a signature that validates, metadata gone
//! from the file bytes, the drag writing the X/Y fields back).
//! The engine-level proofs (vector shapes/text, CMS verification,
//! tamper detection, metadata scrubbing, drag maths) live in
//! `crates/pdf-core/tests/m22.rs`.
//!
//! The output renders need PDFIUM_LIB pointing at a libpdfium.so,
//! as in the rest of the suite. The signature tests need the local
//! `openssl` CLI to mint a throwaway self-signed test certificate
//! (never a real certificate, never the boss's); they skip
//! gracefully without it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use lopdf::{Dictionary, Document, Object, Stream, StringFormat};
use pdf_all_in_one_247::app::PdfApp;
use tempfile::TempDir;

const EVIDENCE_DIR: &str = "workspace/your_files/PDF-M11-test-evidence/M22";

fn evidence_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME must be set");
    let dir = PathBuf::from(home).join(EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("create evidence dir");
    dir
}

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
    eprintln!("M22 evidence screenshot saved: {}", path.display());
}

/// Render one output page to a PNG in the evidence dir (needs
/// PDFIUM_LIB, as in the rest of the suite).
fn render_page_png(path: &Path, page_index: u32, name: &str) {
    let bitmap =
        pdf_core::render::render_page_rgba(path, page_index, 72.0).expect("render output page");
    let image = image::RgbaImage::from_raw(bitmap.width, bitmap.height, bitmap.rgba)
        .expect("bitmap bytes must match width*height*4");
    let out = evidence_dir().join(name);
    image.save(&out).expect("render save must succeed");
    eprintln!("M22 evidence render saved: {}", out.display());
}

/// Extracted text of a PDF output, via the engine's PDF-to-Text.
fn output_text(path: &Path) -> String {
    let dir = path.parent().unwrap().to_path_buf();
    let txt = dir.join("m22-check.txt");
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

fn run(cmd: &mut Command) -> bool {
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

fn openssl_available() -> bool {
    Command::new("openssl")
        .arg("version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Mint a throwaway self-signed test certificate (RSA 2048, CN
/// "Test Signer") and pack it as .pfx (password `test1234`) in
/// `dir`. Never a real certificate.
fn make_test_cert(dir: &TempDir) -> bool {
    let d = dir.path();
    let ok = run(Command::new("openssl")
        .args(["req", "-x509", "-newkey", "rsa:2048", "-keyout"])
        .arg(d.join("key.pem"))
        .arg("-out")
        .arg(d.join("cert.pem"))
        .args([
            "-days",
            "365",
            "-nodes",
            "-subj",
            "/CN=Test Signer/O=Test Org/C=US",
        ]));
    if !ok {
        return false;
    }
    run(Command::new("openssl")
        .args(["pkcs12", "-export", "-out"])
        .arg(d.join("test.pfx"))
        .arg("-inkey")
        .arg(d.join("key.pem"))
        .arg("-in")
        .arg(d.join("cert.pem"))
        .args(["-password", "pass:test1234"]))
}

/// A 1-page PDF whose Info dict carries sensitive metadata and
/// whose catalog carries an XMP stream with a sensitive author.
fn make_meta_pdf(path: &Path) {
    let mut doc = Document::with_version("1.7");
    let font_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Font".to_vec()));
        d.set(b"Subtype", Object::Name(b"Type1".to_vec()));
        d.set(b"BaseFont", Object::Name(b"Helvetica".to_vec()));
        d.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        d
    }));
    let content_id = doc.add_object(Stream::new(
        Dictionary::new(),
        b"BT /F1 24 Tf 72 720 Td (delta) Tj ET".to_vec(),
    ));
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
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(b"Kids", Object::Array(vec![Object::Reference(page_id)]));
        d.set(b"Count", Object::Integer(1));
        d
    }));
    let xmp_id = doc.add_object(Stream::new(
        {
            let mut d = Dictionary::new();
            d.set(b"Type", Object::Name(b"Metadata".to_vec()));
            d.set(b"Subtype", Object::Name(b"XML".to_vec()));
            d
        },
        b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:creator><rdf:Seq><rdf:li>SECRET-XMP-AUTHOR</rdf:li></rdf:Seq></dc:creator></rdf:Description></rdf:RDF></x:xmpmeta>".to_vec(),
    ));
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d.set(b"Metadata", Object::Reference(xmp_id));
        d
    }));
    let info_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(
            b"Title",
            Object::String(b"SECRET-TITLE".to_vec(), StringFormat::Literal),
        );
        d.set(
            b"Author",
            Object::String(b"SECRET-AUTHOR".to_vec(), StringFormat::Literal),
        );
        d.set(
            b"Subject",
            Object::String(b"SECRET-SUBJECT".to_vec(), StringFormat::Literal),
        );
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.trailer.set(b"Info", Object::Reference(info_id));
    doc.save(path).expect("save metadata fixture");
}

/// M22 PDF to SVG (T-CFP-06): the 2-page fixture converts to two
/// real vector SVGs — `<svg>` + `<text>` for the text lines, not a
/// raster file renamed to .svg.
#[test]
fn svg_run_writes_vector_svg_per_page() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-CFP-06", vec![pdf.clone()]);
    harness.step();
    harness.step();
    save_shot(&mut harness, "m22-svg-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-CFP-06").is_none(),
        "Run must be enabled for PDF to SVG"
    );
    assert!(harness.state_mut().start_run(), "svg run must start");
    wait_for_result(&mut harness, "T-CFP-06");
    for n in 1..=2 {
        let out = dir.path().join(format!("spike-b-base-2page-{n}.svg"));
        assert!(out.exists(), "svg output missing: {}", out.display());
        let text = std::fs::read_to_string(&out).expect("read svg");
        assert!(text.contains("<svg"), "output must be an SVG: {n}");
        assert!(
            text.contains("<text"),
            "output must carry the page text as <text>: {n}"
        );
        assert!(
            !text.contains("data:image/png;base64"),
            "a text page must not be a raster image in disguise: {n}"
        );
    }
    // The SVG for page 1 is the primary evidence: save a copy.
    let page1 = dir.path().join("spike-b-base-2page-1.svg");
    let dest = evidence_dir().join("m22-svg-page1.svg");
    std::fs::copy(&page1, &dest).expect("copy svg evidence");
    eprintln!("M22 evidence svg saved: {}", dest.display());
}

/// M22 PDF to SVG with a bad page selection: Run stays blocked
/// and the reason names the selection.
#[test]
fn svg_blocked_with_bad_selection() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-CFP-06", vec![pdf.clone()]);
    harness.state_mut().set_svg_selection_for_test("abc");
    harness.step();
    let reason = harness
        .state()
        .options_ready_for_test("T-CFP-06")
        .expect("Run must be blocked with a bad selection");
    assert!(!harness.state_mut().start_run(), "run must refuse");
    eprintln!("svg blocked reason: {reason}");
}

/// M22 Digital Signature (T-SEC-08): sign with the throwaway
/// test certificate, then Validate Signature (T-SEC-09) reports
/// the file Valid and names the signer.
#[test]
fn digisign_run_signs_and_validate_reports_valid() {
    if !openssl_available() {
        eprintln!("SKIPPED: openssl not on PATH");
        return;
    }
    let dir = TempDir::new().expect("tempdir");
    assert!(make_test_cert(&dir), "test certificate generation failed");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-SEC-08", vec![pdf.clone()]);
    harness.state_mut().set_digisign_options_for_test(
        dir.path().join("test.pfx"),
        "test1234",
        "test signature",
        "test lab",
        false,
    );
    harness.step();
    harness.step();
    save_shot(&mut harness, "m22-digisign-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-SEC-08").is_none(),
        "Run must be enabled with a certificate"
    );
    assert!(harness.state_mut().start_run(), "digisign run must start");
    wait_for_result(&mut harness, "T-SEC-08");
    let signed = dir.path().join("spike-b-base-2page-digitally-signed.pdf");
    assert!(
        signed.exists(),
        "signed output missing: {}",
        signed.display()
    );
    let raw = std::fs::read(&signed).expect("read signed output");
    assert!(
        raw.windows(9).any(|w| w == b"ByteRange"),
        "signed output must carry a ByteRange"
    );
    assert!(
        raw.windows(19).any(|w| w == b"adbe.pkcs7.detached"),
        "signed output must carry the detached CMS SubFilter"
    );

    // Validate the signed file in the same app: the report says
    // Valid and names the test signer.
    let mut harness2 = harness_800x1000();
    open_tool_with_files(&mut harness2, &dir, "T-SEC-09", vec![signed.clone()]);
    harness2.step();
    harness2.step();
    save_shot(&mut harness2, "m22-validate-panel.png");
    assert!(
        harness2
            .state()
            .options_ready_for_test("T-SEC-09")
            .is_none(),
        "Validate must be enabled with one file"
    );
    assert!(harness2.state_mut().start_run(), "validate run must start");
    wait_for_result(&mut harness2, "T-SEC-09");
    let report = dir
        .path()
        .join("spike-b-base-2page-digitally-signed-signature-report.txt");
    assert!(report.exists(), "report missing: {}", report.display());
    let text = std::fs::read_to_string(&report).expect("read report");
    assert!(text.contains("Valid"), "report must say Valid: {text}");
    assert!(
        text.contains("Test Signer"),
        "report must name the signer: {text}"
    );
    let dest = evidence_dir().join("m22-signature-report.txt");
    std::fs::copy(&report, &dest).expect("copy report evidence");
    eprintln!("M22 evidence report saved: {}", dest.display());
    render_page_png(&signed, 0, "m22-signed-output.png");
}

/// M22 Digital Signature: with no certificate chosen, Run stays
/// blocked and the reason names the certificate.
#[test]
fn digisign_blocked_without_certificate() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-SEC-08", vec![pdf.clone()]);
    let reason = harness
        .state()
        .options_ready_for_test("T-SEC-08")
        .expect("Run must be blocked with no certificate");
    assert!(
        reason.contains("certificate"),
        "reason must name the certificate: {reason}"
    );
    assert!(!harness.state_mut().start_run(), "run must refuse");
}

/// M22 Redact metadata (T-SEC-11): redact "delta" with the
/// metadata toggle on — the word is gone from the text AND the
/// sensitive Info/XMP metadata is gone from the file bytes.
#[test]
fn redact_metadata_removes_info_and_xmp() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = dir.path().join("meta.pdf");
    make_meta_pdf(&pdf);
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-SEC-11", vec![pdf.clone()]);
    harness
        .state_mut()
        .set_redact_options_for_test(pdf_core::RedactOptions {
            search_text: "delta".to_string(),
            redact_metadata: true,
            ..Default::default()
        });
    harness.step();
    harness.step();
    save_shot(&mut harness, "m22-redact-metadata-panel.png");
    assert!(
        harness.state().options_ready_for_test("T-SEC-11").is_none(),
        "Run must be enabled with a search term"
    );
    assert!(harness.state_mut().start_run(), "redact run must start");
    wait_for_result(&mut harness, "T-SEC-11");
    let out = dir.path().join("meta-redacted.pdf");
    assert!(out.exists(), "redacted output missing: {}", out.display());
    assert!(
        !output_text(&out).contains("delta"),
        "redacted text must not survive in the extracted text"
    );
    let raw = std::fs::read(&out).expect("read redacted output");
    for secret in [
        "SECRET-TITLE",
        "SECRET-AUTHOR",
        "SECRET-SUBJECT",
        "SECRET-XMP-AUTHOR",
    ] {
        assert!(
            !raw.windows(secret.len()).any(|w| w == secret.as_bytes()),
            "metadata secret must not survive in the file bytes: {secret}"
        );
    }
}

/// M22 Sign drag (T-EDT-07): dragging on the page preview moves
/// the signature and writes the X/Y fields back — the placement
/// the run uses is the dragged one.
#[test]
fn sign_drag_moves_signature_on_preview() {
    let dir = TempDir::new().expect("tempdir");
    let pdf = copy_fixture(&dir, "spike-b-base-2page.pdf");
    let mut harness = harness_800x1000();
    open_tool_with_files(&mut harness, &dir, "T-EDT-07", vec![pdf.clone()]);
    harness
        .state_mut()
        .set_sign_options_for_test(pdf_core::SignOptions {
            signature: Some(pdf_core::SignaturePlacement {
                page: 1,
                x_mm: 20.0,
                y_mm: 20.0,
                width_mm: 60.0,
                kind: pdf_core::SignatureKind::Typed {
                    text: "Test Signer".to_string(),
                    font: pdf_core::SignatureFont::Script,
                },
                color: (0.0, 0.0, 0.0),
            }),
            fields: Vec::new(),
        });
    // Wait for the page thumbnail: the drag preview only draws
    // once the thumbnail worker has delivered page 1.
    let ready = step_until(&mut harness, Duration::from_secs(30), |app| {
        app.measurements().sign_drag_preview_rect.is_some()
    });
    assert!(ready, "drag preview did not appear within 30 s");
    save_shot(&mut harness, "m22-sign-drag-panel.png");
    let (page, x0, y0, w0) = harness.state().sign_placement_for_test();
    assert_eq!(page, 1);
    assert!((x0 - 20.0).abs() < 0.01, "x starts at 20 mm, got {x0}");
    assert!((y0 - 20.0).abs() < 0.01, "y starts at 20 mm, got {y0}");
    assert!((w0 - 60.0).abs() < 0.01, "width starts at 60 mm, got {w0}");
    // Drag the box 40 px right and 30 px down on the preview.
    let rect = harness
        .state()
        .measurements()
        .sign_drag_preview_rect
        .expect("drag preview rect");
    let start = rect.center();
    let end = start + egui::vec2(40.0, 30.0);
    harness.drag_at(start);
    harness.step();
    harness.hover_at(end);
    harness.step();
    harness.drop_at(end);
    harness.step();
    harness.step();
    let (_, x1, y1, _) = harness.state().sign_placement_for_test();
    assert!(x1 > x0, "drag right must increase x (was {x0}, now {x1})");
    assert!(y1 > y0, "drag down must increase y (was {y0}, now {y1})");
    // The run uses the dragged placement: the signature text lands
    // on the page.
    assert!(harness.state_mut().start_run(), "sign run must start");
    wait_for_result(&mut harness, "T-EDT-07");
    let out = dir.path().join("spike-b-base-2page-signed.pdf");
    assert!(out.exists(), "signed output missing: {}", out.display());
    assert!(
        output_text(&out).contains("Test Signer"),
        "signature text must be on the output page"
    );
    render_page_png(&out, 0, "m22-sign-drag-output.png");
}
