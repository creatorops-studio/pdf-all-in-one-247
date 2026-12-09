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

//! Engine tests for M22 (boss order 9/12/2026 22:36): PDF to SVG
//! (T-CFP-06), X.509 digital signature (T-SEC-08) + validation
//! (T-SEC-09), redact metadata (T-SEC-11 option), local signature
//! requests, and the Sign drag maths.
//!
//! The signature tests use a throwaway self-signed test certificate
//! generated with the local `openssl` CLI (never a real certificate,
//! never the boss's). When `openssl` is not on PATH the signature
//! tests print SKIPPED instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use lopdf::{Dictionary, Document, Object, Stream, StringFormat};
use pdf_core::{
    DigitalSignOptions, PageSelection, PdfToSvgOptions, SignRequest, SignatureStatus,
    VisibleSignature, clamp_signature_rect, digital_sign_pdf, mm_to_preview_px, open_and_validate,
    pdf_to_svg, prepare_sign_request, preview_px_to_mm, redact_metadata, validate_signatures,
};
use tempfile::TempDir;

fn dir() -> TempDir {
    TempDir::new().expect("tempdir")
}

fn out(dir: &TempDir, name: &str) -> PathBuf {
    dir.path().join(name)
}

fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

fn no_progress(_done: usize, _total: usize) {}

fn raw(path: &Path) -> Vec<u8> {
    std::fs::read(path).expect("read output")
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

/// Build a text PDF: one Helvetica line per page, Letter 612x792
/// (same shape as the m21 test helper).
fn make_text_pdf(path: &Path, pages: &[&str]) {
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
        content.extend_from_slice(b"BT /F1 24 Tf 72 720 Td (");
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
    doc.save(path).expect("save test pdf");
}

/// Build a one-page PDF with vector shapes (a filled rectangle and
/// a line) plus one text line.
fn make_vector_pdf(path: &Path) {
    let mut doc = Document::with_version("1.7");
    let font_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Font".to_vec()));
        d.set(b"Subtype", Object::Name(b"Type1".to_vec()));
        d.set(b"BaseFont", Object::Name(b"Helvetica".to_vec()));
        d.set(b"Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        d
    }));
    let content = b"1 0 0 rg 100 600 200 100 re f 0 0 1 RG 2 w 100 100 m 300 300 l S BT /F1 24 Tf 72 720 Td (Hello SVG) Tj ET".to_vec();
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
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(b"Kids", Object::Array(vec![Object::Reference(page_id)]));
        d.set(b"Count", Object::Integer(1));
        d
    }));
    if let Ok(page) = doc.get_dictionary_mut(page_id) {
        page.set(b"Parent", Object::Reference(pages_id));
    }
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    doc.save(path).expect("save vector pdf");
}

/// Build a one-page PDF whose whole page is a JPEG image (a scanned
/// page: no text at all).
fn make_photo_pdf(path: &Path) {
    use image::codecs::jpeg::JpegEncoder;
    use image::{ExtendedColorType, ImageEncoder};
    // 8x8 red JPEG.
    let mut jpeg: Vec<u8> = Vec::new();
    {
        let mut enc = JpegEncoder::new_with_quality(&mut jpeg, 90);
        let px = vec![200u8, 30, 30].repeat(64);
        enc.encode(&px, 8, 8, ExtendedColorType::Rgb8)
            .expect("encode jpeg");
    }
    let mut doc = Document::with_version("1.7");
    let mut img_dict = Dictionary::new();
    img_dict.set(b"Type", Object::Name(b"XObject".to_vec()));
    img_dict.set(b"Subtype", Object::Name(b"Image".to_vec()));
    img_dict.set(b"Width", Object::Integer(8));
    img_dict.set(b"Height", Object::Integer(8));
    img_dict.set(b"BitsPerComponent", Object::Integer(8));
    img_dict.set(b"ColorSpace", Object::Name(b"DeviceRGB".to_vec()));
    img_dict.set(b"Filter", Object::Name(b"DCTDecode".to_vec()));
    let img_id = doc.add_object(Stream::new(img_dict, jpeg));
    let content = b"q 612 0 0 792 0 0 cm /Im1 Do Q".to_vec();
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
                    b"XObject",
                    Object::Dictionary({
                        let mut x = Dictionary::new();
                        x.set(b"Im1", Object::Reference(img_id));
                        x
                    }),
                );
                r
            }),
        );
        d.set(b"Contents", Object::Reference(content_id));
        d
    }));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    let pages_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Pages".to_vec()));
        d.set(b"Kids", Object::Array(vec![Object::Reference(page_id)]));
        d.set(b"Count", Object::Integer(1));
        d
    }));
    if let Ok(page) = doc.get_dictionary_mut(page_id) {
        page.set(b"Parent", Object::Reference(pages_id));
    }
    let catalog_id = doc.add_object(Object::Dictionary({
        let mut d = Dictionary::new();
        d.set(b"Type", Object::Name(b"Catalog".to_vec()));
        d.set(b"Pages", Object::Reference(pages_id));
        d
    }));
    doc.trailer.set(b"Root", Object::Reference(catalog_id));
    doc.max_id = doc.objects.keys().map(|(n, _)| *n).max().unwrap_or(0);
    doc.save(path).expect("save photo pdf");
}

/// Build a one-page text PDF carrying document metadata (Info
/// dictionary with sensitive values + an XMP stream).
fn make_meta_pdf(path: &Path) {
    make_text_pdf(path, &["metadata test"]);
    let mut doc = Document::load(path).expect("load meta pdf");
    let mut info = Dictionary::new();
    info.set(
        b"Title",
        Object::String(b"SECRET-TITLE".to_vec(), StringFormat::Literal),
    );
    info.set(
        b"Author",
        Object::String(b"SECRET-AUTHOR".to_vec(), StringFormat::Literal),
    );
    info.set(
        b"Subject",
        Object::String(b"SECRET-SUBJECT".to_vec(), StringFormat::Literal),
    );
    info.set(
        b"Keywords",
        Object::String(b"SECRET-KEYWORDS".to_vec(), StringFormat::Literal),
    );
    info.set(
        b"Creator",
        Object::String(b"SECRET-CREATOR".to_vec(), StringFormat::Literal),
    );
    info.set(
        b"Producer",
        Object::String(b"SECRET-PRODUCER".to_vec(), StringFormat::Literal),
    );
    let info_id = doc.add_object(Object::Dictionary(info));
    doc.trailer.set(b"Info", Object::Reference(info_id));
    // XMP stream on the catalog.
    let xmp = b"<?xpacket begin='x' id='W5M0MpCehiHzreSzNTczkc9d'?><x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1/'><dc:creator><rdf:Seq><rdf:li>SECRET-XMP-AUTHOR</rdf:li></rdf:Seq></dc:creator></rdf:Description></rdf:RDF></x:xmpmeta>";
    let mut xmp_dict = Dictionary::new();
    xmp_dict.set(b"Type", Object::Name(b"Metadata".to_vec()));
    xmp_dict.set(b"Subtype", Object::Name(b"XML".to_vec()));
    let xmp_id = doc.add_object(Stream::new(xmp_dict, xmp.to_vec()));
    let root_id = match doc.trailer.get(b"Root") {
        Ok(Object::Reference(id)) => *id,
        _ => panic!("no root"),
    };
    if let Ok(root) = doc.get_dictionary_mut(root_id) {
        root.set(b"Metadata", Object::Reference(xmp_id));
    }
    doc.save(path).expect("save meta pdf");
}

// ---------------------------------------------------------------------------
// PDF to SVG
// ---------------------------------------------------------------------------

#[test]
fn svg_vector_page_keeps_shapes_and_text() {
    let d = dir();
    let input = out(&d, "vector.pdf");
    make_vector_pdf(&input);
    let svg_path = out(&d, "vector-01.svg");
    let outcome = pdf_to_svg(
        &input,
        &PdfToSvgOptions::default(),
        std::slice::from_ref(&svg_path),
        &mut no_progress,
        &no_cancel(),
    )
    .expect("svg runs");
    assert_eq!(outcome.files, vec![svg_path.clone()]);
    let svg = String::from_utf8(raw(&svg_path)).expect("svg is utf-8");
    assert!(svg.contains("<svg"), "svg root element: {svg}");
    assert!(svg.contains("viewBox=\"0 0 612 792\""), "viewBox: {svg}");
    assert!(svg.contains("<path"), "vector path kept: {svg}");
    assert!(svg.contains("Hello SVG"), "text kept as text: {svg}");
    assert!(svg.contains("<text"), "text element: {svg}");
    // The red fill (1 0 0) survives as an rgb fill.
    assert!(svg.contains("rgb(255, 0, 0)"), "red fill: {svg}");
}

#[test]
fn svg_empty_page_still_produces_a_file() {
    let d = dir();
    let input = out(&d, "blank.pdf");
    make_text_pdf(&input, &[""]);
    let svg_path = out(&d, "blank-01.svg");
    pdf_to_svg(
        &input,
        &PdfToSvgOptions::default(),
        std::slice::from_ref(&svg_path),
        &mut no_progress,
        &no_cancel(),
    )
    .expect("svg runs");
    let svg = String::from_utf8(raw(&svg_path)).expect("svg is utf-8");
    assert!(
        svg.contains("<svg"),
        "empty page still yields an SVG: {svg}"
    );
    assert!(!svg.contains("<text"), "no text on a blank page: {svg}");
}

#[test]
fn svg_photo_page_embeds_the_image_and_warns_scanned() {
    let d = dir();
    let input = out(&d, "photo.pdf");
    make_photo_pdf(&input);
    let svg_path = out(&d, "photo-01.svg");
    let outcome = pdf_to_svg(
        &input,
        &PdfToSvgOptions::default(),
        std::slice::from_ref(&svg_path),
        &mut no_progress,
        &no_cancel(),
    )
    .expect("svg runs");
    let svg = String::from_utf8(raw(&svg_path)).expect("svg is utf-8");
    assert!(
        svg.contains("data:image/jpeg;base64,"),
        "photograph carried over as embedded raster data"
    );
    assert!(!svg.contains("Hello"), "no invented text on a scanned page");
    assert!(
        outcome.warnings.iter().any(|w| w.contains("scanned")),
        "scanned-page warning present: {:?}",
        outcome.warnings
    );
}

#[test]
fn svg_page_selection_picks_one_page() {
    let d = dir();
    let input = out(&d, "two.pdf");
    make_text_pdf(&input, &["page one", "page two"]);
    let svg_path = out(&d, "two-02.svg");
    let outcome = pdf_to_svg(
        &input,
        &PdfToSvgOptions {
            selection: PageSelection::Ranges(vec![(2, 2)]),
        },
        std::slice::from_ref(&svg_path),
        &mut no_progress,
        &no_cancel(),
    )
    .expect("svg runs");
    assert_eq!(outcome.files.len(), 1);
    let svg = String::from_utf8(raw(&svg_path)).expect("svg is utf-8");
    assert!(svg.contains("page two"), "selected page converted: {svg}");
    assert!(!svg.contains("page one"), "unselected page not converted");
}

// ---------------------------------------------------------------------------
// Digital signature (needs openssl for the throwaway test certificate)
// ---------------------------------------------------------------------------

/// Generate a throwaway self-signed RSA test certificate with
/// openssl: `cert.pem` + `key.pem` + `test.pfx` (password
/// `test1234`) + `test-combined.pem` (cert + key in one file).
/// Returns false (skip) when openssl is missing or fails.
fn make_test_cert(d: &TempDir) -> bool {
    let dir = d.path();
    let ok = run(Command::new("openssl")
        .args(["req", "-x509", "-newkey", "rsa:2048", "-keyout"])
        .arg(dir.join("key.pem"))
        .arg("-out")
        .arg(dir.join("cert.pem"))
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
    let ok = run(Command::new("openssl")
        .args(["pkcs12", "-export", "-out"])
        .arg(dir.join("test.pfx"))
        .arg("-inkey")
        .arg(dir.join("key.pem"))
        .arg("-in")
        .arg(dir.join("cert.pem"))
        .args(["-password", "pass:test1234"]));
    if !ok {
        return false;
    }
    // Combined PEM (certificate + private key in one file).
    let mut combined = std::fs::read(dir.join("cert.pem")).expect("cert");
    combined.extend_from_slice(&std::fs::read(dir.join("key.pem")).expect("key"));
    std::fs::write(dir.join("test-combined.pem"), combined).expect("combined pem");
    true
}

fn sign_options_pfx(d: &TempDir) -> DigitalSignOptions {
    DigitalSignOptions {
        cert_path: d.path().join("test.pfx"),
        cert_password: Some("test1234".to_string()),
        reason: "test signature".to_string(),
        location: "test lab".to_string(),
        visible: None,
    }
}

#[test]
fn digital_sign_then_validate_is_valid_and_names_signer() {
    if !openssl_available() {
        println!("SKIPPED: openssl not on PATH");
        return;
    }
    let d = dir();
    assert!(make_test_cert(&d), "test certificate generation failed");
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["please sign this"]);
    let output = out(&d, "doc-signed.pdf");
    let outcome = digital_sign_pdf(
        &input,
        &sign_options_pfx(&d),
        &output,
        &mut no_progress,
        &no_cancel(),
    )
    .expect("sign runs");
    assert_eq!(outcome.signer, "Test Signer", "signer named");
    assert!(
        outcome.cms_bytes > 500,
        "CMS embedded: {}",
        outcome.cms_bytes
    );
    assert!(!outcome.signing_time.is_empty());
    // Input untouched: still unsigned.
    assert!(
        validate_signatures(&input)
            .expect("validate input")
            .is_empty(),
        "input stays unsigned"
    );
    let checks = validate_signatures(&output).expect("validate runs");
    assert_eq!(checks.len(), 1, "one signature found");
    assert_eq!(
        checks[0].status,
        SignatureStatus::Valid,
        "valid: {}",
        checks[0].detail
    );
    assert_eq!(checks[0].signer, "Test Signer");
    assert!(checks[0].signing_time.is_some());
    assert!(checks[0].detail.contains("Revocation was not checked"));
}

#[test]
fn digital_sign_with_pem_cert_and_key() {
    if !openssl_available() {
        println!("SKIPPED: openssl not on PATH");
        return;
    }
    let d = dir();
    assert!(make_test_cert(&d), "test certificate generation failed");
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["pem sign"]);
    let output = out(&d, "doc-signed.pdf");
    let options = DigitalSignOptions {
        cert_path: d.path().join("test-combined.pem"),
        cert_password: None,
        reason: String::new(),
        location: String::new(),
        visible: None,
    };
    digital_sign_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("PEM sign runs");
    let checks = validate_signatures(&output).expect("validate runs");
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0].status,
        SignatureStatus::Valid,
        "{}",
        checks[0].detail
    );
}

#[test]
fn digital_sign_visible_mark_draws_on_the_page() {
    if !openssl_available() {
        println!("SKIPPED: openssl not on PATH");
        return;
    }
    let d = dir();
    assert!(make_test_cert(&d), "test certificate generation failed");
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["visible sign"]);
    let output = out(&d, "doc-signed.pdf");
    let mut options = sign_options_pfx(&d);
    options.visible = Some(VisibleSignature {
        page: 1,
        x_mm: 20.0,
        y_mm: 20.0,
        width_mm: 60.0,
    });
    digital_sign_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect("visible sign runs");
    let checks = validate_signatures(&output).expect("validate runs");
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0].status,
        SignatureStatus::Valid,
        "{}",
        checks[0].detail
    );
    // The visible mark is drawn on the page (decompressed content
    // stream — the saved stream itself is Flate-compressed, so the
    // raw file bytes do not hold the literal text).
    let signed_doc = Document::load(&output).expect("load signed output");
    let signed_pages = signed_doc.get_pages();
    let signed_content = signed_doc.get_page_content(signed_pages[&1]);
    assert!(
        signed_content.windows(11).any(|w| w == b"Test Signer"),
        "visible mark names the signer on the page"
    );
}

#[test]
fn digital_sign_wrong_password_is_refused() {
    if !openssl_available() {
        println!("SKIPPED: openssl not on PATH");
        return;
    }
    let d = dir();
    assert!(make_test_cert(&d), "test certificate generation failed");
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["wrong password"]);
    let output = out(&d, "doc-signed.pdf");
    let mut options = sign_options_pfx(&d);
    options.cert_password = Some("not-the-password".to_string());
    let err = digital_sign_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect_err("wrong password must refuse");
    assert!(!output.exists(), "no output on refusal");
    let _ = err;
}

#[test]
fn digital_sign_expired_certificate_is_refused() {
    if !openssl_available() {
        println!("SKIPPED: openssl not on PATH");
        return;
    }
    let d = dir();
    assert!(make_test_cert(&d), "test certificate generation failed");
    // Patch the certificate DER: rewrite the notAfter UTCTime to a
    // past date (2001-01-01), then re-pack a .pfx around it. The
    // expiry gate reads dates, not the (now broken) self-signature.
    let dir_path = d.path();
    let der = {
        let ok = run(Command::new("openssl")
            .args(["x509", "-in"])
            .arg(dir_path.join("cert.pem"))
            .args(["-outform", "DER", "-out"])
            .arg(dir_path.join("cert.der")));
        assert!(ok, "openssl x509 DER export failed");
        std::fs::read(dir_path.join("cert.der")).expect("cert der")
    };
    // Two UTCTime values (tag 0x17, len 0x0D): notBefore, notAfter.
    let mut positions = Vec::new();
    for i in 0..der.len().saturating_sub(15) {
        if der[i] == 0x17 && der[i + 1] == 0x0D && der[i + 14] == b'Z' {
            positions.push(i);
        }
    }
    assert_eq!(positions.len(), 2, "validity has two UTCTime values");
    let mut expired = der.clone();
    let at = positions[1] + 2;
    expired[at..at + 12].copy_from_slice(b"200101000000");
    std::fs::write(dir_path.join("expired.der"), &expired).expect("write expired der");
    let ok = run(Command::new("openssl")
        .args(["x509", "-inform", "DER", "-in"])
        .arg(dir_path.join("expired.der"))
        .args(["-out"])
        .arg(dir_path.join("expired-cert.pem")));
    assert!(ok, "openssl x509 PEM export failed");
    let ok = run(Command::new("openssl")
        .args(["pkcs12", "-export", "-out"])
        .arg(dir_path.join("expired.pfx"))
        .arg("-inkey")
        .arg(dir_path.join("key.pem"))
        .arg("-in")
        .arg(dir_path.join("expired-cert.pem"))
        .args(["-password", "pass:test1234"]));
    assert!(ok, "openssl pkcs12 export failed");
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["expired"]);
    let output = out(&d, "doc-signed.pdf");
    let options = DigitalSignOptions {
        cert_path: dir_path.join("expired.pfx"),
        cert_password: Some("test1234".to_string()),
        reason: String::new(),
        location: String::new(),
        visible: None,
    };
    let err = digital_sign_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect_err("expired certificate must refuse");
    assert!(!output.exists(), "no output on refusal");
    let msg = format!("{err:?}");
    assert!(msg.contains("expired"), "refusal names expiry: {msg}");
}

#[test]
fn digital_sign_missing_certificate_is_refused() {
    let d = dir();
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["no cert"]);
    let output = out(&d, "doc-signed.pdf");
    let options = DigitalSignOptions {
        cert_path: d.path().join("does-not-exist.pfx"),
        cert_password: None,
        reason: String::new(),
        location: String::new(),
        visible: None,
    };
    digital_sign_pdf(&input, &options, &output, &mut no_progress, &no_cancel())
        .expect_err("missing certificate must refuse");
    assert!(!output.exists());
}

#[test]
fn validate_unsigned_pdf_reports_no_signature() {
    let d = dir();
    let input = out(&d, "plain.pdf");
    make_text_pdf(&input, &["plain"]);
    let checks = validate_signatures(&input).expect("validate runs");
    assert!(checks.is_empty(), "no signature found is a completed check");
}

#[test]
fn validate_tampered_pdf_reports_document_changed() {
    if !openssl_available() {
        println!("SKIPPED: openssl not on PATH");
        return;
    }
    let d = dir();
    assert!(make_test_cert(&d), "test certificate generation failed");
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["please sign this"]);
    let output = out(&d, "doc-signed.pdf");
    digital_sign_pdf(
        &input,
        &sign_options_pfx(&d),
        &output,
        &mut no_progress,
        &no_cancel(),
    )
    .expect("sign runs");
    // Tamper: change one character of the signed text in the output
    // copy. The text sits inside the first ByteRange (before
    // /Contents), so the digest no longer matches.
    let mut bytes = raw(&output);
    let pos = bytes
        .windows(6)
        .position(|w| w == b"please")
        .expect("signed text found in output");
    bytes[pos] = b'P';
    let tampered = out(&d, "doc-tampered.pdf");
    std::fs::write(&tampered, &bytes).expect("write tampered");
    let checks = validate_signatures(&tampered).expect("validate runs");
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0].status,
        SignatureStatus::InvalidDocumentChanged,
        "tamper detected: {}",
        checks[0].detail
    );
}

#[test]
fn digital_sign_already_signed_file_is_refused() {
    if !openssl_available() {
        println!("SKIPPED: openssl not on PATH");
        return;
    }
    let d = dir();
    assert!(make_test_cert(&d), "test certificate generation failed");
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["sign twice"]);
    let once = out(&d, "doc-once.pdf");
    digital_sign_pdf(
        &input,
        &sign_options_pfx(&d),
        &once,
        &mut no_progress,
        &no_cancel(),
    )
    .expect("first sign runs");
    let twice = out(&d, "doc-twice.pdf");
    let err = digital_sign_pdf(
        &once,
        &sign_options_pfx(&d),
        &twice,
        &mut no_progress,
        &no_cancel(),
    )
    .expect_err("second signature must refuse in this version");
    let msg = format!("{err:?}");
    assert!(
        msg.contains("already carries"),
        "refusal explains why: {msg}"
    );
    assert!(!twice.exists());
}

// ---------------------------------------------------------------------------
// Redact metadata
// ---------------------------------------------------------------------------

#[test]
fn redact_metadata_removes_info_and_xmp() {
    let d = dir();
    let input = out(&d, "meta.pdf");
    make_meta_pdf(&input);
    let output = out(&d, "meta-clean.pdf");
    let removed = redact_metadata(&input, &output).expect("redact metadata runs");
    assert!(
        removed.iter().any(|k| k == "Title"),
        "Title removed: {removed:?}"
    );
    assert!(
        removed.iter().any(|k| k == "Author"),
        "Author removed: {removed:?}"
    );
    assert!(
        removed.iter().any(|k| k == "Producer"),
        "Producer removed: {removed:?}"
    );
    assert!(
        removed.iter().any(|k| k == "XMP"),
        "XMP removed: {removed:?}"
    );
    let bytes = raw(&output);
    for secret in [
        b"SECRET-TITLE".as_slice(),
        b"SECRET-AUTHOR".as_slice(),
        b"SECRET-SUBJECT".as_slice(),
        b"SECRET-KEYWORDS".as_slice(),
        b"SECRET-CREATOR".as_slice(),
        b"SECRET-PRODUCER".as_slice(),
        b"SECRET-XMP-AUTHOR".as_slice(),
    ] {
        assert!(
            !bytes.windows(secret.len()).any(|w| w == secret),
            "sensitive metadata {:?} must be gone from the output",
            String::from_utf8_lossy(secret)
        );
    }
    // The output still opens.
    let info = open_and_validate(&output).expect("output opens");
    assert_eq!(info.page_count, 1);
}

// ---------------------------------------------------------------------------
// Signature request (local part of "Invite others")
// ---------------------------------------------------------------------------

#[test]
fn sign_request_file_carries_hash_and_invitees() {
    let d = dir();
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["invite"]);
    let request_path = out(&d, "doc-sign-request.json");
    let outcome = prepare_sign_request(
        &input,
        &SignRequest {
            invitees: vec!["a@example.com".to_string(), "b@example.com".to_string()],
            message: "Please sign this contract.".to_string(),
        },
        &request_path,
    )
    .expect("request prepares");
    assert_eq!(outcome.invitees, 2);
    assert_eq!(outcome.file_sha256.len(), 64);
    let json = String::from_utf8(raw(&request_path)).expect("json is utf-8");
    assert!(json.contains("a@example.com"), "invitee listed: {json}");
    assert!(
        json.contains("Please sign this contract."),
        "message kept: {json}"
    );
    assert!(json.contains(&outcome.file_sha256), "hash recorded: {json}");
    assert!(
        json.contains("does not send invitations"),
        "offline limit stated: {json}"
    );
}

#[test]
fn sign_request_needs_an_invitee() {
    let d = dir();
    let input = out(&d, "doc.pdf");
    make_text_pdf(&input, &["invite"]);
    let request_path = out(&d, "doc-sign-request.json");
    prepare_sign_request(
        &input,
        &SignRequest {
            invitees: vec![],
            message: String::new(),
        },
        &request_path,
    )
    .expect_err("empty invitee list must refuse");
}

// ---------------------------------------------------------------------------
// Drag-to-place maths
// ---------------------------------------------------------------------------

#[test]
fn drag_maths_round_trips_and_clamps() {
    // Letter page (612x792 pt) shown in a 306x396 px preview.
    let (x, y) = preview_px_to_mm(612.0, 792.0, 306.0, 396.0, 153.0, 198.0);
    assert!((x - 107.95).abs() < 0.01, "centre x mm: {x}");
    assert!((y - 139.7).abs() < 0.01, "centre y mm: {y}");
    let (px, py) = mm_to_preview_px(612.0, 792.0, 306.0, 396.0, x, y);
    assert!((px - 153.0).abs() < 0.01, "round-trip px: {px}");
    assert!((py - 198.0).abs() < 0.01, "round-trip py: {py}");
    // A drag past the right/bottom edge clamps inside the page.
    let (cx, cy, cw, ch) = clamp_signature_rect(215.9, 279.4, 200.0, 270.0, 60.0, 15.0);
    assert!((cx - 155.9).abs() < 0.01, "clamped x: {cx}");
    assert!((cy - 264.4).abs() < 0.01, "clamped y: {cy}");
    assert_eq!((cw, ch), (60.0, 15.0));
}
